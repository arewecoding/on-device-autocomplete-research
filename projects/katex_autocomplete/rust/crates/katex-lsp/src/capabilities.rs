//! Reads the client's capabilities, negotiates the position encoding and
//! builds the `initialize` result (design 5.2 and 5.3).

use serde_json::{Value, json};

use crate::position::Encoding;

/// What the server reads from `InitializeParams`. The default is a client
/// that offers nothing.
#[derive(Clone, Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // One for each capability.
pub(crate) struct ClientCapabilities {
    /// The negotiated position encoding.
    pub encoding: Encoding,
    pub snippet_support: bool,
    pub preselect_support: bool,
    /// `insertTextModeSupport.valueSet` holds 1 (`asIs`).
    pub insert_text_mode_as_is: bool,
    /// `completionItemKind.valueSet`, if the client sent one.
    pub completion_item_kinds: Option<Vec<u8>>,
    pub related_information: bool,
    pub initialization_options: Option<Value>,
    pub client_name: Option<String>,
}

/// Reads `params` of `initialize`. A missing value or a wrong type counts as
/// absent; this never fails.
pub(crate) fn read(params: &Value) -> ClientCapabilities {
    let flag = |pointer| {
        params
            .pointer(pointer)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    let list = |pointer| params.pointer(pointer).and_then(Value::as_array);

    ClientCapabilities {
        encoding: negotiate(list("/capabilities/general/positionEncodings")),
        snippet_support: flag(
            "/capabilities/textDocument/completion/completionItem/snippetSupport",
        ),
        preselect_support: flag(
            "/capabilities/textDocument/completion/completionItem/preselectSupport",
        ),
        insert_text_mode_as_is: list(
            "/capabilities/textDocument/completion/completionItem/insertTextModeSupport/valueSet",
        )
        .is_some_and(|modes| modes.iter().any(|mode| mode.as_u64() == Some(1))),
        completion_item_kinds: list(
            "/capabilities/textDocument/completion/completionItemKind/valueSet",
        )
        .map(|kinds| {
            kinds
                .iter()
                .filter_map(|kind| kind.as_u64().and_then(|kind| u8::try_from(kind).ok()))
                .collect()
        }),
        related_information: flag(
            "/capabilities/textDocument/publishDiagnostics/relatedInformation",
        ),
        initialization_options: params
            .pointer("/initializationOptions")
            .filter(|options| !options.is_null())
            .cloned(),
        client_name: params
            .pointer("/clientInfo/name")
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

/// The first of the client's encodings that the server knows, else utf-16
/// (design L4).
fn negotiate(offered: Option<&Vec<Value>>) -> Encoding {
    offered
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find_map(|name| {
            [Encoding::Utf8, Encoding::Utf16, Encoding::Utf32]
                .into_iter()
                .find(|encoding| encoding.name() == name)
        })
        .unwrap_or_default()
}

/// The result of `initialize` (design 5.2).
pub(crate) fn initialize_result(encoding: Encoding) -> Value {
    json!({
        "capabilities": {
            "positionEncoding": encoding.name(),
            // 2 is incremental sync (L6); a whole text is taken too.
            "textDocumentSync": { "openClose": true, "change": 2 },
            "completionProvider": {
                "triggerCharacters": ["\\", "{", "^", "_"],
                "resolveProvider": false
            }
        },
        "serverInfo": { "name": "katex-lsp", "version": env!("CARGO_PKG_VERSION") }
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::{initialize_result, read};
    use crate::position::Encoding;

    #[test]
    fn negotiation_table() {
        use Encoding::{Utf8, Utf16, Utf32};
        let cases = [
            (json!([]), Utf16),
            (json!(["utf-16"]), Utf16),
            (json!(["utf-8", "utf-16", "utf-32"]), Utf8),
            (json!(["utf-8", "utf-32", "utf-16"]), Utf8),
            (json!(["utf-32"]), Utf32),
            (json!(["utf-16", "utf-8"]), Utf16),
            (json!(["bogus", "utf-32"]), Utf32),
            (json!(["bogus"]), Utf16),
            (json!("utf-8"), Utf16),
            (json!([8, null, "utf-8"]), Utf8),
        ];
        for (offered, expected) in cases {
            let params = json!({"capabilities": {"general": {"positionEncodings": offered}}});
            assert_eq!(read(&params).encoding, expected, "{params}");
        }
        // The field is missing.
        assert_eq!(read(&json!({"capabilities": {}})).encoding, Utf16);
    }

    #[test]
    fn reads_every_capability() {
        let client = read(&json!({
            "capabilities": {
                "textDocument": {
                    "completion": {
                        "completionItem": {
                            "snippetSupport": true,
                            "preselectSupport": true,
                            "insertTextModeSupport": {"valueSet": [2, 1]}
                        },
                        "completionItemKind": {"valueSet": [1, 14, 24, 300, "x"]}
                    },
                    "publishDiagnostics": {"relatedInformation": true}
                }
            },
            "initializationOptions": {"maxCandidates": 3},
            "clientInfo": {"name": "Neovim", "version": "0.13"}
        }));
        assert!(client.snippet_support);
        assert!(client.preselect_support);
        assert!(client.insert_text_mode_as_is);
        assert_eq!(client.completion_item_kinds, Some(vec![1, 14, 24]));
        assert!(client.related_information);
        assert_eq!(
            client.initialization_options,
            Some(json!({"maxCandidates": 3}))
        );
        assert_eq!(client.client_name.as_deref(), Some("Neovim"));
    }

    #[test]
    fn wrong_types_and_missing_values_are_absent() {
        let wrong = json!({
            "capabilities": {
                "general": 1,
                "textDocument": {
                    "completion": {
                        "completionItem": {
                            "snippetSupport": "true",
                            "preselectSupport": 1,
                            "insertTextModeSupport": {"valueSet": 1}
                        },
                        "completionItemKind": {"valueSet": "all"}
                    },
                    "publishDiagnostics": {"relatedInformation": null}
                }
            },
            "initializationOptions": null,
            "clientInfo": {"name": 7}
        });
        for params in [wrong, json!({}), Value::Null, json!([1])] {
            let client = read(&params);
            assert_eq!(client.encoding, Encoding::Utf16);
            assert!(!client.snippet_support);
            assert!(!client.preselect_support);
            assert!(!client.insert_text_mode_as_is);
            assert_eq!(client.completion_item_kinds, None);
            assert!(!client.related_information);
            assert_eq!(client.initialization_options, None);
            assert_eq!(client.client_name, None);
        }
        let only_as_adjust = json!({"capabilities": {"textDocument": {"completion": {
            "completionItem": {"insertTextModeSupport": {"valueSet": [2]}}}}}});
        assert!(!read(&only_as_adjust).insert_text_mode_as_is);
    }

    /// `UPDATE_GOLDEN=1` rewrites the files; read the diff.
    #[test]
    fn initialize_results_match_the_golden_files() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
        let update = std::env::var_os("UPDATE_GOLDEN").is_some();
        if update {
            fs::create_dir_all(&dir).unwrap();
        }
        for (encoding, file) in [
            (Encoding::Utf8, "initialize-utf8.json"),
            (Encoding::Utf16, "initialize-utf16.json"),
            (Encoding::Utf32, "initialize-utf32.json"),
        ] {
            let result = initialize_result(encoding);
            let path = dir.join(file);
            if update {
                let text = serde_json::to_string_pretty(&result).unwrap();
                fs::write(&path, text + "\n").unwrap();
            }
            let golden: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(result, golden, "{file}");
        }
    }
}
