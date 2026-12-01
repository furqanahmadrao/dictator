//! Settings → General rows for choosing Local vs. Cloud / Remote transcription
//! and configuring the active remote speech provider.

use rune::{El, row};
use rune_kit::TextInput;

use super::super::controls::{
    ButtonKind, CardRow, Choice, Paint, button, select_sized, setting_row,
};
use super::super::settings::toggle_menu;
use super::super::{Menu, Ui};
use super::{ConnectionState, start_fetch_models, start_test_connection};
use crate::desktop::i18n::tr;
use crate::remote_speech::RemoteProviderPreset;

const PROVIDER_WIDTH: f32 = 220.0;
const INPUT_WIDTH: f32 = 280.0;
const MODEL_WIDTH: f32 = 220.0;

pub(in crate::rune_ui) fn rows(ui: &Ui, p: Paint, layer: &mut Vec<El>) -> Vec<CardRow> {
    let mut rows = Vec::<CardRow>::new();
    let provider = ui.settings.remote_speech.provider;
    let provider_select = select_sized(
        p,
        "remote-speech-provider",
        tr("Remote provider"),
        provider_label(provider),
        None,
        ui.open == Some(Menu::Pick("remote-speech-provider")),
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
        |ui| toggle_menu(ui, Menu::Pick("remote-speech-provider")),
        layer,
        PROVIDER_WIDTH,
    );
    rows.push(
        setting_row(
            p,
            "remote-speech-provider",
            tr("Remote provider"),
            Some(tr(
                "Choose a built-in provider or any OpenAI-compatible endpoint.",
            )),
            provider_select,
        )
        .into(),
    );

    if provider == RemoteProviderPreset::Custom {
        let url_input = TextInput::new(&ui.remote_speech.base_url)
            .placeholder(tr("https://api.example.com/v1"))
            .label(tr("Endpoint base URL"))
            .width(Some(INPUT_WIDTH))
            .on_edit(|ui: &mut Ui| &mut ui.remote_speech.base_url)
            .build(p.k)
            .key("remote-speech-base-url-input");
        rows.push(
            setting_row(
                p,
                "remote-speech-base-url",
                tr("Endpoint base URL"),
                Some(tr("OpenAI-compatible base URL (for example https://api.groq.com/openai/v1 or http://localhost:8000/v1).")),
                url_input,
            )
            .into(),
        );
    }

    let key_input = TextInput::new(&ui.remote_speech.api_key)
        .placeholder(if provider.requires_api_key() {
            tr("Paste API key")
        } else {
            tr("Optional for self-hosted servers")
        })
        .label(tr("API key"))
        .width(Some(INPUT_WIDTH))
        .secure()
        .revealed(false)
        .on_edit(|ui: &mut Ui| &mut ui.remote_speech.api_key)
        .build(p.k)
        .key("remote-speech-api-key-input");
    rows.push(setting_row(p, "remote-speech-api-key", tr("API key"), None, key_input).into());

    let active_model = ui.settings.remote_speech.effective_model();
    let models = ui.remote_speech.available_models(provider);
    let model_select = select_sized(
        p,
        "remote-speech-model",
        tr("Remote model"),
        &active_model,
        None,
        ui.open == Some(Menu::Pick("remote-speech-model")),
        models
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
        |ui| toggle_menu(ui, Menu::Pick("remote-speech-model")),
        layer,
        MODEL_WIDTH,
    );
    let refresh_label = if ui.remote_speech.fetching_models {
        tr("Fetching…")
    } else {
        tr("Fetch models")
    };
    let model_controls = row()
        .key("remote-speech-model-controls")
        .gap(8.0)
        .center_y()
        .child(model_select)
        .child(button(
            p,
            "remote-speech-fetch-models",
            refresh_label,
            ButtonKind::Secondary,
            |ui: &mut Ui, _| start_fetch_models(ui),
        ));
    let model_desc = ui
        .remote_speech
        .model_note
        .as_deref()
        .unwrap_or_else(|| tr("Pick a fetched model or type a custom model ID below."));
    rows.push(
        setting_row(
            p,
            "remote-speech-model",
            tr("Remote model"),
            Some(model_desc),
            model_controls,
        )
        .into(),
    );

    let custom_model_input = TextInput::new(&ui.remote_speech.model)
        .placeholder(provider.default_model())
        .label(tr("Custom model ID"))
        .width(Some(INPUT_WIDTH))
        .on_edit(|ui: &mut Ui| &mut ui.remote_speech.model)
        .build(p.k)
        .key("remote-speech-custom-model-input");
    rows.push(
        setting_row(
            p,
            "remote-speech-custom-model",
            tr("Custom model ID"),
            None,
            custom_model_input,
        )
        .into(),
    );

    let (test_label, test_detail) = match &ui.remote_speech.connection {
        ConnectionState::Idle => (
            tr("Test connection"),
            tr("Verify your endpoint and API key."),
        ),
        ConnectionState::Testing => (tr("Testing…"), tr("Connecting to remote endpoint…")),
        ConnectionState::Ok(msg) => (tr("Test connection"), msg.as_str()),
        ConnectionState::Error(err) => (tr("Test connection"), err.as_str()),
    };
    rows.push(
        setting_row(
            p,
            "remote-speech-test",
            tr("Connection"),
            Some(test_detail),
            button(
                p,
                "remote-speech-test-btn",
                test_label,
                ButtonKind::Secondary,
                |ui: &mut Ui, _| start_test_connection(ui),
            ),
        )
        .into(),
    );

    rows
}

pub(super) fn provider_label(provider: RemoteProviderPreset) -> &'static str {
    match provider {
        RemoteProviderPreset::Groq => tr("Groq"),
        RemoteProviderPreset::OpenAi => tr("OpenAI"),
        RemoteProviderPreset::Custom => tr("Custom OpenAI-compatible"),
    }
}
