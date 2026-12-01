//! Shared UI state and async helpers for remote speech onboarding and
//! Settings → General.

pub(super) mod onboarding;
pub(super) mod settings;

use std::sync::mpsc;
use std::thread;

use rune::TextEdit;

use super::Ui;
use crate::app_settings::AppSettings;
use crate::remote_speech::{
    ModelFetchResult, RemoteProviderPreset, RemoteSpeechSettings, SpeechBackend, fetch_models,
    keys, test_connection,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum OnboardingGate {
    /// Not active (existing install, fixture, or already chosen).
    #[default]
    Done,
    /// First screen of live onboarding: choose Local vs. Cloud / Remote.
    ChooseMode,
    /// User chose Cloud / Remote: configure provider, key, model, and test.
    ConfigureRemote,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) enum ConnectionState {
    #[default]
    Idle,
    Testing,
    Ok(String),
    Error(String),
}

pub(crate) struct RemoteSpeechUi {
    pub(super) gate: OnboardingGate,
    pub(super) api_key: TextEdit,
    pub(super) base_url: TextEdit,
    pub(super) model: TextEdit,
    pub(super) fetched_models: Vec<String>,
    pub(super) fetching_models: bool,
    pub(super) model_note: Option<String>,
    pub(super) connection: ConnectionState,
    model_rx: Option<mpsc::Receiver<ModelFetchResult>>,
    test_rx: Option<mpsc::Receiver<Result<String, String>>>,
}

impl RemoteSpeechUi {
    pub(super) fn from_settings(settings: &RemoteSpeechSettings, show_gate: bool) -> Self {
        Self {
            gate: if show_gate {
                OnboardingGate::ConfigureRemote
            } else {
                OnboardingGate::Done
            },
            api_key: TextEdit::new(keys::draft_text(&settings.api_key)),
            base_url: TextEdit::new(settings.base_url.clone()),
            model: TextEdit::new(settings.model.clone()),
            fetched_models: crate::remote_speech::models::static_models_for(settings.provider),
            fetching_models: false,
            model_note: None,
            connection: ConnectionState::Idle,
            model_rx: None,
            test_rx: None,
        }
    }

    /// True while onboarding is waiting on the user to choose Local vs. Remote
    /// (holds local model downloads until Local is chosen).
    pub(super) fn gate_active(&self) -> bool {
        self.gate != OnboardingGate::Done
    }

    /// Projects text-field drafts into `candidate`.
    pub(super) fn project(&self, candidate: &mut AppSettings) {
        candidate.remote_speech.api_key = keys::draft_key(&self.api_key.text);
        candidate.remote_speech.base_url = self.base_url.text.trim().to_owned();
        candidate.remote_speech.model = self.model.text.trim().to_owned();
    }

    pub(super) fn differs(&self, saved: &RemoteSpeechSettings) -> bool {
        keys::draft_key(&self.api_key.text) != saved.api_key
            || self.base_url.text.trim() != saved.base_url.trim()
            || self.model.text.trim() != saved.model.trim()
    }

    pub(super) fn follow_saved(
        &mut self,
        current: &RemoteSpeechSettings,
        saved: &RemoteSpeechSettings,
    ) {
        if !self.differs(current) && saved != current {
            self.api_key = TextEdit::new(keys::draft_text(&saved.api_key));
            self.base_url = TextEdit::new(saved.base_url.clone());
            self.model = TextEdit::new(saved.model.clone());
        }
        if saved.provider != current.provider {
            self.fetched_models = crate::remote_speech::models::static_models_for(saved.provider);
            self.model_note = None;
            self.connection = ConnectionState::Idle;
        }
    }

    pub(super) fn reset_for_provider(&mut self, provider: RemoteProviderPreset) {
        self.fetched_models = crate::remote_speech::models::static_models_for(provider);
        self.model = TextEdit::new(provider.default_model().to_owned());
        self.model_note = None;
        self.connection = ConnectionState::Idle;
    }

    pub(super) fn available_models(&self, provider: RemoteProviderPreset) -> Vec<String> {
        if self.fetched_models.is_empty() {
            crate::remote_speech::models::static_models_for(provider)
        } else {
            self.fetched_models.clone()
        }
    }
}

/// Spawns a background `GET /models` fetch for the current remote settings.
pub(super) fn start_fetch_models(ui: &mut Ui) {
    let mut candidate = ui.settings.clone();
    ui.remote_speech.project(&mut candidate);
    let snapshot = candidate.remote_speech;
    let (tx, rx) = mpsc::channel();
    ui.remote_speech.fetching_models = true;
    ui.remote_speech.model_note = None;
    ui.remote_speech.model_rx = Some(rx);
    let _ = thread::Builder::new()
        .name("hex-remote-models".into())
        .spawn(move || {
            let _ = tx.send(fetch_models(&snapshot));
        });
}

/// Spawns a background connection test against the configured remote endpoint.
pub(super) fn start_test_connection(ui: &mut Ui) {
    let mut candidate = ui.settings.clone();
    ui.remote_speech.project(&mut candidate);
    let snapshot = candidate.remote_speech;
    let (tx, rx) = mpsc::channel();
    ui.remote_speech.connection = ConnectionState::Testing;
    ui.remote_speech.test_rx = Some(rx);
    let _ = thread::Builder::new()
        .name("hex-remote-test".into())
        .spawn(move || {
            let _ = tx.send(test_connection(&snapshot));
        });
}

/// Polls in-flight model-list fetches and connection tests.
pub(super) fn poll(ui: &mut Ui) -> bool {
    let mut changed = false;
    if let Some(rx) = &ui.remote_speech.model_rx {
        match rx.try_recv() {
            Ok(result) => {
                ui.remote_speech.fetched_models = result.models;
                ui.remote_speech.model_note = result.note;
                ui.remote_speech.fetching_models = false;
                ui.remote_speech.model_rx = None;
                changed = true;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                ui.remote_speech.fetching_models = false;
                ui.remote_speech.model_rx = None;
                changed = true;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    if let Some(rx) = &ui.remote_speech.test_rx {
        match rx.try_recv() {
            Ok(Ok(message)) => {
                ui.remote_speech.connection = ConnectionState::Ok(message);
                ui.remote_speech.test_rx = None;
                changed = true;
            }
            Ok(Err(error)) => {
                ui.remote_speech.connection = ConnectionState::Error(error);
                ui.remote_speech.test_rx = None;
                changed = true;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                ui.remote_speech.connection =
                    ConnectionState::Error("Connection test stopped unexpectedly.".into());
                ui.remote_speech.test_rx = None;
                changed = true;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }
    changed
}

pub(super) fn is_remote(ui: &Ui) -> bool {
    ui.settings.remote_speech.backend == SpeechBackend::Remote
}
