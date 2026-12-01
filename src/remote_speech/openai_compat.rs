//! OpenAI-compatible HTTP client for remote speech-to-text transcription and
//! connection testing, routed through `crate::net::agent`.

use std::net::IpAddr;
use std::time::Duration;

use serde::Deserialize;
use transcribe_cpp::CancelToken;

use super::audio::{AudioFormat, encode_wav};
use super::config::RemoteSpeechSettings;
use super::keys::{RemoteApiKey, resolve_key};

const TRANSCRIBE_TIMEOUT: Duration = Duration::from_secs(60);
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: u64 = 1024 * 1024;

/// One complete-clip transcription request. `Debug` omits samples and prompts.
#[derive(Clone)]
pub(crate) struct TranscribeRequest {
    pub(crate) samples: Vec<f32>,
    pub(crate) language: Option<String>,
    pub(crate) prompt: Option<String>,
    pub(crate) base_url: String,
    pub(crate) model: String,
    pub(crate) api_key: Option<RemoteApiKey>,
}

/// Validates and normalizes a user-configured base URL. Public hosts must use
/// `https://`; `http://` is permitted only for loopback or private LAN hosts
/// (e.g. self-hosted Whisper servers).
pub(crate) fn validate_base_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Remote endpoint URL is empty.".into());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| "Remote endpoint URL is not a valid http(s) URL.".to_owned())?;
    match parsed.scheme() {
        "https" => Ok(trimmed.to_owned()),
        "http" if is_local_or_private_host(&parsed) => Ok(trimmed.to_owned()),
        "http" => Err("Public remote endpoints must use https:// (http:// is allowed only for localhost or LAN).".into()),
        _ => Err("Remote endpoint URL must start with https:// (or http:// for localhost/LAN).".into()),
    }
}

fn is_local_or_private_host(url: &url::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if host.eq_ignore_ascii_case("localhost") || host.ends_with(".local") {
        return true;
    }
    match host
        .trim_matches(|c| c == '[' || c == ']')
        .parse::<IpAddr>()
    {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        Err(_) => false,
    }
}

pub(crate) fn agent_for(url: &str, timeout: Duration) -> ureq::Agent {
    let https_only = url.starts_with("https://");
    crate::net::agent(url, |config| {
        config
            .https_only(https_only)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
    })
}

/// Tests connectivity and credentials against `{base_url}/models`.
pub(crate) fn test_connection(settings: &RemoteSpeechSettings) -> Result<String, String> {
    let base_url = validate_base_url(&settings.effective_base_url())?;
    let key = resolve_key(settings);
    if settings.provider.requires_api_key() && key.is_none() {
        return Err(format!(
            "API key is missing. Paste your {} key or set {}.",
            settings.provider.display_name(),
            settings.provider.env_var_name(),
        ));
    }
    let url = format!("{base_url}/models");
    let agent = agent_for(&url, PROBE_TIMEOUT);
    let mut req = agent.get(&url).header("Accept", "application/json");
    if let Some(key) = &key {
        req = req.header("Authorization", format!("Bearer {}", key.as_str().trim()));
    }
    let response = req.call().map_err(|error| {
        format!(
            "Could not reach {}: {}",
            crate::net::host(&url),
            crate::net::reason(&error)
        )
    })?;
    let status = response.status().as_u16();
    match status {
        200 => Ok(format!("Connected to {}", crate::net::host(&url))),
        401 | 403 => Err(format!(
            "Authentication failed (HTTP {status}). Check your API key."
        )),
        404 => Ok(format!(
            "Reached {} (endpoint does not expose /models; manual model name will be used)",
            crate::net::host(&url)
        )),
        code => Err(format!("Server returned HTTP {code}")),
    }
}

/// Transcribes `request` with one automatic retry on transient HTTP 429/5xx.
pub(crate) fn transcribe_with_retry(
    request: &TranscribeRequest,
    cancel: &CancelToken,
) -> Result<String, String> {
    let base_url = validate_base_url(&request.base_url)?;
    let endpoint = format!("{base_url}/audio/transcriptions");
    let agent = agent_for(&endpoint, TRANSCRIBE_TIMEOUT);
    let audio = encode_wav(&request.samples)?;
    let first = transcribe_once(&agent, &endpoint, request, &audio, cancel);
    match first {
        Err(failure) if failure.retryable && !cancel.is_cancelled() => {
            transcribe_once(&agent, &endpoint, request, &audio, cancel).map_err(|err| err.message)
        }
        other => other.map_err(|err| err.message),
    }
}

struct RequestFailure {
    message: String,
    retryable: bool,
}

impl RequestFailure {
    fn non_retryable(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: false,
        }
    }

    fn retryable(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: true,
        }
    }
}

fn transcribe_once(
    agent: &ureq::Agent,
    endpoint: &str,
    request: &TranscribeRequest,
    audio: &[u8],
    cancel: &CancelToken,
) -> Result<String, RequestFailure> {
    if cancel.is_cancelled() {
        return Err(RequestFailure::non_retryable(
            "Transcription was cancelled.",
        ));
    }
    let boundary = random_boundary();
    let content_type = format!("multipart/form-data; boundary={boundary}");
    let body = build_multipart(
        &boundary,
        &request.model,
        request.language.as_deref(),
        request.prompt.as_deref(),
        AudioFormat::Wav,
        audio,
    );

    let mut req = agent
        .post(endpoint)
        .header("Accept", "application/json")
        .content_type(&content_type);
    if let Some(key) = &request.api_key {
        let trimmed = key.as_str().trim();
        if !trimmed.is_empty() {
            req = req.header("Authorization", format!("Bearer {trimmed}"));
        }
    }
    let mut response = req
        .config()
        .timeout_global(Some(TRANSCRIBE_TIMEOUT))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .send(&body)
        .map_err(|error| {
            RequestFailure::retryable(format!(
                "Could not reach {}: {}",
                crate::net::host(endpoint),
                crate::net::reason(&error)
            ))
        })?;

    if cancel.is_cancelled() {
        return Err(RequestFailure::non_retryable(
            "Transcription was cancelled.",
        ));
    }
    let status = response.status().as_u16();
    if status != 200 {
        let retryable = status == 429 || status >= 500;
        let msg = match status {
            401 | 403 => {
                format!("Remote transcription rejected (HTTP {status}). Check your API key.")
            }
            429 => "Remote transcription rate-limited (HTTP 429).".to_owned(),
            code => format!("Remote transcription failed (HTTP {code})."),
        };
        return Err(if retryable {
            RequestFailure::retryable(msg)
        } else {
            RequestFailure::non_retryable(msg)
        });
    }

    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES + 1)
        .read_to_vec()
        .map_err(|error| {
            RequestFailure::non_retryable(format!(
                "Failed to read response from {}: {}",
                crate::net::host(endpoint),
                crate::net::reason(&error)
            ))
        })?;
    if bytes.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(RequestFailure::non_retryable(
            "Remote transcription response exceeded 1 MiB.",
        ));
    }

    #[derive(Deserialize)]
    struct TranscriptJson {
        text: String,
    }
    let parsed: TranscriptJson = serde_json::from_slice(&bytes).map_err(|_| {
        RequestFailure::non_retryable("Remote endpoint did not return valid transcription JSON.")
    })?;
    if cancel.is_cancelled() {
        return Err(RequestFailure::non_retryable(
            "Transcription was cancelled.",
        ));
    }
    let trimmed = parsed.text.trim();
    if trimmed.is_empty() {
        return Err(RequestFailure::non_retryable(
            "Remote transcript was empty.",
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn build_multipart(
    boundary: &str,
    model: &str,
    language: Option<&str>,
    prompt: Option<&str>,
    format: AudioFormat,
    audio: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(
        256 + boundary.len()
            + model.len()
            + audio.len()
            + language.map_or(0, str::len)
            + prompt.map_or(0, str::len),
    );
    push_field(&mut body, boundary, "model", model);
    push_field(&mut body, boundary, "response_format", "json");
    push_field(&mut body, boundary, "temperature", "0");
    if let Some(language) = language.filter(|value| !value.is_empty() && *value != "auto") {
        push_field(&mut body, boundary, "language", language);
    }
    if let Some(prompt) = prompt.filter(|value| !value.is_empty()) {
        push_field(&mut body, boundary, "prompt", prompt);
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"");
    body.extend_from_slice(format.filename().as_bytes());
    body.extend_from_slice(b"\"\r\nContent-Type: ");
    body.extend_from_slice(format.content_type().as_bytes());
    body.extend_from_slice(b"\r\n\r\n");
    body.extend_from_slice(audio);
    body.extend_from_slice(b"\r\n--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");
    body
}

fn push_field(body: &mut Vec<u8>, boundary: &str, name: &str, value: &str) {
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"");
    body.extend_from_slice(name.as_bytes());
    body.extend_from_slice(b"\"\r\n\r\n");
    body.extend_from_slice(value.as_bytes());
    body.extend_from_slice(b"\r\n");
}

fn random_boundary() -> String {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).expect("system randomness is unavailable");
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut boundary = String::with_capacity(11 + bytes.len() * 2);
    boundary.push_str("hex-remote-");
    for byte in bytes {
        boundary.push(HEX[(byte >> 4) as usize] as char);
        boundary.push(HEX[(byte & 0x0f) as usize] as char);
    }
    boundary
}
