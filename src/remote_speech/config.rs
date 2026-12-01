//! Configuration types and built-in presets for remote speech providers.

use serde::{Deserialize, Serialize};

use super::keys::RemoteApiKey;

/// Which transcription backend dictation uses. Dictator defaults to `Remote`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechBackend {
    Local,
    #[default]
    Remote,
}

/// Built-in OpenAI-compatible presets plus a custom endpoint option.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteProviderPreset {
    #[default]
    Groq,
    OpenAi,
    Custom,
}

impl RemoteProviderPreset {
    pub const ALL: [Self; 3] = [Self::Groq, Self::OpenAi, Self::Custom];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Groq => "groq",
            Self::OpenAi => "open_ai",
            Self::Custom => "custom",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Groq => "Groq",
            Self::OpenAi => "OpenAI",
            Self::Custom => "Custom OpenAI-compatible",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Groq => "https://api.groq.com/openai/v1",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Custom => "",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Groq => "whisper-large-v3",
            Self::OpenAi => "gpt-4o-mini-transcribe",
            Self::Custom => "whisper-1",
        }
    }

    /// Static model list shown before a dynamic `/models` fetch or when the
    /// endpoint does not expose `/models`.
    pub fn static_models(self) -> &'static [&'static str] {
        match self {
            Self::Groq => &["whisper-large-v3", "whisper-large-v3-turbo"],
            Self::OpenAi => &["gpt-4o-mini-transcribe", "gpt-4o-transcribe", "whisper-1"],
            Self::Custom => &["whisper-1"],
        }
    }

    pub fn env_var_name(self) -> &'static str {
        match self {
            Self::Groq => "GROQ_API_KEY",
            Self::OpenAi => "OPENAI_API_KEY",
            Self::Custom => "HEX_REMOTE_SPEECH_API_KEY",
        }
    }

    pub fn key_file_name(self) -> &'static str {
        match self {
            Self::Groq => "groq.key",
            Self::OpenAi => "openai.key",
            Self::Custom => "remote-speech.key",
        }
    }

    /// Custom endpoints may point at self-hosted LAN/loopback servers that
    /// require no API key.
    pub fn requires_api_key(self) -> bool {
        !matches!(self, Self::Custom)
    }
}

/// Persisted remote speech configuration under `AppSettings::remote_speech`.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct RemoteSpeechSettings {
    pub backend: SpeechBackend,
    pub provider: RemoteProviderPreset,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<RemoteApiKey>,
    pub fallback_to_local: bool,
}

impl RemoteSpeechSettings {
    /// Returns the trimmed base URL without a trailing slash.
    pub fn effective_base_url(&self) -> String {
        let raw = match self.provider {
            RemoteProviderPreset::Custom => self.base_url.trim(),
            preset => preset.default_base_url(),
        };
        raw.trim_end_matches('/').to_owned()
    }

    /// Returns the active model ID, falling back to the preset default when
    /// the user has not typed or picked a specific model yet.
    pub fn effective_model(&self) -> String {
        let trimmed = self.model.trim();
        if trimmed.is_empty() {
            self.provider.default_model().to_owned()
        } else {
            trimmed.to_owned()
        }
    }
}
