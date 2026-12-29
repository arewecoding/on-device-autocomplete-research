//! The serde subset of LSP 3.17 that the server uses (design L2). Incoming
//! shapes are lenient: unknown fields are ignored. URIs are opaque strings.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// A zero-based line and character, in the negotiated encoding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Position {
    pub line: u32,
    pub character: u32,
}

/// From `start` up to, not including, `end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Range {
    pub start: Position,
    pub end: Position,
}

/// For a field with a default: `null`, a wrong type or a number out of range
/// gives the default too, so that the rest of the message is not lost.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// The document of `didOpen`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TextDocumentItem {
    pub uri: String,
    #[serde(default, deserialize_with = "or_default")]
    pub language_id: String,
    #[serde(default, deserialize_with = "or_default")]
    pub version: i32,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DidOpenParams {
    pub text_document: TextDocumentItem,
}

#[derive(Deserialize)]
pub(crate) struct VersionedTextDocumentIdentifier {
    pub uri: String,
    #[serde(default, deserialize_with = "or_default")]
    pub version: i32,
}

/// One change of `didChange`; without a range it replaces the whole text.
#[derive(Deserialize)]
pub(crate) struct ContentChange {
    #[serde(default)]
    pub range: Option<Range>,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DidChangeParams {
    pub text_document: VersionedTextDocumentIdentifier,
    pub content_changes: Vec<ContentChange>,
}

#[derive(Deserialize)]
pub(crate) struct TextDocumentIdentifier {
    pub uri: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DidCloseParams {
    pub text_document: TextDocumentIdentifier,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompletionContext {
    /// 1 invoked, 2 trigger character, 3 incomplete list.
    #[serde(default, deserialize_with = "or_default")]
    pub trigger_kind: u8,
    /// Read by tests only: the server goes by `trigger_kind` (section 8.4).
    #[cfg(test)]
    #[serde(default)]
    pub trigger_character: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompletionParams {
    pub text_document: TextDocumentIdentifier,
    pub position: Position,
    #[serde(default)]
    pub context: Option<CompletionContext>,
}

#[derive(Deserialize)]
pub(crate) struct DidChangeConfigurationParams {
    #[serde(default)]
    pub settings: Value,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompletionList {
    pub is_incomplete: bool,
    pub items: Vec<CompletionItem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CompletionItem {
    pub label: String,
    /// `CompletionItemKind`.
    pub kind: u8,
    pub detail: String,
    pub filter_text: String,
    pub sort_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preselect: Option<bool>,
    /// 1 plain text, 2 snippet.
    pub insert_text_format: u8,
    pub text_edit: TextEdit,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert_text_mode: Option<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TextEdit {
    pub range: Range,
    pub new_text: String,
}

#[derive(Serialize)]
pub(crate) struct Location {
    pub uri: String,
    pub range: Range,
}

#[derive(Serialize)]
pub(crate) struct DiagnosticRelatedInformation {
    pub location: Location,
    pub message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Diagnostic {
    pub range: Range,
    /// 1 error, 2 warning.
    pub severity: u8,
    /// The camelCase `ErrorKind` name.
    pub code: String,
    pub source: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related_information: Vec<DiagnosticRelatedInformation>,
}

#[derive(Serialize)]
pub(crate) struct PublishDiagnosticsParams {
    pub uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<i32>,
    pub diagnostics: Vec<Diagnostic>,
}

/// The params of `window/logMessage` and `window/showMessage`.
#[derive(Serialize)]
pub(crate) struct MessageParams {
    /// `MessageType`: 1 error, 2 warning, 3 info, 4 log.
    #[serde(rename = "type")]
    pub kind: u8,
    pub message: String,
}

/// Parses the params of a message.
///
/// # Errors
///
/// `invalid params`, followed by the field's name if one is missing. It never
/// quotes a value, which serde's own text can (design 5.1).
pub(crate) fn parse_params<T: DeserializeOwned>(params: Value) -> Result<T, String> {
    serde_json::from_value(params).map_err(|error| {
        let error = error.to_string();
        // Only a name from the types above follows this prefix.
        if error.starts_with("missing field `") {
            format!("invalid params: {error}")
        } else {
            "invalid params".to_owned()
        }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// The URIs that `lsp-types` rejects (F5), their encoded forms and a
    /// scheme without a path.
    const URIS: [&str; 7] = [
        "file:///home/u/a[1].md",
        "file:///C:/My Notes/a.md",
        "file:///home/u/100%.md",
        "file:///home/u/a%5B1%5D.md",
        "file:///c%3A/My%20Notes/a.md",
        "file:///home/u/100%25.md",
        "untitled:Untitled-1",
    ];

    #[test]
    fn uris_pass_through_unchanged() {
        for uri in URIS {
            let open: DidOpenParams =
                parse_params(json!({"textDocument": {"uri": uri, "text": ""}})).unwrap();
            let change: DidChangeParams =
                parse_params(json!({"textDocument": {"uri": uri}, "contentChanges": []})).unwrap();
            let close: DidCloseParams =
                parse_params(json!({"textDocument": {"uri": uri}})).unwrap();
            let complete: CompletionParams = parse_params(json!({
                "textDocument": {"uri": uri},
                "position": {"line": 0, "character": 0}
            }))
            .unwrap();
            assert_eq!(open.text_document.uri, uri);
            assert_eq!(change.text_document.uri, uri);
            assert_eq!(close.text_document.uri, uri);
            assert_eq!(complete.text_document.uri, uri);

            let publish = PublishDiagnosticsParams {
                uri: open.text_document.uri,
                version: None,
                diagnostics: Vec::new(),
            };
            assert_eq!(
                serde_json::to_value(publish).unwrap(),
                json!({"uri": uri, "diagnostics": []})
            );
            let location = Location {
                uri: close.text_document.uri,
                range: Range::default(),
            };
            assert_eq!(serde_json::to_value(location).unwrap()["uri"], uri);
        }
    }

    #[test]
    fn incoming_shapes_are_lenient() {
        let open: DidOpenParams = parse_params(json!({
            "textDocument": {"uri": "u", "text": "t", "extra": 1},
            "extra": {}
        }))
        .unwrap();
        assert_eq!(open.text_document.language_id, "");
        assert_eq!(open.text_document.version, 0);

        let change: DidChangeParams = parse_params(json!({
            "textDocument": {"uri": "u", "version": 2},
            "contentChanges": [
                {"text": "a"},
                {"range": {"start": {"line": 1, "character": 2},
                           "end": {"line": 3, "character": 4}},
                 "rangeLength": 9, "text": "b"}
            ]
        }))
        .unwrap();
        assert_eq!(change.text_document.version, 2);
        assert!(change.content_changes[0].range.is_none());
        assert_eq!(
            change.content_changes[1].range.map(|r| r.end),
            Some(Position {
                line: 3,
                character: 4
            })
        );

        let complete: CompletionParams = parse_params(json!({
            "textDocument": {"uri": "u"},
            "position": {"line": 0, "character": 19},
            "context": {"triggerKind": 2, "triggerCharacter": "\\"}
        }))
        .unwrap();
        let context = complete.context.unwrap();
        assert_eq!(context.trigger_kind, 2);
        assert_eq!(context.trigger_character.as_deref(), Some("\\"));

        let settings: DidChangeConfigurationParams = parse_params(json!({})).unwrap();
        assert_eq!(settings.settings, Value::Null);
    }

    #[test]
    fn a_bad_value_in_a_defaulted_field_gives_the_default() {
        for bad in [json!(null), json!(-1.5), json!(1_u64 << 40), json!([])] {
            let open: DidOpenParams = parse_params(json!({"textDocument":
                {"uri": "u", "languageId": bad, "version": bad, "text": "t"}}))
            .unwrap();
            assert_eq!(open.text_document.language_id, "", "{bad}");
            assert_eq!(open.text_document.version, 0, "{bad}");
            assert_eq!(open.text_document.text, "t");

            let change: DidChangeParams = parse_params(json!({
                "textDocument": {"uri": "u", "version": bad},
                "contentChanges": []
            }))
            .unwrap();
            assert_eq!(change.text_document.version, 0, "{bad}");

            let complete: CompletionParams = parse_params(json!({
                "textDocument": {"uri": "u"},
                "position": {"line": 0, "character": 0},
                "context": {"triggerKind": bad}
            }))
            .unwrap();
            assert_eq!(complete.context.map(|c| c.trigger_kind), Some(0), "{bad}");
        }
    }

    #[test]
    fn errors_name_a_missing_field_and_never_quote_a_value() {
        let error = |params| parse_params::<CompletionParams>(params).err().unwrap();
        assert_eq!(
            error(json!({"textDocument": {"uri": "u"}})),
            "invalid params: missing field `position`"
        );
        assert_eq!(
            error(json!({"textDocument": {}, "position": {"line": 0, "character": 0}})),
            "invalid params: missing field `uri`"
        );
        for params in [
            json!(null),
            json!("secret"),
            json!({"textDocument": "missing field `secret`"}),
            json!({"textDocument": {"uri": "u"}, "position": {"line": "secret"}}),
            json!({"textDocument": {"uri": "u"}, "position": {"line": -1, "character": 0}}),
        ] {
            assert_eq!(error(params), "invalid params");
        }
    }

    /// The items of rows C1 and C2 and the diagnostic of D1 (design 10).
    #[test]
    fn outgoing_shapes_match_the_design() {
        let range = |start, end| Range {
            start: Position {
                line: 0,
                character: start,
            },
            end: Position {
                line: 0,
                character: end,
            },
        };
        let list = CompletionList {
            is_incomplete: true,
            items: vec![CompletionItem {
                label: "\\frac".to_owned(),
                kind: 15,
                detail: "fractions".to_owned(),
                filter_text: "\\frac".to_owned(),
                sort_text: "0000".to_owned(),
                preselect: Some(true),
                insert_text_format: 2,
                text_edit: TextEdit {
                    range: range(4, 7),
                    new_text: "\\\\frac{$1\\}{$2\\}".to_owned(),
                },
                insert_text_mode: None,
            }],
        };
        assert_eq!(
            serde_json::to_value(list).unwrap(),
            json!({"isIncomplete": true, "items": [{
                "label": "\\frac", "kind": 15, "detail": "fractions",
                "filterText": "\\frac", "sortText": "0000", "preselect": true,
                "insertTextFormat": 2,
                "textEdit": {
                    "range": {"start": {"line": 0, "character": 4},
                              "end": {"line": 0, "character": 7}},
                    "newText": "\\\\frac{$1\\}{$2\\}"
                }
            }]})
        );

        let diagnostic = Diagnostic {
            range: range(9, 10),
            severity: 1,
            code: "unclosed".to_owned(),
            source: "katex",
            message: "m".to_owned(),
            related_information: vec![DiagnosticRelatedInformation {
                location: Location {
                    uri: "u".to_owned(),
                    range: range(11, 11),
                },
                message: "the formula ends here".to_owned(),
            }],
        };
        let publish = PublishDiagnosticsParams {
            uri: "u".to_owned(),
            version: Some(3),
            diagnostics: vec![diagnostic],
        };
        assert_eq!(
            serde_json::to_value(publish).unwrap(),
            json!({"uri": "u", "version": 3, "diagnostics": [{
                "range": {"start": {"line": 0, "character": 9},
                          "end": {"line": 0, "character": 10}},
                "severity": 1, "code": "unclosed", "source": "katex", "message": "m",
                "relatedInformation": [{
                    "location": {"uri": "u", "range": {
                        "start": {"line": 0, "character": 11},
                        "end": {"line": 0, "character": 11}}},
                    "message": "the formula ends here"
                }]
            }]})
        );

        let message = MessageParams {
            kind: 2,
            message: "m".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(message).unwrap(),
            json!({"type": 2, "message": "m"})
        );
    }
}
