//! Shared dictation dispatch seam for Windows, Linux, and macOS.
//!
//! Keeps all OS listeners free of remote-provider branching: each listener
//! calls `PendingDictation::submit(...)` and `PendingDictation::wait()`.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::Result;
use transcribe_cpp::CancelToken;

use super::config::SpeechBackend;
use super::keys::resolve_key;
use super::openai_compat::{TranscribeRequest, transcribe_with_retry};
use super::runtime_settings;
use crate::transcription::engine::PendingTranscript;
#[cfg(not(target_os = "macos"))]
use crate::transcription::engine::{LiveStream, PauseChunks, TranscriptionEngine};
use crate::transcription::models::TranscriptionSelection;

/// Settlement result returned to any desktop dictation output worker.
pub(crate) struct SettledDictation {
    pub(crate) text: Result<String, String>,
    pub(crate) provider: &'static str,
    pub(crate) source: String,
    pub(crate) finish_ms: u64,
}

struct PendingRemote {
    reply: mpsc::Receiver<Result<String, String>>,
    cancel: CancelToken,
    provider_label: &'static str,
}

impl Drop for PendingRemote {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// An in-flight dictation job: local-only, remote-only, or remote with
/// optional local fallback.
pub(crate) struct PendingDictation {
    local: Option<PendingTranscript>,
    remote: Option<PendingRemote>,
    remote_config_error: Option<String>,
}

impl PendingDictation {
    /// Submits a finished dictation clip according to the active `SpeechBackend`.
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn submit(
        engine: &TranscriptionEngine,
        stream: Option<LiveStream>,
        pause_chunks: Option<PauseChunks>,
        samples: Vec<f32>,
        selection: &TranscriptionSelection,
    ) -> Result<Self> {
        Self::submit_with_local(samples, selection, |local_samples| {
            engine.finish(stream, pause_chunks, local_samples)
        })
    }

    /// Submits a finished dictation clip using a caller-supplied local finish
    /// closure (used by macOS's `finish_with_chunks` and by `submit`).
    pub(crate) fn submit_with_local(
        samples: Vec<f32>,
        selection: &TranscriptionSelection,
        start_local: impl FnOnce(Vec<f32>) -> Result<PendingTranscript>,
    ) -> Result<Self> {
        let settings = runtime_settings();
        if settings.backend == SpeechBackend::Local {
            let local = start_local(samples)?;
            return Ok(Self {
                local: Some(local),
                remote: None,
                remote_config_error: None,
            });
        }

        let prompt = crate::dictation::vocabulary::for_dictation(|| {
            crate::dictation::vocabulary::transcription_prompt(500)
        });
        let base_url = settings.effective_base_url();
        let model = settings.effective_model();
        let api_key = resolve_key(&settings);
        let provider_label = settings.provider.as_str();

        let (remote, remote_config_error) = if settings.provider.requires_api_key()
            && api_key.is_none()
        {
            (
                None,
                Some(format!(
                    "Remote API key is not set. Add your {} key in Settings -> General.",
                    settings.provider.display_name()
                )),
            )
        } else if base_url.is_empty() {
            (
                None,
                Some(
                    "Remote endpoint URL is empty. Configure it in Settings -> General.".to_owned(),
                ),
            )
        } else {
            let cancel = CancelToken::new();
            let request = TranscribeRequest {
                samples: samples.clone(),
                language: Some(selection.language.clone()),
                prompt,
                base_url,
                model,
                api_key,
            };
            (Some(spawn_remote(request, cancel, provider_label)), None)
        };

        let local = if settings.fallback_to_local
            && crate::desktop::onboarding::local_model_installed(selection)
        {
            start_local(samples).ok()
        } else {
            None
        };

        Ok(Self {
            local,
            remote,
            remote_config_error,
        })
    }

    /// Waits for transcription to complete, applying optional local fallback
    /// only when enabled and started.
    pub(crate) fn wait(mut self) -> SettledDictation {
        let started = Instant::now();
        match (self.remote.take(), self.local.take()) {
            (None, Some(local)) => settle_local_only(local),
            (Some(remote), None) => settle_remote_only(remote, started),
            (None, None) => SettledDictation {
                text: Err(self
                    .remote_config_error
                    .unwrap_or_else(|| "Remote speech provider is not configured.".to_owned())),
                provider: "remote",
                source: "remote".to_owned(),
                finish_ms: 0,
            },
            (Some(remote), Some(local)) => {
                let remote_result = wait_remote(remote);
                match remote_result {
                    Ok((text, provider)) => {
                        drop(local);
                        SettledDictation {
                            text: Ok(text),
                            provider,
                            source: "remote".to_owned(),
                            finish_ms: started.elapsed().as_millis() as u64,
                        }
                    }
                    Err(remote_error) => {
                        tracing::warn!(
                            error = %remote_error,
                            "remote transcription failed; falling back to local model"
                        );
                        settle_local_only(local)
                    }
                }
            }
        }
    }
}

fn spawn_remote(
    request: TranscribeRequest,
    cancel: CancelToken,
    provider_label: &'static str,
) -> PendingRemote {
    let (sender, reply) = mpsc::channel();
    let thread_sender = sender.clone();
    let worker_cancel = cancel.clone();
    let started = thread::Builder::new()
        .name("hex-remote-speech".into())
        .spawn(move || {
            let result = transcribe_with_retry(&request, &worker_cancel);
            if let Err(error) = &result {
                tracing::warn!(
                    host = crate::net::host(&request.base_url),
                    %error,
                    "remote transcription failed"
                );
            }
            let _ = thread_sender.send(result);
        });
    if let Err(error) = started {
        let _ = sender.send(Err(format!(
            "Failed to start remote speech worker: {error}"
        )));
    }
    PendingRemote {
        reply,
        cancel,
        provider_label,
    }
}

fn wait_remote(remote: PendingRemote) -> Result<(String, &'static str), String> {
    loop {
        match remote.reply.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(text)) => {
                if remote.cancel.is_cancelled() {
                    return Err("Transcription was cancelled.".into());
                }
                return Ok((text, remote.provider_label));
            }
            Ok(Err(error)) => return Err(error),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("Remote transcription worker disconnected.".into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) if remote.cancel.is_cancelled() => {
                return Err("Transcription was cancelled.".into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

fn settle_remote_only(remote: PendingRemote, started: Instant) -> SettledDictation {
    let provider = remote.provider_label;
    let text = wait_remote(remote).map(|(text, _)| text);
    SettledDictation {
        text,
        provider,
        source: "remote".to_owned(),
        finish_ms: started.elapsed().as_millis() as u64,
    }
}

fn settle_local_only(local: PendingTranscript) -> SettledDictation {
    match local.wait() {
        Ok(transcribed) => SettledDictation {
            text: Ok(transcribed.text),
            provider: "local",
            source: transcribed.source.label().to_owned(),
            finish_ms: transcribed.finish_ms,
        },
        Err(error) => SettledDictation {
            text: Err(error),
            provider: "local",
            source: "unavailable".to_owned(),
            finish_ms: 0,
        },
    }
}
