//! Modular remote speech-to-text providers (Groq, OpenAI, and custom
//! OpenAI-compatible endpoints). Local transcription remains Hex's default;
//! remote providers run only when `RemoteSpeechSettings::backend` is `Remote`.

pub(crate) mod audio;
pub(crate) mod config;
pub(crate) mod dispatch;
pub(crate) mod keys;
pub(crate) mod models;
pub(crate) mod openai_compat;
#[cfg(test)]
mod tests;

pub use config::{RemoteProviderPreset, RemoteSpeechSettings, SpeechBackend};
pub(crate) use dispatch::PendingDictation;
pub(crate) use models::{ModelFetchResult, fetch_models};
pub(crate) use openai_compat::test_connection;

use std::sync::{LazyLock, Mutex, MutexGuard};

static RUNTIME: LazyLock<Mutex<RemoteSpeechSettings>> =
    LazyLock::new(|| Mutex::new(RemoteSpeechSettings::default()));

fn runtime_state() -> MutexGuard<'static, RemoteSpeechSettings> {
    RUNTIME.lock().unwrap_or_else(|error| error.into_inner())
}

/// Snapshots the live settings into the process-wide remote speech state.
pub(crate) fn set_runtime(settings: &RemoteSpeechSettings) {
    *runtime_state() = settings.clone();
}

/// Returns a snapshot of the active remote speech settings.
pub(crate) fn runtime_settings() -> RemoteSpeechSettings {
    runtime_state().clone()
}

/// Returns the active dictation backend (`Local` or `Remote`).
pub(crate) fn backend() -> SpeechBackend {
    runtime_state().backend
}

/// True when dictation uses a remote provider instead of requiring a local model.
pub(crate) fn is_remote() -> bool {
    backend() == SpeechBackend::Remote
}

/// True when the local transcription engine should stay parked (zero local model
/// loaded in RAM/VRAM) because remote mode is active without local fallback.
#[cfg(not(target_os = "macos"))]
pub(crate) fn should_park_local_engine() -> bool {
    let state = runtime_state();
    state.backend == SpeechBackend::Remote && !state.fallback_to_local
}
