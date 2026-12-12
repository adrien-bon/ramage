//! Simple string tables, for applications that do not use Fluent: one JSONC file per language,
//! key → string with markup, and `{name}` placeholders for arguments.
//!
//! ```jsonc
//! // locales/en/strings.jsonc
//! {
//!   "iron-price": "The [term=iron_price]iron[/term] price rises by [b]+{pct}%[/b]."
//! }
//! ```
//!
//! No plural rules or selectors: use Fluent for those.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use crate::interpolate::{interpolate, placeholders};
use crate::{Args, TextResolver};

/// A string table: key → string with markup and `{name}` placeholders.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct StringTable(pub BTreeMap<String, String>);

impl StringTable {
    /// The string for `key`, placeholders replaced by `args`.
    #[must_use]
    pub fn format(&self, key: &str, args: &Args) -> Option<String> {
        self.0.get(key).map(|template| interpolate(template, args))
    }
}

/// A [`TextResolver`] over string tables: the active language first, then its fallbacks.
///
/// ```
/// use ramage_core::{Args, TextResolver, assets::from_jsonc, strings::{StringTable, TableResolver}};
///
/// let fr: StringTable = from_jsonc(r#"{ "price": "Le [b]fer[/b] monte de {pct} %" }"#).unwrap();
/// let en: StringTable = from_jsonc(r#"{ "price": "Iron rises", "bye": "Bye" }"#).unwrap();
/// let resolver = TableResolver::new("fr", vec![fr, en]);
/// let args = Args::new().with("pct", 18);
/// assert_eq!(resolver.resolve("price", &args).unwrap(), "Le [b]fer[/b] monte de 18 %");
/// // Missing in French: the fallback answers.
/// assert_eq!(resolver.resolve("bye", &args).unwrap(), "Bye");
/// ```
#[derive(Debug, Clone, Default)]
pub struct TableResolver {
    language: String,
    tables: Vec<StringTable>,
}

impl TableResolver {
    /// A resolver for `language`, looking keys up in `tables` in order (the language's own
    /// table, then its fallbacks).
    pub fn new(language: impl Into<String>, tables: Vec<StringTable>) -> Self {
        Self {
            language: language.into(),
            tables,
        }
    }

    /// The language the resolver was built for.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }
}

impl TextResolver for TableResolver {
    fn resolve(&self, key: &str, args: &Args) -> Option<String> {
        self.tables.iter().find_map(|table| table.format(key, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_with_fallbacks() {
        let fr: StringTable =
            crate::assets::from_jsonc(r#"{ "hello": "Bonjour {name}" }"#).unwrap();
        let en: StringTable =
            crate::assets::from_jsonc(r#"{ "hello": "Hello {name}", "bye": "Bye" }"#).unwrap();
        let resolver = TableResolver::new("fr", vec![fr, en]);
        let args = Args::new().with("name", "Ada");
        assert_eq!(
            resolver.resolve("hello", &args).as_deref(),
            Some("Bonjour Ada")
        );
        assert_eq!(resolver.resolve("bye", &args).as_deref(), Some("Bye"));
        assert_eq!(resolver.resolve("nope", &args), None);
        assert_eq!(resolver.language(), "fr");
    }
}
