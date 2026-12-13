//! Extraction of the strings to check: Fluent files, JSONC string tables and Yarn Spinner
//! string tables.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use fluent_syntax::ast::{
    Expression, InlineExpression, Pattern, PatternElement, Variant, VariantKey,
};
use ramage_core::validate::IssueKind;
use ramage_core::{
    Args,
    assets::from_jsonc,
    strings::{StringTable, interpolate, placeholders},
};

use crate::{assets::display, report::Report};

/// Text inserted in place of runtime values (Fluent placeables, Yarn `{0}` substitutions).
const PLACEHOLDER: &str = "0";

/// One localized string to check.
#[derive(Debug, Clone)]
pub(crate) struct Text {
    /// Language code.
    pub language: String,
    /// Message id (`iron-price`, `iron-price.tooltip`) or Yarn line id.
    pub key: String,
    /// `fr/ui.ftl:12`.
    pub location: String,
    /// The string, runtime values replaced by a placeholder; select expressions use their
    /// default variant.
    pub text: String,
    /// Other renderings of the same string: one per non-default select variant.
    pub variants: Vec<(String, String)>,
    /// Fluent variables used (`pct` for `{ $pct }`).
    pub variables: BTreeSet<String>,
}

/// Every file with one of the extensions under `dir`, sorted.
///
/// Symbolic links are not followed and unreadable entries are skipped.
fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(dir, extension, &mut files);
    files.sort();
    files
}

fn collect_files(dir: &Path, extension: &str, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            collect_files(&path, extension, files);
        } else if file_type.is_file() && path.extension().is_some_and(|e| e == extension) {
            files.push(path);
        }
    }
}

/// The language of a file under `<locales>/<language>/`.
fn language_of<'a>(locales: &Path, path: &'a Path) -> Option<&'a str> {
    path.strip_prefix(locales)
        .ok()
        .and_then(|p| p.components().next())
        .and_then(|c| c.as_os_str().to_str())
        .filter(|_| path.parent() != Some(locales))
}

/// Fluent files: `<locales>/<language>/**/*.ftl`.
pub(crate) fn fluent(root: &Path, locales: &Path, report: &mut Report) -> Vec<Text> {
    let mut texts = Vec::new();
    for path in files(locales, "ftl") {
        let Some(language) = language_of(locales, &path) else {
            report.error(
                IssueKind::InvalidFile,
                display(root, &path),
                "",
                "Fluent files go in a folder per language",
            );
            continue;
        };
        let location = display(root, &path);
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                report.error(
                    IssueKind::MissingFile,
                    location,
                    "",
                    format!("cannot read: {error}"),
                );
                continue;
            }
        };
        let resource = match fluent_syntax::parser::parse(source.as_str()) {
            Ok(resource) => resource,
            Err((resource, errors)) => {
                for error in errors {
                    let line = source[..error.pos.start.min(source.len())]
                        .lines()
                        .count()
                        .max(1);
                    report.error(
                        IssueKind::InvalidFile,
                        format!("{location}:{line}"),
                        "",
                        format!("invalid Fluent: {}", error.kind),
                    );
                }
                resource
            }
        };
        for entry in resource.body {
            let (id, value, attributes) = match entry {
                fluent_syntax::ast::Entry::Message(m) => {
                    (m.id.name.to_owned(), m.value, m.attributes)
                }
                fluent_syntax::ast::Entry::Term(t) => {
                    (format!("-{}", t.id.name), Some(t.value), t.attributes)
                }
                _ => continue,
            };
            let line = line_of(&source, &id);
            let patterns = value.map(|v| (id.clone(), v)).into_iter().chain(
                attributes
                    .into_iter()
                    .map(|a| (format!("{id}.{}", a.id.name), a.value)),
            );
            for (key, pattern) in patterns {
                let mut variables = BTreeSet::new();
                collect_variables(&pattern, &mut variables);
                let (text, variants) = renderings(&pattern);
                texts.push(Text {
                    language: language.to_owned(),
                    key,
                    location: format!("{location}:{line}"),
                    text,
                    variants,
                    variables,
                });
            }
        }
    }
    texts
}

/// String tables of the built-in resolver: `<locales>/<language>/**/*.jsonc`.
pub(crate) fn strings(root: &Path, locales: &Path, report: &mut Report) -> Vec<Text> {
    let mut texts = Vec::new();
    for path in files(locales, "jsonc") {
        let location = display(root, &path);
        let Some(language) = language_of(locales, &path) else {
            report.error(
                IssueKind::InvalidFile,
                location,
                "",
                "string tables go in a folder per language",
            );
            continue;
        };
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                report.error(
                    IssueKind::MissingFile,
                    location,
                    "",
                    format!("cannot read: {error}"),
                );
                continue;
            }
        };
        let table: StringTable = match from_jsonc(&source) {
            Ok(table) => table,
            Err(error) => {
                report.error(
                    IssueKind::InvalidFile,
                    format!("{location}:{}", error.line),
                    "",
                    format!("invalid string table: {}", error.message),
                );
                continue;
            }
        };
        for (key, template) in table.0 {
            let quoted = format!("\"{key}\"");
            let line = source
                .lines()
                .position(|line| line.trim_start().starts_with(&quoted))
                .map_or(1, |i| i + 1);
            let variables = placeholders(&template);
            let args = variables.iter().fold(Args::new(), |args, name| {
                args.with(name.as_str(), PLACEHOLDER)
            });
            texts.push(Text {
                language: language.to_owned(),
                key,
                location: format!("{location}:{line}"),
                text: interpolate(&template, &args),
                variants: Vec::new(),
                variables,
            });
        }
    }
    texts
}

/// Line of the definition of a message or term.
fn line_of(source: &str, id: &str) -> usize {
    source
        .lines()
        .position(|line| {
            line.strip_prefix(id)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
        .map_or(1, |i| i + 1)
}

/// The pattern with default variants, and one rendering per non-default select variant.
fn renderings(pattern: &Pattern<&str>) -> (String, Vec<(String, String)>) {
    let main = render(pattern, &mut 0, None);
    let mut selects = Vec::new();
    list_selects(pattern, &mut selects);
    let mut variants = Vec::new();
    for (select, keys) in selects.iter().enumerate() {
        for (index, (key, default)) in keys.iter().enumerate() {
            if !default {
                variants.push((key.clone(), render(pattern, &mut 0, Some((select, index)))));
            }
        }
    }
    (main, variants)
}

fn variant_key(variant: &Variant<&str>) -> String {
    match variant.key {
        VariantKey::Identifier { name } => name.to_owned(),
        VariantKey::NumberLiteral { value } => value.to_owned(),
    }
}

/// Variant keys of every select expression, numbered in pre-order.
fn list_selects(pattern: &Pattern<&str>, out: &mut Vec<Vec<(String, bool)>>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            list_selects_expression(expression, out);
        }
    }
}

fn list_selects_expression(expression: &Expression<&str>, out: &mut Vec<Vec<(String, bool)>>) {
    match expression {
        Expression::Select { variants, .. } => {
            out.push(
                variants
                    .iter()
                    .map(|v| (variant_key(v), v.default))
                    .collect(),
            );
            for variant in variants {
                list_selects(&variant.value, out);
            }
        }
        Expression::Inline(InlineExpression::Placeable { expression }) => {
            list_selects_expression(expression, out)
        }
        Expression::Inline(_) => {}
    }
}

fn count_selects(pattern: &Pattern<&str>) -> usize {
    let mut selects = Vec::new();
    list_selects(pattern, &mut selects);
    selects.len()
}

/// Flattens a pattern: select expression number `choice.0` (pre-order, counted by `select`)
/// uses its variant `choice.1`, all others their default variant; runtime values become a
/// placeholder.
fn render(pattern: &Pattern<&str>, select: &mut usize, choice: Option<(usize, usize)>) -> String {
    let mut text = String::new();
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => text.push_str(value),
            PatternElement::Placeable { expression } => {
                text.push_str(&render_expression(expression, select, choice))
            }
        }
    }
    text
}

fn render_expression(
    expression: &Expression<&str>,
    select: &mut usize,
    choice: Option<(usize, usize)>,
) -> String {
    match expression {
        Expression::Select { variants, .. } => {
            let current = *select;
            *select += 1;
            let chosen = match choice {
                Some((target, index)) if target == current => index,
                _ => variants.iter().position(|v| v.default).unwrap_or(0),
            };
            let mut text = String::new();
            for (i, variant) in variants.iter().enumerate() {
                if i == chosen {
                    text = render(&variant.value, select, choice);
                } else {
                    *select += count_selects(&variant.value);
                }
            }
            text
        }
        Expression::Inline(InlineExpression::StringLiteral { value }) => (*value).to_owned(),
        Expression::Inline(InlineExpression::Placeable { expression }) => {
            render_expression(expression, select, choice)
        }
        Expression::Inline(_) => PLACEHOLDER.to_owned(),
    }
}

fn collect_variables(pattern: &Pattern<&str>, out: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            collect_expression_variables(expression, out);
        }
    }
}

fn collect_expression_variables(expression: &Expression<&str>, out: &mut BTreeSet<String>) {
    match expression {
        Expression::Select { selector, variants } => {
            collect_inline_variables(selector, out);
            for variant in variants {
                collect_variables(&variant.value, out);
            }
        }
        Expression::Inline(inline) => collect_inline_variables(inline, out),
    }
}

fn collect_inline_variables(inline: &InlineExpression<&str>, out: &mut BTreeSet<String>) {
    match inline {
        InlineExpression::VariableReference { id } => {
            out.insert(id.name.to_owned());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            for argument in &arguments.positional {
                collect_inline_variables(argument, out);
            }
            for argument in &arguments.named {
                collect_inline_variables(&argument.value, out);
            }
        }
        InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => {
            for argument in &arguments.named {
                collect_inline_variables(&argument.value, out);
            }
        }
        InlineExpression::Placeable { expression } => collect_expression_variables(expression, out),
        _ => {}
    }
}

/// Yarn Spinner string tables: `**/*.csv` with `language`, `id` and `text` columns.
pub(crate) fn yarn(root: &Path, dialogue: &Path, report: &mut Report) -> Vec<Text> {
    let mut texts = Vec::new();
    for path in files(dialogue, "csv") {
        let location = display(root, &path);
        let mut reader = match csv::Reader::from_path(&path) {
            Ok(reader) => reader,
            Err(error) => {
                report.error(
                    IssueKind::MissingFile,
                    location,
                    "",
                    format!("cannot read: {error}"),
                );
                continue;
            }
        };
        let headers = match reader.headers() {
            Ok(headers) => headers.clone(),
            Err(error) => {
                report.error(
                    IssueKind::InvalidFile,
                    location,
                    "",
                    format!("invalid CSV: {error}"),
                );
                continue;
            }
        };
        let column = |name: &str| headers.iter().position(|h| h == name);
        let (Some(language), Some(id), Some(text)) =
            (column("language"), column("id"), column("text"))
        else {
            report.error(
                IssueKind::InvalidFile,
                location,
                "",
                "a Yarn string table needs `language`, `id` and `text` columns",
            );
            continue;
        };
        for record in reader.records() {
            let record = match record {
                Ok(record) => record,
                Err(error) => {
                    report.error(
                        IssueKind::InvalidFile,
                        &location,
                        "",
                        format!("invalid CSV: {error}"),
                    );
                    continue;
                }
            };
            let line = record.position().map_or(0, |p| p.line());
            texts.push(Text {
                language: record.get(language).unwrap_or_default().to_owned(),
                key: record.get(id).unwrap_or_default().to_owned(),
                location: format!("{location}:{line}"),
                text: replace_substitutions(record.get(text).unwrap_or_default()),
                variants: Vec::new(),
                variables: BTreeSet::new(),
            });
        }
    }
    texts
}

/// Replaces Yarn's `{0}`, `{1}`... substitution markers by a placeholder.
fn replace_substitutions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if end > 0 && after[..end].bytes().all(|b| b.is_ascii_digit()) => {
                out.push_str(PLACEHOLDER);
                rest = &after[end + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Message id, default rendering, other variants, variables.
    type Rendered = (String, String, Vec<(String, String)>, Vec<String>);

    fn pattern_texts(source: &str) -> Vec<Rendered> {
        let resource = fluent_syntax::parser::parse(source).unwrap();
        resource
            .body
            .into_iter()
            .filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some((m.id.name.to_owned(), m.value?)),
                _ => None,
            })
            .map(|(id, pattern)| {
                let mut variables = BTreeSet::new();
                collect_variables(&pattern, &mut variables);
                let (text, variants) = renderings(&pattern);
                (id, text, variants, variables.into_iter().collect())
            })
            .collect()
    }

    #[test]
    fn fluent_patterns_are_flattened() {
        let texts = pattern_texts(
            "price = The [b]iron[/b] rises by { $pct }%.\n\
             items = { $n ->\n    [one] [b]one[/b] item\n   *[other] [b]{ $n }[/b] items\n}\n",
        );
        assert_eq!(texts[0].1, "The [b]iron[/b] rises by 0%.");
        assert_eq!(texts[0].3, ["pct"]);
        assert_eq!(texts[1].1, "[b]0[/b] items");
        assert_eq!(
            texts[1].2,
            [("one".to_owned(), "[b]one[/b] item".to_owned())]
        );
        assert_eq!(texts[1].3, ["n"]);
    }

    #[test]
    fn yarn_substitutions() {
        assert_eq!(
            replace_substitutions("You have {0} gold and {12} [b]x[/b]"),
            "You have 0 gold and 0 [b]x[/b]"
        );
        assert_eq!(replace_substitutions("{a} {} {"), "{a} {} {");
    }

    #[test]
    fn definition_lines() {
        assert_eq!(line_of("# c\nfoo = x\nbar=y\n", "bar"), 3);
        assert_eq!(line_of("foobar = x\nfoo = y", "foo"), 2);
    }
}
