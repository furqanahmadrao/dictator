//! First-run onboarding choice overlay: lets the user pick Local (on-device)
//! vs. Cloud / Remote before any local model download starts.

use rune::{El, col, el, row, text};
use rune_kit::TextInput;

use super::super::controls::{ButtonKind, Choice, Paint, button, select_sized};
use super::super::settings::toggle_menu;
use super::super::{Menu, Ui};
use super::settings::provider_label;
use super::{ConnectionState, OnboardingGate, start_fetch_models, start_test_connection};
use crate::desktop::i18n::tr;
use crate::remote_speech::{RemoteProviderPreset, SpeechBackend};

const CARD_W: f32 = 520.0;
const FIELD_W: f32 = 360.0;

/// Renders the Local-vs-Remote onboarding overlay while the gate is active.
/// Returns `None` once the user has chosen (or for non-live fixtures/goldens).
pub(in crate::rune_ui) fn overlay(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> Option<El> {
    if !ui.live() || !ui.remote_speech.gate_active() {
        return None;
    }
    let body = match ui.remote_speech.gate {
        OnboardingGate::ChooseMode | OnboardingGate::ConfigureRemote => {
            configure_remote_card(ui, p, layer)
        }
        OnboardingGate::Done => return None,
    };

    Some(
        col()
            .key("remote-speech-onboarding-overlay")
            .w_full()
            .h_full()
            .fill(p.k.c.bg_deep)
            .center_y()
            .justify_center()
            .px(24.0)
            .py(24.0)
            .child(body),
    )
}

fn configure_remote_card(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> El {
    let provider = ui.settings.remote_speech.provider;
    let provider_select = select_sized(
        p,
        "onboarding-remote-provider",
        tr("Remote provider"),
        provider_label(provider),
        None,
        ui.open == Some(Menu::Pick("onboarding-remote-provider")),
        RemoteProviderPreset::ALL
            .into_iter()
            .map(|preset| Choice {
                label: provider_label(preset).to_owned(),
                detail: None,
                selected: provider == preset,
                choose: Box::new(move |ui| {
                    ui.open = None;
                    ui.remote_speech.reset_for_provider(preset);
                    ui.update(|settings| {
                        settings.remote_speech.provider = preset;
                        settings.remote_speech.model = preset.default_model().to_owned();
                    });
                }),
            })
            .collect(),
        |ui| toggle_menu(ui, Menu::Pick("onboarding-remote-provider")),
        layer,
        FIELD_W,
    );

    let key_input = TextInput::new(&ui.remote_speech.api_key)
        .placeholder(if provider.requires_api_key() {
            tr("Paste API key")
        } else {
            tr("Optional for self-hosted servers")
        })
        .label(tr("API key"))
        .width(Some(FIELD_W))
        .secure()
        .revealed(false)
        .on_edit(|ui: &mut Ui| &mut ui.remote_speech.api_key)
        .build(p.k)
        .key("onboarding-remote-api-key");

    let active_model = ui.settings.remote_speech.effective_model();
    let model_select = select_sized(
        p,
        "onboarding-remote-model",
        tr("Remote model"),
        &active_model,
        None,
        ui.open == Some(Menu::Pick("onboarding-remote-model")),
        ui.remote_speech
            .available_models(provider)
            .into_iter()
            .map(|id| {
                let selected = id == active_model;
                let choice_id = id.clone();
                Choice {
                    label: id,
                    detail: None,
                    selected,
                    choose: Box::new(move |ui| {
                        ui.open = None;
                        ui.remote_speech.model = rune::TextEdit::new(choice_id.clone());
                        ui.update(|settings| settings.remote_speech.model = choice_id.clone());
                    }),
                }
            })
            .collect(),
        |ui| toggle_menu(ui, Menu::Pick("onboarding-remote-model")),
        layer,
        240.0,
    );

    let model_row = row()
        .key("onboarding-remote-model-row")
        .gap(8.0)
        .center_y()
        .child(model_select)
        .child(button(
            p,
            "onboarding-fetch-models",
            if ui.remote_speech.fetching_models {
                tr("Fetching…")
            } else {
                tr("Fetch models")
            },
            ButtonKind::Secondary,
            |ui: &mut Ui, _| start_fetch_models(ui),
        ));

    let manual_model = TextInput::new(&ui.remote_speech.model)
        .placeholder(provider.default_model())
        .label(tr("Custom model ID"))
        .width(Some(FIELD_W))
        .on_edit(|ui: &mut Ui| &mut ui.remote_speech.model)
        .build(p.k)
        .key("onboarding-remote-custom-model");

    let status_text = match &ui.remote_speech.connection {
        ConnectionState::Idle => ui
            .remote_speech
            .model_note
            .as_deref()
            .unwrap_or_else(|| tr("No local model will be downloaded.")),
        ConnectionState::Testing => tr("Connecting to remote endpoint…"),
        ConnectionState::Ok(msg) => msg.as_str(),
        ConnectionState::Error(err) => err.as_str(),
    };
    let status_color = match &ui.remote_speech.connection {
        ConnectionState::Error(_) => p.danger(),
        _ => p.k.c.text_muted,
    };

    let mut card = col()
        .key("remote-speech-configure-card")
        .w(CARD_W)
        .px(24.0)
        .py(24.0)
        .gap(14.0)
        .fill(p.k.c.bg_base)
        .radius(p.k.radius.lg)
        .border(p.hair, p.k.c.border_muted)
        .child(
            text(tr("Set up Dictator"))
                .font(p.title())
                .color(p.k.c.text_base),
        )
        .child(provider_select);

    if provider == RemoteProviderPreset::Custom {
        let url_input = TextInput::new(&ui.remote_speech.base_url)
            .placeholder(tr("https://api.example.com/v1"))
            .label(tr("Endpoint base URL"))
            .width(Some(FIELD_W))
            .on_edit(|ui: &mut Ui| &mut ui.remote_speech.base_url)
            .build(p.k)
            .key("onboarding-remote-base-url");
        card = card.child(url_input);
    }

    card.child(key_input)
        .child(model_row)
        .child(manual_model)
        .child(text(status_text).font(p.description()).color(status_color))
        .child(
            row()
                .key("onboarding-remote-actions")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(button(
                    p,
                    "onboarding-remote-test",
                    if matches!(ui.remote_speech.connection, ConnectionState::Testing) {
                        tr("Testing…")
                    } else {
                        tr("Test connection")
                    },
                    ButtonKind::Secondary,
                    |ui: &mut Ui, _| start_test_connection(ui),
                ))
                .child(el().grow(1.0))
                .child(button(
                    p,
                    "onboarding-remote-continue",
                    tr("Continue"),
                    ButtonKind::Primary,
                    |ui: &mut Ui, _| {
                        let mut candidate = ui.settings.clone();
                        ui.remote_speech.project(&mut candidate);
                        candidate.remote_speech.backend = SpeechBackend::Remote;
                        let _ = ui.commit(candidate);
                        ui.remote_speech.gate = OnboardingGate::Done;
                    },
                )),
        )
}
