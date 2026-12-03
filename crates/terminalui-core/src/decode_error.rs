//! Failure while restoring a serialized tree.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Failure while restoring a complete serialized tree.
///
/// Decoding is a single `serde` pass over the document, so a malformed view
/// payload, an unregistered kind and a syntax error all surface as the
/// underlying [`serde_json::Error`], which names the offending field and its
/// line and column.
#[derive(Debug)]
pub enum TreeDecodeError {
    /// The document did not match the serialized tree schema, or a view
    /// payload did not match its component schema. Unregistered kinds also
    /// arrive here, carrying `unknown view kind \`…\`` in the message.
    Json(serde_json::Error),
    /// The serialized focus id does not identify a focusable node.
    InvalidFocus(String),
}

impl Display for TreeDecodeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid tree JSON: {error}"),
            Self::InvalidFocus(id) => {
                write!(formatter, "serialized focus id `{id}` is not focusable")
            }
        }
    }
}

impl Error for TreeDecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidFocus(_) => None,
        }
    }
}
