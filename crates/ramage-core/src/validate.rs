//! Checks of texts and assets, shared by the validation tool and the Bevy plugin (which logs
//! the problems of the tag sheet and the font set when they load).

use std::fmt;

use crate::{
    MarkedText, Warning,
    assets::{
        Behavior, FontRef, FontSet, FontVariant, HexColor, IconSet, IconTint, InlineSource, TagDef,
        TagSheet, TextStyle,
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

/// What kind of problem an [`Issue`] is: a stable [`code`](IssueKind::code), to filter or
/// silence a category of issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum IssueKind {
    /// The markup does not parse.
    Syntax,
    /// An opening tag is never closed.
    UnclosedTag,
    /// A tag is not in the tag sheet.
    UnknownTag,
    /// An inline tag covers text instead of being self-closing.
    InlineNotSelfClosing,
    /// An icon tag has no icon name.
    MissingIconName,
    /// An icon tag names an icon that is not in the icon set.
    UnknownIcon,
    /// A style tag is self-closing, so it covers no text.
    EmptyStyleTag,
    /// The tag sheet defines a tag handled by Yarn Spinner.
    BuiltinTagRedefined,
    /// A tag name has characters the markup cannot write.
    InvalidTagName,
    /// A color is not `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    InvalidColor,
    /// A font variant is not one of [`FontVariant::ALL`].
    UnknownFontVariant,
    /// A font alias is not in the font set.
    UnknownFontAlias,
    /// An icon has no source, or both `image` and `atlas`.
    IconSource,
    /// An atlas icon has an empty `frames`, a `fps` that is not positive, `frames` without
    /// `fps`, or both `index` and `frames`.
    IconFrames,
    /// A `hoverStyle` or `visitedStyle` sets `font` or `size`, which are ignored.
    IgnoredDynamicStyleProperty,
    /// An `emit` behavior has an empty event name.
    EmptyEventName,
    /// A `span` tag has an empty behavior name.
    EmptyBehaviorName,
    /// The font set's default alias is not defined.
    UndefinedDefaultFont,
    /// A font override uses an undefined alias.
    UndefinedOverrideAlias,
    /// A file is missing or cannot be read.
    MissingFile,
    /// A file cannot be parsed, or is not where it should be.
    InvalidFile,
    /// A string has no translation in a language.
    MissingTranslation,
    /// A translation does not use the same variables as the reference language.
    VariableMismatch,
    /// A translation does not use the same tags as the reference language.
    TagMismatch,
}

impl IssueKind {
    /// A stable, kebab-case name: `unknown-tag`.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            IssueKind::Syntax => "syntax",
            IssueKind::UnclosedTag => "unclosed-tag",
            IssueKind::UnknownTag => "unknown-tag",
            IssueKind::InlineNotSelfClosing => "inline-not-self-closing",
            IssueKind::MissingIconName => "missing-icon-name",
            IssueKind::UnknownIcon => "unknown-icon",
            IssueKind::EmptyStyleTag => "empty-style-tag",
            IssueKind::BuiltinTagRedefined => "builtin-tag-redefined",
            IssueKind::InvalidTagName => "invalid-tag-name",
            IssueKind::InvalidColor => "invalid-color",
            IssueKind::UnknownFontVariant => "unknown-font-variant",
            IssueKind::UnknownFontAlias => "unknown-font-alias",
            IssueKind::IconSource => "icon-source",
            IssueKind::IconFrames => "icon-frames",
            IssueKind::IgnoredDynamicStyleProperty => "ignored-dynamic-style-property",
            IssueKind::EmptyEventName => "empty-event-name",
            IssueKind::EmptyBehaviorName => "empty-behavior-name",
            IssueKind::UndefinedDefaultFont => "undefined-default-font",
            IssueKind::UndefinedOverrideAlias => "undefined-override-alias",
            IssueKind::MissingFile => "missing-file",
            IssueKind::InvalidFile => "invalid-file",
            IssueKind::MissingTranslation => "missing-translation",
            IssueKind::VariableMismatch => "variable-mismatch",
            IssueKind::TagMismatch => "tag-mismatch",
        }
    }
}

impl fmt::Display for IssueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// A problem found by a check.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Issue {
    /// How serious it is.
    pub severity: Severity,
    /// What kind of problem it is.
    pub kind: IssueKind,
    /// What is wrong.
    pub message: String,
}

impl Issue {
    /// An issue of the given severity and kind.
    pub fn new(severity: Severity, kind: IssueKind, message: impl Into<String>) -> Self {
        Self {
            severity,
            kind,
            message: message.into(),
        }
    }

    /// An error.
    pub fn error(kind: IssueKind, message: impl Into<String>) -> Self {
        Self::new(Severity::Error, kind, message)
    }

    /// A warning.
    pub fn warning(kind: IssueKind, message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, kind, message)
    }
}

impl fmt::Display for Issue {
    /// `error[unknown-tag]: unknown tag [danger]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.severity {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        write!(f, "{label}[{}]: {}", self.kind, self.message)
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
/// self-closing, unknown icons. Warnings: style tags that cover nothing.
///
/// ```
/// use ramage_core::{assets::{TagSheet, from_jsonc}, validate::{IssueKind, check_text}};
///
/// let tags: TagSheet = from_jsonc(r#"{ "tags": { "b": { "style": { "underline": true } } } }"#)
///     .unwrap();
/// let report = check_text("[b]iron[/b] and [gold]wheat[/gold]", &tags, None);
/// assert!(report.marked.is_some());
/// let kinds: Vec<IssueKind> = report.issues.iter().map(|issue| issue.kind).collect();
/// assert_eq!(kinds, [IssueKind::UnknownTag]);
/// assert_eq!(report.issues[0].to_string(), "error[unknown-tag]: unknown tag [gold]");
/// ```
#[must_use]
pub fn check_text(input: &str, tags: &TagSheet, icons: Option<&IconSet>) -> TextReport {
    let (marked, warnings) = match parse_with_warnings(input) {
        Ok(parsed) => parsed,
        Err(error) => {
            return TextReport {
                marked: None,
                issues: vec![Issue::error(IssueKind::Syntax, error.to_string())],
            };
        }
    };
    let mut issues: Vec<Issue> = warnings
        .iter()
        .map(|warning| match warning {
            Warning::UnclosedTag { .. } => {
                Issue::error(IssueKind::UnclosedTag, warning.to_string())
            }
        })
        .collect();

    for attribute in marked.attributes() {
        let name = attribute.name.as_str();
        if BUILTIN_TAGS.contains(&name) {
            continue;
        }
        let Some(def) = tags.get(name) else {
            issues.push(Issue::error(
                IssueKind::UnknownTag,
                format!("unknown tag [{name}]"),
            ));
            continue;
        };
        match def {
            TagDef::Inline(inline) => {
                if !attribute.is_point() {
                    issues.push(Issue::error(
                        IssueKind::InlineNotSelfClosing,
                        format!(
                            "[{name}] is an inline tag and must be self-closing: [{name}=.../]"
                        ),
                    ));
                }
                match inline.source {
                    InlineSource::Icon => match attribute.value().and_then(|v| v.as_str()) {
                        None => issues.push(Issue::error(
                            IssueKind::MissingIconName,
                            format!("[{name}] needs an icon name: [{name}=name/]"),
                        )),
                        Some(icon) => {
                            if let Some(icons) = icons
                                && !icons.icons.contains_key(icon)
                            {
                                issues.push(Issue::error(
                                    IssueKind::UnknownIcon,
                                    format!("unknown icon [{name}={icon}/]"),
                                ));
                            }
                        }
                    },
                }
            }
            // A self-closing `span` is a point of the text (a pause, a sound...).
            TagDef::Style(_) if attribute.is_point() => {
                issues.push(Issue::warning(
                    IssueKind::EmptyStyleTag,
                    format!("[{name}] is a style tag but covers no text"),
                ));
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
///
/// ```
/// use ramage_core::{assets::{TagSheet, from_jsonc}, validate::{IssueKind, check_tag_sheet}};
///
/// let tags: TagSheet = from_jsonc(r#"{ "tags": { "gold": { "style": { "color": "gold" } } } }"#)
///     .unwrap();
/// let issues = check_tag_sheet(&tags, None);
/// assert_eq!(issues[0].0, "gold");
/// assert_eq!(issues[0].1.kind, IssueKind::InvalidColor);
/// ```
pub fn check_tag_sheet(tags: &TagSheet, fonts: Option<&FontSet>) -> Vec<(String, Issue)> {
    let mut issues = Vec::new();
    for (name, def) in &tags.tags {
        let mut push = |issue| issues.push((name.clone(), issue));
        if BUILTIN_TAGS.contains(&name.as_str()) {
            push(Issue::warning(
                IssueKind::BuiltinTagRedefined,
                format!("[{name}] is handled by Yarn Spinner; this definition is ignored"),
            ));
        }
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() {
            push(Issue::error(
                IssueKind::InvalidTagName,
                format!("tag name `{name}` can only contain letters, digits and `_`"),
            ));
        }
        if let Some(style) = def.style() {
            for issue in check_style(style, fonts) {
                push(issue);
            }
        }
        for (field, style) in [
            ("hoverStyle", def.hover_style()),
            ("visitedStyle", def.visited_style()),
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
                    push(Issue::warning(
                        IssueKind::IgnoredDynamicStyleProperty,
                        format!("{field}: `{property}` is ignored (it would change the layout)"),
                    ));
                }
            }
        }
        for behavior in [def.on_hover(), def.on_click()].into_iter().flatten() {
            let Behavior::Emit(event) = behavior;
            if event.is_empty() {
                push(Issue::error(
                    IssueKind::EmptyEventName,
                    "emit needs an event name",
                ));
            }
        }
        if def.behavior().is_some_and(str::is_empty) {
            push(Issue::error(
                IssueKind::EmptyBehaviorName,
                "behavior needs a name (or leave it out)",
            ));
        }
    }
    issues
}

fn check_style(style: &TextStyle, fonts: Option<&FontSet>) -> Vec<Issue> {
    let mut issues = Vec::new();
    for (field, color) in [("color", &style.color), ("background", &style.background)] {
        if let Some(HexColor::Invalid(color)) = color {
            issues.push(Issue::error(
                IssueKind::InvalidColor,
                format!("{field} `{color}` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color"),
            ));
        }
    }
    match &style.font {
        Some(FontRef::Variant(FontVariant::Unknown(variant))) => {
            let known: Vec<&str> = FontVariant::ALL.iter().map(FontVariant::name).collect();
            issues.push(Issue::error(
                IssueKind::UnknownFontVariant,
                format!(
                    "unknown font variant `{variant}` (expected one of {})",
                    known.join(", ")
                ),
            ));
        }
        Some(FontRef::Alias(alias)) => {
            if let Some(fonts) = fonts
                && !fonts.aliases.contains_key(alias)
            {
                issues.push(Issue::error(
                    IssueKind::UnknownFontAlias,
                    format!("unknown font alias `{alias}`"),
                ));
            }
        }
        _ => {}
    }
    issues
}

/// Checks the internal consistency of a font set (file existence is up to the caller).
#[must_use]
pub fn check_font_set(fonts: &FontSet) -> Vec<Issue> {
    let mut issues = Vec::new();
    if !fonts.aliases.contains_key(&fonts.default) {
        issues.push(Issue::error(
            IssueKind::UndefinedDefaultFont,
            format!("default font alias `{}` is not defined", fonts.default),
        ));
    }
    for (language, overrides) in &fonts.overrides {
        for (from, to) in overrides {
            for alias in [from, to] {
                if !fonts.aliases.contains_key(alias) {
                    issues.push(Issue::error(
                        IssueKind::UndefinedOverrideAlias,
                        format!("override for `{language}` uses undefined font alias `{alias}`"),
                    ));
                }
            }
        }
    }
    issues
}

/// Checks the icons of an icon set (file existence is up to the caller), by icon name.
#[must_use]
pub fn check_icon_set(icons: &IconSet) -> Vec<(String, Issue)> {
    let mut issues = Vec::new();
    for (name, icon) in &icons.icons {
        let mut issue =
            |kind, message: String| issues.push((name.clone(), Issue::error(kind, message)));
        match (&icon.image, &icon.atlas) {
            (None, None) => issue(
                IssueKind::IconSource,
                "the icon has no source: set `image` or `atlas`".into(),
            ),
            (Some(_), Some(_)) => issue(
                IssueKind::IconSource,
                "the icon has two sources: set `image` or `atlas`, not both".into(),
            ),
            _ => {}
        }
        if let Some(atlas) = &icon.atlas {
            match (&atlas.index, &atlas.frames, atlas.fps) {
                (Some(_), Some(_), _) => issue(
                    IssueKind::IconFrames,
                    "the atlas has both `index` and `frames`".into(),
                ),
                (_, Some(frames), _) if frames.is_empty() => {
                    issue(IssueKind::IconFrames, "`frames` is empty".into())
                }
                (_, Some(_), None) => issue(
                    IssueKind::IconFrames,
                    "`frames` needs `fps`, the frames per second".into(),
                ),
                _ => {}
            }
            if let Some(fps) = atlas.fps
                && (fps.is_nan() || fps <= 0.0)
            {
                issue(
                    IssueKind::IconFrames,
                    format!("`fps` must be positive, not {fps}"),
                );
            }
        }
        if let Some(IconTint::Color(HexColor::Invalid(color))) = &icon.tint {
            issue(
                IssueKind::InvalidColor,
                format!(
                    "tint `{color}` is not \"text\" or a #rgb, #rgba, #rrggbb or #rrggbbaa color"
                ),
            );
        }
    }
    issues
}

/// The tags a text uses, to compare translations of the same string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signature {
    /// Span and inline tags, with their main value (`term=iron_price`), sorted.
    /// Translations must agree on these.
    pub behaviors: Vec<String>,
    /// Style tags (and tags unknown to the sheet), sorted. Translations may legitimately differ.
    pub styles: Vec<String>,
}

/// Computes the [`Signature`] of a parsed text.
#[must_use]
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
            Some(TagDef::Span(_) | TagDef::Inline(_)) => signature.behaviors.push(entry),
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
                "b": { "style": { "font": { "variant": "bold" } } },
                "gold": { "style": { "color": "#d4a017" } },
                "term": { "span": { "onHover": { "emit": "term_hover" } } },
                "icon": { "inline": { "source": "icon" } },
                "pause": { "span": { "behavior": "pause" } }
            } }"##,
        )
        .unwrap()
    }

    fn icons() -> IconSet {
        from_jsonc(r#"{ "icons": { "iron": { "image": "icons/iron.png" } } }"#).unwrap()
    }

    #[test]
    fn icon_sets() {
        let icons: IconSet = from_jsonc(
            r##"{ "icons": {
                "ok":      { "atlas": { "image": "a.png", "tile": [8, 8], "frames": [0, 1], "fps": 4 } },
                "none":    { "tint": "text" },
                "two":     { "image": "a.png", "atlas": { "image": "a.png", "tile": [8, 8], "index": 0 } },
                "empty":   { "atlas": { "image": "a.png", "tile": [8, 8], "frames": [], "fps": 4 } },
                "still":   { "atlas": { "image": "a.png", "tile": [8, 8], "frames": [0], "fps": 0 } },
                "both":    { "atlas": { "image": "a.png", "tile": [8, 8], "index": 1, "frames": [0], "fps": 4 } },
                "nofps":   { "atlas": { "image": "a.png", "tile": [8, 8], "frames": [0] } },
                "tint":    { "image": "a.png", "tint": "gold" }
            } }"##,
        )
        .unwrap();
        let issues: Vec<(String, IssueKind)> = check_icon_set(&icons)
            .into_iter()
            .map(|(name, issue)| (name, issue.kind))
            .collect();
        let expected = [
            ("both", IssueKind::IconFrames),
            ("empty", IssueKind::IconFrames),
            ("nofps", IssueKind::IconFrames),
            ("none", IssueKind::IconSource),
            ("still", IssueKind::IconFrames),
            ("tint", IssueKind::InvalidColor),
            ("two", IssueKind::IconSource),
        ]
        .map(|(name, kind)| (name.to_owned(), kind));
        assert_eq!(issues, expected);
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
            ["error[unknown-tag]: unknown tag [danger]"]
        );
        assert_eq!(
            messages("[icon=gold/]"),
            ["error[unknown-icon]: unknown icon [icon=gold/]"]
        );
        assert_eq!(
            messages("[icon/]"),
            ["error[missing-icon-name]: [icon] needs an icon name: [icon=name/]"]
        );
        assert_eq!(
            messages("[icon=iron]x[/icon]"),
            [
                "error[inline-not-self-closing]: [icon] is an inline tag and must be self-closing: [icon=.../]"
            ]
        );
        assert_eq!(
            messages("[b]x"),
            ["error[unclosed-tag]: [b] is never closed (tag at character 0)"]
        );
        assert_eq!(messages("x[/b]").len(), 1);
        assert_eq!(
            messages("[b/]"),
            ["warning[empty-style-tag]: [b] is a style tag but covers no text"]
        );
        assert!(messages("[nomarkup][danger][/nomarkup]").is_empty());
        // A self-closing span marks a point: no warning.
        assert!(messages("a[pause=1/] b").is_empty());
    }

    #[test]
    fn sheet_checks() {
        let fonts: FontSet =
            from_jsonc(r#"{ "aliases": { "body": { "regular": "a.ttf" } }, "default": "title" }"#)
                .unwrap();
        assert_eq!(check_font_set(&fonts).len(), 1);
        let tags: TagSheet = from_jsonc(
            r##"{ "tags": {
                "bad-name": { "style": { "color": "#fff" } },
                "c": { "style": { "color": "red", "font": { "variant": "heavy" } } },
                "d": { "style": { "font": { "alias": "title" } } }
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
                "link": { "span": {
                    "hoverStyle": { "color": "blue", "size": { "em": 1.2 } },
                    "visitedStyle": { "font": { "variant": "bold" }, "color": "#9b7fd4" }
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
                "error[invalid-color]: color `blue` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color",
                "warning[ignored-dynamic-style-property]: hoverStyle: `size` is ignored (it would change the layout)",
                "warning[ignored-dynamic-style-property]: visitedStyle: `font` is ignored (it would change the layout)",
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
