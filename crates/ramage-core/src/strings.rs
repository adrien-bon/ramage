//! Simple string tables, for applications that do not use Fluent: one RON file per language,
//! key → string with markup, and `{name}` placeholders for arguments.
//!
//! ```ron
//! // locales/en/strings.ron
//! {
//!   "iron-price": "The [term=iron_price]iron[/term] price rises by [b]+{pct}%[/b].",
//! }
//! ```
//!
//! No plural rules or selectors: use Fluent for those.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Args, TextResolver};

/// A string table: key → string with markup and `{name}` placeholders.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StringTable(pub BTreeMap<String, String>);

impl StringTable {
    /// The string for `key`, placeholders replaced by `args`.
    pub fn format(&self, key: &str, args: &Args) -> Option<String> {
        self.0.get(key).map(|template| interpolate(template, args))
    }
}

/// Replaces every `{name}` placeholder of `template` by the argument `name`. Placeholders
/// without an argument, and braces that do not form a placeholder, are left as is.
pub fn interpolate(template: &str, args: &Args) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match placeholder(after) {
            Some(name) => {
                match args.get(name) {
                    Some(value) => out.push_str(&value.to_string()),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[name.len() + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The placeholders of a template: `pct` for `+{pct}%`.
pub fn placeholders(template: &str) -> BTreeSet<String> {
    template
        .match_indices('{')
        .filter_map(|(i, _)| placeholder(&template[i + 1..]))
        .map(str::to_owned)
        .collect()
}

/// The identifier of a placeholder, `rest` starting just after its `{`.
fn placeholder(rest: &str) -> Option<&str> {
    let end = rest.find('}')?;
    let name = &rest[..end];
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
    valid.then_some(name)
}

/// A [`TextResolver`] over string tables: the active language first, then its fallbacks.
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
}

impl TextResolver for TableResolver {
    fn resolve(&self, key: &str, args: &Args) -> Option<String> {
        self.tables.iter().find_map(|table| table.format(key, args))
    }

    fn revision(&self) -> u64 {
        0
    }

    fn language(&self) -> Option<&str> {
        Some(&self.language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolates_placeholders() {
        let args = Args::new()
            .with("pct", 18)
            .with("name", "Ada")
            .with("ratio", 2.5);
        assert_eq!(
            interpolate(
                "{name}: +{pct}% ({ratio}) {missing} {not a placeholder} {",
                &args
            ),
            "Ada: +18% (2.5) {missing} {not a placeholder} {"
        );
        assert_eq!(interpolate("{}{{pct}}", &args), "{}{18}");
    }

    #[test]
    fn lists_placeholders() {
        let found: Vec<String> = placeholders("{a} and {b-c} but not { x }")
            .into_iter()
            .collect();
        assert_eq!(found, ["a", "b-c"]);
    }

    #[test]
    fn resolves_with_fallbacks() {
        let fr: StringTable = crate::assets::from_ron(r#"{ "hello": "Bonjour {name}" }"#).unwrap();
        let en: StringTable =
            crate::assets::from_ron(r#"{ "hello": "Hello {name}", "bye": "Bye" }"#).unwrap();
        let resolver = TableResolver::new("fr", vec![fr, en]);
        let args = Args::new().with("name", "Ada");
        assert_eq!(
            resolver.resolve("hello", &args).as_deref(),
            Some("Bonjour Ada")
        );
        assert_eq!(resolver.resolve("bye", &args).as_deref(), Some("Bye"));
        assert_eq!(resolver.resolve("nope", &args), None);
        assert_eq!(resolver.language(), Some("fr"));
    }
}
