//! The error of the commands.

use std::fmt;

use katex_complete::MacroError;
use serde::Serialize;
use serde::ser::{SerializeStruct as _, Serializer};

/// Why a command failed. It reaches the frontend as `{ code, message }`.
///
/// Arguments that Tauri cannot read are refused by Tauri itself, with a plain
/// string.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A macro of the request cannot be compiled.
    Macro(MacroError),
}

impl Error {
    /// The stable name of the variant.
    fn code(&self) -> &'static str {
        match self {
            Self::Macro(_) => "invalidMacro",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Macro(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<MacroError> for Error {
    fn from(error: MacroError) -> Self {
        Self::Macro(error)
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("Error", 2)?;
        error.serialize_field("code", self.code())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}
