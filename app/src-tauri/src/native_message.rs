use hp_core::UiMessage;
use tauri::Runtime;
use tauri::ipc::{CommandArg, CommandItem, InvokeError};

/// Chaque appel choisit la représentation de l'erreur, indépendamment de la langue.
pub(crate) struct NativeMessages(bool);

impl<'a, R: Runtime> CommandArg<'a, R> for NativeMessages {
    fn from_command(command: CommandItem<'a, R>) -> Result<Self, InvokeError> {
        Ok(Self(
            command
                .message
                .headers()
                .get("x-hp-native-messages")
                .is_some_and(|value| value == "1"),
        ))
    }
}

impl NativeMessages {
    pub fn structured(&self) -> bool {
        self.0
    }

    pub fn reply<T>(self, result: Result<T, UiMessage>) -> Result<T, InvokeError> {
        result.map_err(|error| {
            if self.0 {
                InvokeError::from(error)
            } else {
                InvokeError::from(error.to_string())
            }
        })
    }
}

pub fn serialize_advice<S: serde::Serializer>(advice: &hp_core::Advice, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::Serialize;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct AdviceView<'a> {
        #[serde(flatten)]
        advice: &'a hp_core::Advice,
        #[serde(skip_serializing_if = "Option::is_none")]
        title_message: Option<&'a UiMessage>,
        #[serde(skip_serializing_if = "Option::is_none")]
        sentence_message: Option<&'a UiMessage>,
    }

    AdviceView {
        advice,
        title_message: advice.title_message.as_ref(),
        sentence_message: advice.sentence_message.as_ref(),
    }
    .serialize(serializer)
}

pub fn serialize_color<S: serde::Serializer>(
    report: &hp_process::color::ColorAnalysis,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::Serialize;
    color_view(report)
        .map_err(serde::ser::Error::custom)?
        .serialize(serializer)
}

pub fn color_view(report: &hp_process::color::ColorAnalysis) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(report)?;
    value["advice"] = serialize_advice(&report.advice, serde_json::value::Serializer)?;
    Ok(value)
}

pub fn serialize_analysis<S: serde::Serializer>(
    analysis: &Option<hp_analyze::Analysis>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::Serialize;

    let mut value = serde_json::to_value(analysis).map_err(serde::ser::Error::custom)?;
    if let Some(message) = analysis
        .as_ref()
        .and_then(|analysis| analysis.image_type.reason_message.as_ref())
    {
        value["imageType"]["reasonMessage"] = serde_json::to_value(message).map_err(serde::ser::Error::custom)?;
    }
    if let Some(object) = analysis.as_ref().and_then(|analysis| analysis.object.as_ref()) {
        value["object"] = object_view(object).map_err(serde::ser::Error::custom)?;
    }
    value.serialize(serializer)
}

pub fn object_view(object: &hp_analyze::ObjectMatch) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(object)?;
    if let Some(entry) = hp_analyze::lookup(&object.designation) {
        value["natureMessage"] = serde_json::to_value(UiMessage::new(entry.nature.message_code(), &object.nature))?;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cancellation_keeps_the_legacy_value_and_has_a_stable_code() {
        let result = || Err::<(), _>(UiMessage::cancelled());
        assert_eq!(NativeMessages(false).reply(result()).unwrap_err().0, "annulé");
        assert_eq!(
            NativeMessages(true).reply(result()).unwrap_err().0,
            json!({"code": "operation.cancelled", "args": {}})
        );
    }

    #[test]
    fn opaque_details_are_preserved() {
        let detail = "Original error · <path>";
        let error = NativeMessages(true)
            .reply(Err::<(), _>(UiMessage::unknown(detail)))
            .unwrap_err();
        assert_eq!(
            error.0,
            json!({"code": "operation.failed", "args": {}, "detail": detail})
        );
    }

    // Même condition que l’option « test » de Tauri dans Cargo.toml.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn existing_command_name_negotiates_the_error_representation() {
        use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};

        let app = mock_builder()
            .manage(crate::AppState::default())
            .invoke_handler(tauri::generate_handler![crate::draft_source_key_ipc])
            .build(mock_context(noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        for structured in [false, true] {
            let mut headers = tauri::http::HeaderMap::new();
            if structured {
                headers.insert("x-hp-native-messages", "1".parse().unwrap());
            }
            let result = get_ipc_response(
                &webview,
                tauri::webview::InvokeRequest {
                    cmd: "draft_source_key".into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: "tauri://localhost".parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(json!({"step": 2})),
                    headers,
                    invoke_key: INVOKE_KEY.into(),
                },
            );
            let expected = if structured {
                json!({"code": "error.project.noImage", "args": {}})
            } else {
                json!("aucune image ouverte")
            };
            assert_eq!(result.unwrap_err(), expected);
        }
    }

    #[test]
    fn an_old_advice_keeps_its_original_fields_and_messages_are_view_only() {
        let legacy = json!({"level": "available", "title": "Titre", "sentence": "Phrase"});
        let mut advice: hp_core::Advice = serde_json::from_value(legacy.clone()).unwrap();
        advice.title_message = Some(UiMessage::new("advice.example", "Titre"));
        assert_eq!(serde_json::to_value(&advice).unwrap(), legacy);
        let view = serialize_advice(&advice, serde_json::value::Serializer).unwrap();
        assert_eq!(view["titleMessage"], json!({"code": "advice.example", "args": {}}));
    }
}
