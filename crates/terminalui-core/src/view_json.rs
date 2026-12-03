//! Object-safe JSON bridge and the global view-kind registry.
//!
//! [`View`](crate::View) cannot require `serde::Serialize`: that trait's
//! generic `serialize` method makes it unusable behind a trait object. This
//! module provides the object-safe substitute ([`ViewJson`]) plus the
//! registry that maps a serialized `kind` back to a concrete type.
//!
//! Every view kind registers itself with [`view_kind!`], which also
//! implements [`ViewJson`]. Registration is link-time via `inventory`, so a
//! crate that depends on a component crate sees its kinds without any
//! central list.

use std::any::Any;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

/// Object-safe half of a view: its stable kind tag and its JSON form.
///
/// Implement this through [`view_kind!`] rather than by hand so the type is
/// also registered for decoding.
pub trait ViewJson: Any {
    /// Stable tag used by the outline, [`Node`](crate::Node) JSON and the
    /// decoder registry.
    fn kind(&self) -> &'static str;

    /// The view's full state as JSON. Never fails for the library's own
    /// views; the error case exists for hand-written implementations.
    fn to_json_value(&self) -> serde_json::Result<Value>;
}

/// One registered view kind: its tag and its JSON constructor.
pub struct ViewRegistration {
    /// The tag written to JSON and matched on decode.
    pub kind: &'static str,
    /// Builds a boxed view from a JSON payload.
    pub decode: fn(Value) -> Result<Box<dyn crate::View>, String>,
}

inventory::collect!(ViewRegistration);

fn table() -> &'static HashMap<&'static str, &'static ViewRegistration> {
    static TABLE: OnceLock<HashMap<&'static str, &'static ViewRegistration>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = HashMap::new();
        for registration in inventory::iter::<ViewRegistration> {
            table.insert(registration.kind, registration);
        }
        table
    })
}

/// Every view kind linked into this binary, sorted.
///
/// Useful to document what [`Tree::from_json`](crate::Tree::from_json) can
/// restore, and in tests to assert that every registered kind round-trips.
#[must_use]
pub fn registered_kinds() -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = table().keys().copied().collect();
    kinds.sort_unstable();
    kinds
}

/// Decodes a view payload for `kind`.
///
/// # Errors
///
/// Returns a message when no view with that tag is linked into the binary,
/// or when the payload does not match the component's schema.
pub fn decode_view(kind: &str, value: Value) -> Result<Box<dyn crate::View>, String> {
    let registration = table()
        .get(kind)
        .ok_or_else(|| format!("unknown view kind `{kind}`"))?;
    (registration.decode)(value)
}

/// Literal `kind` tag registered for a concrete view type.
///
/// # Panics
///
/// Panics at compile time if `$ty` does not register a kind.
#[macro_export]
macro_rules! kind_of {
    ($ty:ty) => {{
        const KIND: &str = <$ty as $crate::ViewJson>::KIND;
        KIND
    }};
}

/// Implements [`ViewJson`] for a view and registers it for JSON decoding.
///
/// This is the single place a view declares its serialized tag, so the tag
/// cannot drift from the decoder or from the outline.
///
/// The view must implement `serde::Serialize` and `serde::Deserialize`;
/// derive both to keep encode and decode symmetric.
///
/// ```ignore
/// terminalui_core::view_kind!(Button => "button");
/// ```
#[macro_export]
macro_rules! view_kind {
    ($ty:ty => $kind:literal) => {
        impl $crate::ViewJson for $ty {
            fn kind(&self) -> &'static str {
                $kind
            }

            fn to_json_value(&self) -> $crate::serde_json::Result<$crate::serde_json::Value> {
                $crate::serde_json::to_value(self)
            }
        }

        $crate::inventory::submit! {
            $crate::ViewRegistration {
                kind: $kind,
                decode: |value| {
                    let view: $ty = $crate::serde_json::from_value(value)
                        .map_err(|error| error.to_string())?;
                    Ok(Box::new(view) as Box<dyn $crate::View>)
                },
            }
        }
    };
}
