//! `{name}` placeholders, shared by string tables and literal texts with arguments.

use std::collections::BTreeSet;

use crate::Args;

/// Replaces every `{name}` placeholder of `template` by the argument `name`. Placeholders
/// without an argument, and braces that do not form a placeholder, are left as is.
#[must_use]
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
}
