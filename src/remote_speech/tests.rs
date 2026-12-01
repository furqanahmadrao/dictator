use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use transcribe_cpp::CancelToken;

use super::audio::{encode_wav, pcm_i16};
use super::config::{RemoteProviderPreset, RemoteSpeechSettings, SpeechBackend};
use super::keys::RemoteApiKey;
use super::models::{fetch_models, parse_model_ids, prioritize_speech_models};
use super::openai_compat::{
    TranscribeRequest, test_connection, transcribe_with_retry, validate_base_url,
};

#[test]
fn defaults_use_remote_backend() {
    let settings = RemoteSpeechSettings::default();
    assert_eq!(settings.backend, SpeechBackend::Remote);
    assert_eq!(settings.provider, RemoteProviderPreset::Groq);
    assert!(!settings.fallback_to_local);
    assert_eq!(
        settings.effective_base_url(),
        "https://api.groq.com/openai/v1"
    );
    assert_eq!(settings.effective_model(), "whisper-large-v3");
}

#[test]
fn api_key_debug_is_redacted() {
    let key = RemoteApiKey::from("gsk_secret_value_12345");
    let formatted = format!("{key:?}");
    assert_eq!(formatted, "[redacted]");
    assert!(!formatted.contains("gsk_"));
}

#[test]
fn base_url_validation_allows_https_and_loopback_http() {
    assert_eq!(
        validate_base_url("https://api.groq.com/openai/v1/").unwrap(),
        "https://api.groq.com/openai/v1"
    );
    assert_eq!(
        validate_base_url("http://127.0.0.1:8000/v1/").unwrap(),
        "http://127.0.0.1:8000/v1"
    );
    assert_eq!(
        validate_base_url("http://localhost:8080/v1").unwrap(),
        "http://localhost:8080/v1"
    );
    assert!(validate_base_url("http://example.com/v1").is_err());
    assert!(validate_base_url("").is_err());
}

#[test]
fn wav_encoding_clamps_non_finite_samples() {
    let pcm = pcm_i16(&[f32::NAN, f32::INFINITY, -1.5, 1.5, 0.0]);
    assert_eq!(pcm, vec![0, 0, -32768, 32767, 0]);
    let wav = encode_wav(&[0.0, 0.25, -0.25, 0.0]).unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
}

#[test]
fn model_discovery_prioritizes_speech_models() {
    let body = br#"{"data":[{"id":"llama-3.3-70b"},{"id":"whisper-large-v3-turbo"},{"id":"whisper-large-v3"}]}"#;
    let ids = parse_model_ids(body).unwrap();
    let prioritized = prioritize_speech_models(ids);
    assert_eq!(
        prioritized,
        vec!["whisper-large-v3", "whisper-large-v3-turbo"]
    );
}

#[test]
fn loopback_transcribe_and_models_round_trip() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    // Serve until the test process exits: the client may open any number of
    // connections (retries, probes), so a fixed accept count is flaky.
    thread::spawn(move || {
        while let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0_u8; 8192];
            let read = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..read]);
            if req.starts_with("GET /v1/models ") {
                let body = r#"{"data":[{"id":"whisper-large-v3"}]}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            } else {
                let body = r#"{"text":"hello from remote"}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        }
    });

    let base_url = format!("http://{addr}/v1");
    let settings = RemoteSpeechSettings {
        backend: SpeechBackend::Remote,
        provider: RemoteProviderPreset::Custom,
        base_url: base_url.clone(),
        model: "whisper-large-v3".into(),
        api_key: None,
        fallback_to_local: false,
    };

    let fetched = fetch_models(&settings);
    assert!(fetched.fetched_dynamically);
    assert_eq!(fetched.models, vec!["whisper-large-v3"]);

    let probe = test_connection(&settings);
    assert!(probe.is_ok());

    let request = TranscribeRequest {
        samples: vec![0.0; 1600],
        language: Some("en".into()),
        prompt: Some("Dictator".into()),
        base_url,
        model: "whisper-large-v3".into(),
        api_key: None,
    };
    let text = transcribe_with_retry(&request, &CancelToken::new()).unwrap();
    assert_eq!(text, "hello from remote");
}
