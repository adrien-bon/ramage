//! Checks of texts and assets, shared by the validation tool and the Bevy plugin (which logs
//! the problems of the tag sheet and the font set when they load).

use std::fmt;

use crate::{
    MarkedText, Warning,
    assets::{
        Behavior, FONT_VARIANTS, FontRef, FontSet, FontVariant, HexColor, IconSet, InlineSource,
        TagDef, TagSheet, TextStyle,
    },
    parse_with_warnings,
};

/// Tags handled by Yarn Spinner itself, never looked up in the [`TagSheet`].
pub const BUILTIN_TAGS: [&str; 5] = ["nomarkup", "character", "select", "plural", "ordinal"];

/// How serious an [`Issue`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Probably a mistake, but the text still renders as intended.
    Warning,
    /// The text or asset is wrong.
    Error,
}

/// A problem found by a check.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Issue {
    /// How serious it is.
    pub severity: Severity,
    /// What is wrong.
    pub message: String,
}

impl Issue {
    /// An issue of the given severity.
    pub fn new(severity: Severity, message: impl Into<String>) -> Self {
        Self {
            severity,
            message: message.into(),
        }
    }

    /// An error.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
        }
    }

    /// A warning.
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.severity {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        write!(f, "{label}: {}", self.message)
    }
}

/// Result of [`check_text`].
#[derive(Debug, Clone, PartialEq)]
pub struct TextReport {
    /// The parsed text, unless parsing failed.
    pub marked: Option<MarkedText>,
    /// Problems found.
    pub issues: Vec<Issue>,
}

/// Parses a text and checks its tags against the tag sheet and the icons.
///
/// Errors: syntax errors, unclosed tags, unknown tags, inline tags that are not
/// self-closing, unknown icons. Warnings: style or wrapper tags that cover nothing.
pub fn check_text(input: &str, tags: &TagSheet, icons: Option<&IconSet>) -> TextReport {
    let (marked, warnings) = match parse_with_warnings(input) {
        Ok(parsed) => parsed,
        Err(error) => {
            return TextReport {
                marked: None,
                issues: vec![Issue::error(error.to_string())],
            };
        }
    };
    let mut issues: Vec<Issue> = warnings
        .iter()
        .map(|warning| match warning {
            Warning::UnclosedTag { .. } => Issue::error(warning.to_string()),
        })
        .collect();

    for attribute in marked.attributes() {
        let name = attribute.name.as_str();
        if BUILTIN_TAGS.contains(&name) {
            continue;
        }
        let Some(def) = tags.get(name) else {
            issues.push(Issue::error(format!("unknown tag [{name}]")));
            continue;
        };
        match def {
            TagDef::Inline(inline) => {
                if !attribute.is_point() {
                    issues.push(Issue::error(format!(
                        "[{name}] is an inline tag and must be self-closing: [{name}=.../]"
                    )));
                }
                match inline.source {
                    InlineSource::Icon => match attribute.value().and_then(|v| v.as_str()) {
                        None => issues.push(Issue::error(format!(
                            "[{name}] needs an icon name: [{name}=name/]"
                        ))),
                        Some(icon) => {
                            if let Some(icons) = icons
                                && !icons.icons.contains_key(icon)
                            {
                                issues.push(Issue::error(format!("unknown icon [{name}={icon}/]")));
                            }
                        }
                    },
                }
            }
            TagDef::Style(_) | TagDef::Wrapper(_) if attribute.is_point() => {
                issues.push(Issue::warning(format!(
                    "[{name}] is a {} tag but covers no text",
                    def.kind()
                )));
            }
            _ => {}
        }
    }
    TextReport {
        marked: Some(marked),
        issues,
    }
}

/// Checks a tag sheet (already merged with the sheet it extends) against the font set.
/// Each issue comes with the name of the tag concerned.
pub fn check_tag_sheet(tags: &TagSheet, fonts: Option<&FontSet>) -> Vec<(String, Issue)> {
    let mut issues = Vec::new();
    for (name, def) in &tags.tags {
        let mut push = |issue| issues.push((name.clone(), issue));
        if BUILTIN_TAGS.contains(&name.as_str()) {
            push(Issue::warning(format!(
                "[{name}] is handled by Yarn Spinner; this definition is ignored"
            )));
        }
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() {
            push(Issue::error(format!(
                "tag name `{name}` can only contain letters, digits and `_`"
            )));
        }
        if let Some(style) = def.style() {
            for issue in check_style(style, fonts) {
                push(issue);
            }
        }
        for (field, style) in [
            ("hover_style", def.hover_style()),
            ("visited_style", def.visited_style()),
        ] {
            let Some(style) = style else { continue };
            for issue in check_style(style, fonts) {
                push(issue);
            }
            for (property, set) in [
                ("font", style.font.is_some()),
                ("size", style.size.is_some()),
            ] {
                if set {
                    push(Issue::warning(format!(
                        "{field}: `{property}` is ignored (it would change the layout)"
                    )));
                }
            }
        }
        for behavior in [def.on_hover(), def.on_click()].into_iter().flatten() {
            let Behavior::Emit(event) = behavior;
            if event.is_empty() {
                push(Issue::error("Emit needs an event name"));
            }
        }
        if let TagDef::Custom(custom) = def
            && custom.behavior.is_empty()
        {
            push(Issue::error("Custom needs a behavior name"));
        }
    }
    issues
}

fn check_style(style: &TextStyle, fonts: Option<&FontSet>) -> Vec<Issue> {
    let mut issues = Vec::new();
    for (field, color) in [("color", &style.color), ("background", &style.background)] {
        if let Some(HexColor::Invalid(color)) = color {
            issues.push(Issue::error(format!(
                "{field} `{color}` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color"
            )));
        }
    }
    match &style.font {
        Some(FontRef::Variant(FontVariant::Unknown(variant))) => {
            issues.push(Issue::error(format!(
                "unknown font variant `{variant}` (expected one of {})",
                FONT_VARIANTS.join(", ")
            )));
        }
        Some(FontRef::Alias(alias)) => {
            if let Some(fonts) = fonts
                && !fonts.aliases.contains_key(alias)
            {
                issues.push(Issue::error(format!("unknown font alias `{alias}`")));
            }
        }
        _ => {}
    }
    issues
}

/// Checks the internal consistency of a font set (file existence is up to the caller).
pub fn check_font_set(fonts: &FontSet) -> Vec<Issue> {
    let mut issues = Vec::new();
    if !fonts.aliases.contains_key(&fonts.default) {
        issues.push(Issue::error(format!(
            "default font alias `{}` is not defined",
            fonts.default
        )));
    }
    for (language, overrides) in &fonts.overrides {
        for (from, to) in overrides {
            for alias in [from, to] {
                if !fonts.aliases.contains_key(alias) {
                    issues.push(Issue::error(format!(
                        "override for `{language}` uses undefined font alias `{alias}`"
                    )));
                }
            }
        }
    }
    issues
}

/// The tags a text uses, to compare translations of the same string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signature {
    /// Wrapper, inline and custom tags, with their main value (`term=iron_price`), sorted.
    /// Translations must agree on these.
    pub behaviors: Vec<String>,
    /// Style tags (and tags unknown to the sheet), sorted. Translations may legitimately differ.
    pub styles: Vec<String>,
}

/// Computes the [`Signature`] of a parsed text.
pub fn signature(marked: &MarkedText, tags: &TagSheet) -> Signature {
    let mut signature = Signature::default();
    for attribute in marked.attributes() {
        let name = attribute.name.as_str();
        if BUILTIN_TAGS.contains(&name) {
            continue;
        }
        let entry = match attribute.value() {
            Some(value) => format!("{name}={value}"),
            None => name.to_owned(),
        };
        match tags.get(name) {
            Some(TagDef::Wrapper(_) | TagDef::Inline(_) | TagDef::Custom(_)) => {
                signature.behaviors.push(entry)
            }
            _ => signature.styles.push(entry),
        }
    }
    signature.behaviors.sort();
    signature.styles.sort();
    signature
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::from_jsonc;

    fn sheet() -> TagSheet {
        from_jsonc(
            r##"{ "tags": {
                "b": { "Style": { "font": { "Variant": "bold" } } },
                "gold": { "Style": { "color": "#d4a017" } },
                "term": { "Wrapper": { "on_hover": { "Emit": "term_hover" } } },
                "icon": { "Inline": { "source": "Icon" } },
                "pause": { "Custom": { "behavior": "pause" } }
            } }"##,
        )
        .unwrap()
    }

    fn icons() -> IconSet {
        from_jsonc(r#"{ "icons": { "iron": { "Image": "icons/iron.png" } } }"#).unwrap()
    }

    fn messages(input: &str) -> Vec<String> {
        check_text(input, &sheet(), Some(&icons()))
            .issues
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn valid_text() {
        assert!(messages("The [term=iron_price]iron[/term] rises [icon=iron/] by [b][gold]18%[/gold][/b][pause=0.5/].").is_empty());
    }

    #[test]
    fn errors() {
        assert_eq!(
            messages("[danger]x[/danger]"),
            ["error: unknown tag [danger]"]
        );
        assert_eq!(
            messages("[icon=gold/]"),
            ["error: unknown icon [icon=gold/]"]
        );
        assert_eq!(
            messages("[icon/]"),
            ["error: [icon] needs an icon name: [icon=name/]"]
        );
        assert_eq!(
            messages("[icon=iron]x[/icon]"),
            ["error: [icon] is an inline tag and must be self-closing: [icon=.../]"]
        );
        assert_eq!(
            messages("[b]x"),
            ["error: [b] is never closed (tag at character 0)"]
        );
        assert_eq!(messages("x[/b]").len(), 1);
        assert_eq!(
            messages("[b/]"),
            ["warning: [b] is a Style tag but covers no text"]
        );
        assert!(messages("[nomarkup][danger][/nomarkup]").is_empty());
    }

    #[test]
    fn sheet_checks() {
        let fonts: FontSet =
            from_jsonc(r#"{ "aliases": { "body": { "regular": "a.ttf" } }, "default": "title" }"#)
                .unwrap();
        assert_eq!(check_font_set(&fonts).len(), 1);
        let tags: TagSheet = from_jsonc(
            r##"{ "tags": {
                "bad-name": { "Style": { "color": "#fff" } },
                "c": { "Style": { "color": "red", "font": { "Variant": "heavy" } } },
                "d": { "Style": { "font": { "Alias": "title" } } }
            } }"##,
        )
        .unwrap();
        let issues = check_tag_sheet(&tags, Some(&fonts));
        let names: Vec<&str> = issues.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["bad-name", "c", "c", "d"]);
    }

    #[test]
    fn hover_and_visited_style_checks() {
        let tags: TagSheet = from_jsonc(
            r##"{ "tags": {
                "link": { "Wrapper": {
                    "hover_style": { "color": "blue", "size": { "Em": 1.2 } },
                    "visited_style": { "font": { "Variant": "bold" }, "color": "#9b7fd4" }
                } }
            } }"##,
        )
        .unwrap();
        let messages: Vec<String> = check_tag_sheet(&tags, None)
            .iter()
            .map(|(_, issue)| issue.to_string())
            .collect();
        assert_eq!(
            messages,
            [
                "error: color `blue` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color",
                "warning: hover_style: `size` is ignored (it would change the layout)",
                "warning: visited_style: `font` is ignored (it would change the layout)",
            ]
        );
    }

    #[test]
    fn signatures() {
        let tags = sheet();
        let fr = crate::parse("Le [term=iron_price]fer[/term] [b]monte[/b] [icon=iron/]").unwrap();
        let en = crate::parse("The [term=iron_price]iron[/term] rises [icon=iron/]").unwrap();
        let (fr, en) = (signature(&fr, &tags), signature(&en, &tags));
        assert_eq!(fr.behaviors, ["icon=iron", "term=iron_price"]);
        assert_eq!(fr.behaviors, en.behaviors);
        assert_ne!(fr.styles, en.styles);
    }
}
