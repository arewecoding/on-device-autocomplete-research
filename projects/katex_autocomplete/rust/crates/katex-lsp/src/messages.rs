//! The English message of each `ErrorKind` (design 9.2).

use katex_complete::ErrorKind;

/// A token shows at most this many characters in a message.
const MAX_TOKEN_CHARS: usize = 40;

/// The message for a diagnostic of `kind`; `token` is the region's text at the
/// diagnostic, without trailing whitespace. It is empty only at the end of a
/// formula. `opener`: the token is the engine's opener, so for a missing
/// argument it is what lacks it.
pub(crate) fn message(kind: ErrorKind, token: &str, opener: bool) -> String {
    let t = if token.is_empty() {
        "the end of the formula".to_owned()
    } else {
        format!("`{}`", shown(token))
    };
    match kind {
        ErrorKind::UnknownCommand => format!("Unknown command {t}"),
        ErrorKind::WrongMode => format!("{t} cannot be used in this mode"),
        ErrorKind::DisplayOnly => format!("{t} works only in display math"),
        ErrorKind::BlockedByStrict => format!("{t} is refused by the strictness setting"),
        ErrorKind::NotAllowedAsArgument => format!("{t} is not allowed here"),
        ErrorKind::MissingArgument => missing_argument(token, opener),
        ErrorKind::UnmatchedCloser => format!("{t} does not match anything that is open here"),
        ErrorKind::DoubleSuperscript => "Double superscript".to_owned(),
        ErrorKind::DoubleSubscript => "Double subscript".to_owned(),
        ErrorKind::LimitsWithoutOperator => format!("{t} must follow an operator"),
        ErrorKind::DoubleInfix => format!("{t} is a second infix operator in one group"),
        ErrorKind::InvalidDelimiter => format!("{t} is not a delimiter"),
        ErrorKind::MiddleWithoutLeft => {
            format!("{t} is allowed only between `\\left` and `\\right`")
        }
        // The token is the braced name.
        ErrorKind::UnknownEnvironment => format!(
            "Unknown environment `{}`",
            shown(token.trim_start_matches('{').trim_end_matches('}'))
        ),
        ErrorKind::EnvironmentMismatch => format!("{t} does not match the open environment"),
        ErrorKind::AmpersandOutsideAlignment => {
            format!("{t} is allowed only inside an alignment")
        }
        ErrorKind::TooManyColumns => "Too many columns for this environment".to_owned(),
        ErrorKind::MisplacedHline => format!("{t} is allowed only at the start of a row"),
        ErrorKind::MultipleTag => "A formula can have only one `\\tag`".to_owned(),
        ErrorKind::InvalidSize => format!("{t} is not a valid size"),
        ErrorKind::InvalidColor => format!("{t} is not a valid color"),
        ErrorKind::InvalidNumber => format!("{t} is not a valid number"),
        ErrorKind::InvalidCharacter => format!("Invalid character {t}"),
        // Its token is the rest of the formula.
        ErrorKind::UnterminatedVerb => "`\\verb` is not closed on its line".to_owned(),
        ErrorKind::UnterminatedComment => "A `%` comment hides the end of the formula".to_owned(),
        ErrorKind::ExpansionLimit => format!("{t} exceeds the macro expansion limit"),
        ErrorKind::AlreadyDefined => format!("{t} is already defined"),
        ErrorKind::NotDefined => format!("{t} is not defined, so it cannot be redefined"),
        ErrorKind::UnreachableClose => {
            format!("The formula cannot be completed after {t}")
        }
        ErrorKind::TooDeep => "The formula is nested too deeply".to_owned(),
        ErrorKind::Unclosed => format!("{t} is not closed before the formula ends"),
        ErrorKind::DefinitionRefused => {
            format!("{t} is refused: definitions are turned off")
        }
        // A kind the engine gains later.
        _ => fallback(),
    }
}

fn fallback() -> String {
    "KaTeX cannot render this".to_owned()
}

/// The first line of `token`, cut to [`MAX_TOKEN_CHARS`], without control
/// characters. An ellipsis stands for what is left out.
fn shown(token: &str) -> String {
    let line = token.split(['\n', '\r']).next().unwrap_or_default();
    let mut shown: String = line
        .chars()
        .take(MAX_TOKEN_CHARS)
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    if line.len() < token.len() || line.chars().nth(MAX_TOKEN_CHARS).is_some() {
        shown.push('\u{2026}');
    }
    shown
}

/// The token is what lacks the argument, or, unless it is the `opener`, what
/// stands where the argument belongs.
fn missing_argument(token: &str, opener: bool) -> String {
    let in_the_way = ["}", "&", "\\\\", "\\end", "\\right"];
    if token.is_empty() {
        "An argument is missing".to_owned()
    } else if !opener && in_the_way.contains(&token) {
        format!("An argument is missing before `{token}`")
    } else {
        format!("`{}` is missing an argument", shown(token))
    }
}

#[cfg(test)]
mod tests {
    use katex_complete::ErrorKind;
    use serde_json::json;

    use super::{fallback, message};

    /// Every variant of `pub enum ErrorKind`, from the source of the engine.
    fn variants() -> Vec<ErrorKind> {
        let source = include_str!("../../katex-complete/src/grammar/types.rs");
        let (_, body) = source.split_once("pub enum ErrorKind {").unwrap();
        // The brace of the enum is the first at the start of a line.
        let (body, _) = body.split_once("\n}").unwrap();
        body.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//") && !line.starts_with('#'))
            .map(|line| {
                let name = line.trim_end_matches(',');
                let (first, rest) = name.split_at(1);
                let name = format!("{}{rest}", first.to_lowercase());
                serde_json::from_value(json!(name)).unwrap()
            })
            .collect()
    }

    #[test]
    fn every_error_kind_has_its_own_message() {
        let kinds = variants();
        assert_eq!(kinds.len(), 32);
        for kind in kinds {
            for token in ["\\x", ""] {
                let message = message(kind, token, false);
                assert_ne!(message, fallback(), "{kind:?}");
                assert!(!message.is_empty(), "{kind:?}");
            }
        }
    }

    #[test]
    fn tokens_in_messages() {
        let cases = [
            (ErrorKind::UnknownCommand, "\\fr", "Unknown command `\\fr`"),
            (
                ErrorKind::Unclosed,
                "{",
                "`{` is not closed before the formula ends",
            ),
            (
                ErrorKind::UnknownEnvironment,
                "{foo}",
                "Unknown environment `foo`",
            ),
            (
                ErrorKind::MissingArgument,
                "\\frac",
                "`\\frac` is missing an argument",
            ),
            (
                ErrorKind::MissingArgument,
                "}",
                "An argument is missing before `}`",
            ),
            (ErrorKind::MissingArgument, "", "An argument is missing"),
        ];
        for (kind, token, expected) in cases {
            assert_eq!(message(kind, token, false), expected);
        }
    }

    #[test]
    fn an_opener_lacks_its_own_argument() {
        for token in ["\\right", "\\end"] {
            assert_eq!(
                message(ErrorKind::MissingArgument, token, true),
                format!("`{token}` is missing an argument")
            );
        }
    }

    #[test]
    fn a_token_is_shown_on_one_short_line() {
        let long = "a".repeat(41);
        let cases = [
            ("a".repeat(40), "a".repeat(40)),
            (long, format!("{}\u{2026}", "a".repeat(40))),
            ("{re\nd}".to_owned(), "{re\u{2026}".to_owned()),
            ("{re\r\n  d}".to_owned(), "{re\u{2026}".to_owned()),
            ("a\0b".to_owned(), "a\u{fffd}b".to_owned()),
        ];
        for (token, shown) in cases {
            assert_eq!(
                message(ErrorKind::InvalidColor, &token, false),
                format!("`{shown}` is not a valid color")
            );
        }
        let name = format!("{{{}}}", "e".repeat(99));
        assert_eq!(
            message(ErrorKind::UnknownEnvironment, &name, false),
            format!("Unknown environment `{}\u{2026}`", "e".repeat(40))
        );
    }
}
