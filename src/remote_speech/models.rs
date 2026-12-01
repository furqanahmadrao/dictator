//! Dynamic model discovery via `GET {base_url}/models` with graceful fallback
//! to static preset lists.

use std::time::Duration;

use serde::Deserialize;

use super::config::{RemoteProviderPreset, RemoteSpeechSettings};
use super::keys::resolve_key;
use super::openai_compat::{agent_for, validate_base_url};

const FETCH_TIMEOUT: Duration = Duration::from_secs(12);
const MAX_MODELS_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ModelFetchResult {
    pub(crate) models: Vec<String>,
    pub(crate) fetched_dynamically: bool,
    pub(crate) note: Option<String>,
}

/// Fetches available model IDs from `{base_url}/models`, prioritizing speech
/// models. Falls back to the preset's static list if `/models` is unavailable
/// or returns an error.
pub(crate) fn fetch_models(settings: &RemoteSpeechSettings) -> ModelFetchResult {
    let fallback = static_models_for(settings.provider);
    let base_url = match validate_base_url(&settings.effective_base_url()) {
        Ok(url) => url,
        Err(reason) => {
            return ModelFetchResult {
                models: fallback,
                fetched_dynamically: false,
                note: Some(reason),
            };
        }
    };
    let key = resolve_key(settings);
    if settings.provider.requires_api_key() && key.is_none() {
        return ModelFetchResult {
            models: fallback,
            fetched_dynamically: false,
            note: Some(format!(
                "Enter your {} API key to fetch models dynamically.",
                settings.provider.display_name()
            )),
        };
    }

    let url = format!("{base_url}/models");
    let agent = agent_for(&url, FETCH_TIMEOUT);
    let mut req = agent.get(&url).header("Accept", "application/json");
    if let Some(key) = &key {
        req = req.header("Authorization", format!("Bearer {}", key.as_str().trim()));
    }
    let mut response = match req.call() {
        Ok(response) => response,
        Err(error) => {
            return ModelFetchResult {
                models: fallback,
                fetched_dynamically: false,
                note: Some(format!(
                    "Could not fetch models from {}: {}",
                    crate::net::host(&url),
                    crate::net::reason(&error)
                )),
            };
        }
    };
    let status = response.status().as_u16();
    if status != 200 {
        return ModelFetchResult {
            models: fallback,
            fetched_dynamically: false,
            note: Some(format!(
                "Model listing returned HTTP {status}; using static list."
            )),
        };
    }
    let bytes = match response
        .body_mut()
        .with_config()
        .limit(MAX_MODELS_BYTES + 1)
        .read_to_vec()
    {
        Ok(bytes) if (bytes.len() as u64) <= MAX_MODELS_BYTES => bytes,
        _ => {
            return ModelFetchResult {
                models: fallback,
                fetched_dynamically: false,
                note: Some("Could not read /models response; using static list.".into()),
            };
        }
    };

    match parse_model_ids(&bytes) {
        Ok(ids) if !ids.is_empty() => ModelFetchResult {
            models: prioritize_speech_models(ids),
            fetched_dynamically: true,
            note: None,
        },
        _ => ModelFetchResult {
            models: fallback,
            fetched_dynamically: false,
            note: Some("No models returned by /models; using static list.".into()),
        },
    }
}

pub(crate) fn static_models_for(provider: RemoteProviderPreset) -> Vec<String> {
    provider
        .static_models()
        .iter()
        .map(|&id| id.to_owned())
        .collect()
}

pub(crate) fn parse_model_ids(bytes: &[u8]) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct ModelEntry {
        id: String,
    }
    #[derive(Deserialize)]
    struct ModelsResponse {
        data: Vec<ModelEntry>,
    }
    let parsed: ModelsResponse =
        serde_json::from_slice(bytes).map_err(|_| "invalid /models JSON".to_owned())?;
    let mut ids: Vec<String> = parsed
        .data
        .into_iter()
        .map(|entry| entry.id.trim().to_owned())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// Keeps speech/transcription models first if any match; otherwise returns all
/// discovered models (for custom endpoints with arbitrary model IDs).
pub(crate) fn prioritize_speech_models(ids: Vec<String>) -> Vec<String> {
    let speech: Vec<String> = ids
        .iter()
        .filter(|id| looks_like_speech_model(id))
        .cloned()
        .collect();
    if speech.is_empty() { ids } else { speech }
}

fn looks_like_speech_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    ["whisper", "transcribe", "stt", "asr", "parakeet", "speech"]
        .iter()
        .any(|needle| lower.contains(needle))
}
