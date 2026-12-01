//! Secret-safe API key wrapper and resolution for remote speech providers.
//!
//! Resolution order:
//! 1. Provider environment variable (`GROQ_API_KEY`, `OPENAI_API_KEY`, or
//!    `HEX_REMOTE_SPEECH_API_KEY`), unless isolated by
//!    `HEX_REMOTE_SPEECH_ALLOW_SYSTEM_KEYS=0` with an overridden data root.
//! 2. Owner-only key file inside `app_paths::application_support_dir()`.
//! 3. Saved `RemoteSpeechSettings::api_key`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::config::{RemoteProviderPreset, RemoteSpeechSettings};

/// An API key whose `Debug` implementation never reveals its bytes.
#[derive(Clone, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct RemoteApiKey(String);

impl RemoteApiKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RemoteApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[redacted]")
    }
}

impl From<String> for RemoteApiKey {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for RemoteApiKey {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

/// Resolves the active API key for `settings`, returning `None` if no non-empty
/// key is configured.
pub(crate) fn resolve_key(settings: &RemoteSpeechSettings) -> Option<RemoteApiKey> {
    if !system_keys_blocked()
        && let Ok(value) = std::env::var(settings.provider.env_var_name())
    {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(RemoteApiKey::from(trimmed));
        }
    }
    if let Some(path) = key_file_path(settings.provider)
        && let Some(key) = read_key_file(&path)
    {
        return Some(key);
    }
    settings
        .api_key
        .as_ref()
        .map(|key| key.as_str().trim())
        .filter(|value| !value.is_empty())
        .map(RemoteApiKey::from)
}

pub(crate) fn key_file_path(provider: RemoteProviderPreset) -> Option<PathBuf> {
    crate::app_paths::support_dir()
        .ok()
        .map(|dir| dir.join(provider.key_file_name()))
}

fn system_keys_blocked() -> bool {
    std::env::var_os("HEX_APPLICATION_SUPPORT_DIR").is_some()
        && std::env::var("HEX_REMOTE_SPEECH_ALLOW_SYSTEM_KEYS").as_deref() == Ok("0")
}

pub(crate) fn read_key_file(path: &Path) -> Option<RemoteApiKey> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            tracing::warn!(
                path = %path.display(),
                "ignoring remote speech key file with group/world permissions"
            );
            return None;
        }
    }
    let contents = fs::read_to_string(path).ok()?;
    let trimmed = contents.trim();
    (!trimmed.is_empty()).then(|| RemoteApiKey::from(trimmed))
}

/// Draft text for a Settings/Onboarding password input field.
pub(crate) fn draft_text(key: &Option<RemoteApiKey>) -> String {
    key.as_ref()
        .map(RemoteApiKey::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Projects draft input text back into `Option<RemoteApiKey>`.
pub(crate) fn draft_key(text: &str) -> Option<RemoteApiKey> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| RemoteApiKey::from(trimmed))
}
