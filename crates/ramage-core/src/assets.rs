//! Asset formats, read from JSONC files (JSON with comments): tags ([`TagSheet`]), fonts
//! ([`FontSet`]) and icons ([`IconSet`]).
//!
//! These are plain data types, shared by the Bevy plugin (asset loaders) and the validation
//! tool. Load them with [`from_jsonc`]. With the `schema` feature, [`json_schemas`] gives their
//! JSON Schemas, for completion and checks in editors.
//!
//! ```
//! use ramage_core::assets::{TagDef, TagSheet, from_jsonc};
//!
//! let sheet: TagSheet = from_jsonc(r##"{
//!     // Comments are allowed.
//!     "tags": {
//!         "b": { "Style": { "font": { "Variant": "bold" } } },
//!         "gold": { "Style": { "color": "#d4a017" } },
//!         "term": { "Wrapper": {
//!             "style": { "color": "#7fb3ff", "underline": true },
//!             "on_hover": { "Emit": "term_hover" },
//!             "cursor": "Pointer"
//!         } },
//!         "icon": { "Inline": { "source": "Icon", "height": { "Em": 1.0 } } },
//!         "shake": { "Custom": { "behavior": "shake" } }
//!     }
//! }"##).unwrap();
//! assert!(matches!(sheet.get("term"), Some(TagDef::Wrapper(_))));
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

#[cfg(feature = "schema")]
mod schema;
#[cfg(feature = "schema")]
pub use schema::json_schemas;

/// Error returned by [`from_jsonc`]: what is wrong, and where.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message} (line {line}, column {column})")]
pub struct JsoncError {
    /// Line of the error, from 1 (0 when unknown).
    pub line: usize,
    /// Column of the error, from 1 (0 when unknown).
    pub column: usize,
    /// What is wrong, without the position.
    pub message: String,
}

impl From<serde_json::Error> for JsoncError {
    fn from(error: serde_json::Error) -> Self {
        let (line, column) = (error.line(), error.column());
        let message = error.to_string();
        let message = message
            .strip_suffix(&format!(" at line {line} column {column}"))
            .unwrap_or(&message)
            .to_owned();
        JsoncError {
            line,
            column,
            message,
        }
    }
}

/// Parses a JSONC asset: JSON with `//` and `/* */` comments.
pub fn from_jsonc<T: DeserializeOwned>(source: &str) -> Result<T, JsoncError> {
    Ok(serde_json::from_str(&strip_comments(source))?)
}

/// Replaces comments with spaces, keeping line breaks, so that error positions still match the
/// source.
fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                out.push(' ');
                while chars.next_if(|&next| next != '\n').is_some() {
                    out.push(' ');
                }
            }
            ('/', Some('*')) => {
                chars.next();
                out.push_str("  ");
                let mut previous = '\0';
                for next in chars.by_ref() {
                    out.push(if next == '\n' { '\n' } else { ' ' });
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// The tag vocabulary: what each tag name means.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TagSheet {
    /// Path of a base sheet whose tags this one overrides (themes).
    #[serde(default)]
    pub extends: Option<String>,
    /// Tags by name.
    #[serde(default)]
    pub tags: BTreeMap<String, TagDef>,
}

impl TagSheet {
    /// A tag by name.
    pub fn get(&self, name: &str) -> Option<&TagDef> {
        self.tags.get(name)
    }

    /// The sheet with one more tag (replacing a tag of the same name), to write a sheet in
    /// Rust.
    pub fn with(mut self, name: impl Into<String>, def: TagDef) -> Self {
        self.tags.insert(name.into(), def);
        self
    }

    /// This sheet on top of `base`: tags defined here win. The result extends nothing.
    pub fn merged_over(self, base: TagSheet) -> TagSheet {
        let mut tags = base.tags;
        tags.extend(self.tags);
        TagSheet {
            extends: None,
            tags,
        }
    }
}

/// What a tag does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub enum TagDef {
    /// Changes how the covered text looks; styles stack.
    Style(TextStyle),
    /// A style plus behaviors (hover, click) on the covered text.
    Wrapper(Wrapper),
    /// Replaced by inline content (an image); used self-closing: `[icon=gold/]`.
    Inline(Inline),
    /// A behavior registered in Rust, with an optional style and interaction.
    Custom(CustomTag),
}

impl TagDef {
    /// Short name of the kind of tag, for messages.
    pub fn kind(&self) -> &'static str {
        match self {
            TagDef::Style(_) => "Style",
            TagDef::Wrapper(_) => "Wrapper",
            TagDef::Inline(_) => "Inline",
            TagDef::Custom(_) => "Custom",
        }
    }

    /// The text style the tag applies, if any.
    pub fn style(&self) -> Option<&TextStyle> {
        match self {
            TagDef::Style(style) => Some(style),
            TagDef::Wrapper(wrapper) => Some(&wrapper.style),
            TagDef::Custom(custom) => Some(&custom.style),
            TagDef::Inline(_) => None,
        }
    }

    /// Behavior when the pointer enters the covered text.
    pub fn on_hover(&self) -> Option<&Behavior> {
        match self {
            TagDef::Wrapper(wrapper) => wrapper.on_hover.as_ref(),
            TagDef::Custom(custom) => custom.on_hover.as_ref(),
            _ => None,
        }
    }

    /// Behavior on click.
    pub fn on_click(&self) -> Option<&Behavior> {
        match self {
            TagDef::Wrapper(wrapper) => wrapper.on_click.as_ref(),
            TagDef::Custom(custom) => custom.on_click.as_ref(),
            _ => None,
        }
    }

    /// Style added on top of [`TagDef::style`] while the pointer is over the covered text.
    pub fn hover_style(&self) -> Option<&TextStyle> {
        match self {
            TagDef::Wrapper(wrapper) => wrapper.hover_style.as_ref(),
            TagDef::Custom(custom) => custom.hover_style.as_ref(),
            _ => None,
        }
    }

    /// Style added on top of [`TagDef::style`] once the game has marked the tag as visited.
    pub fn visited_style(&self) -> Option<&TextStyle> {
        match self {
            TagDef::Wrapper(wrapper) => wrapper.visited_style.as_ref(),
            TagDef::Custom(custom) => custom.visited_style.as_ref(),
            _ => None,
        }
    }

    /// Cursor shown over the covered text.
    pub fn cursor(&self) -> Option<Cursor> {
        match self {
            TagDef::Wrapper(wrapper) => wrapper.cursor,
            TagDef::Custom(custom) => custom.cursor,
            _ => None,
        }
    }

    /// Whether the covered text is interactive: always for a wrapper, for a custom tag when it
    /// has a behavior, a cursor, a hover style or a visited style.
    pub fn is_interactive(&self) -> bool {
        match self {
            TagDef::Wrapper(_) => true,
            TagDef::Custom(custom) => {
                custom.on_hover.is_some()
                    || custom.on_click.is_some()
                    || custom.cursor.is_some()
                    || custom.hover_style.is_some()
                    || custom.visited_style.is_some()
            }
            _ => false,
        }
    }
}

/// A tag whose behavior is written in Rust (`register_tag_behavior` in `ramage-bevy`). It can
/// also style its text and react to the pointer, like a [`Wrapper`]:
///
/// ```jsonc
/// "tip": { "Custom": { "behavior": "tip", "style": { "color": "#7fb3ff", "underline": true } } },
/// "pause": { "Custom": { "behavior": "pause" } },
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CustomTag {
    /// Name the behavior is registered under.
    pub behavior: String,
    /// Style of the covered text.
    #[serde(default)]
    pub style: TextStyle,
    /// Style added on top of `style` while the pointer is over the covered text. Only
    /// `color`, `underline`, `strikethrough` and `background` are applied.
    #[serde(default)]
    pub hover_style: Option<TextStyle>,
    /// Style added on top of `style` once the game has marked the tag as visited
    /// (`VisitedTags` in `ramage-bevy`). Only `color`, `underline`, `strikethrough` and
    /// `background` are applied.
    #[serde(default)]
    pub visited_style: Option<TextStyle>,
    /// Behavior when the pointer enters the covered text.
    #[serde(default)]
    pub on_hover: Option<Behavior>,
    /// Behavior on click.
    #[serde(default)]
    pub on_click: Option<Behavior>,
    /// Cursor shown over the covered text.
    #[serde(default)]
    pub cursor: Option<Cursor>,
}

/// Text style properties; unset properties are inherited from the enclosing tags.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct TextStyle {
    /// Font: a variant of the current family, or another family.
    pub font: Option<FontRef>,
    /// Text color.
    pub color: Option<HexColor>,
    /// Font size.
    pub size: Option<Size>,
    /// Underline the text.
    pub underline: Option<bool>,
    /// Strike the text through.
    pub strikethrough: Option<bool>,
    /// Background color behind the text.
    pub background: Option<HexColor>,
}

/// A color, written `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
///
/// A malformed color does not make the whole file fail: it is kept as
/// [`HexColor::Invalid`], reported by validation, and ignored when rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum HexColor {
    /// sRGB bytes: red, green, blue, alpha.
    Rgba([u8; 4]),
    /// A string that is not a color, as written.
    Invalid(String),
}

impl HexColor {
    /// The sRGB bytes, unless the color is invalid.
    pub fn rgba(&self) -> Option<[u8; 4]> {
        match self {
            HexColor::Rgba(rgba) => Some(*rgba),
            HexColor::Invalid(_) => None,
        }
    }
}

impl From<String> for HexColor {
    fn from(text: String) -> Self {
        match parse_color(&text) {
            Some(rgba) => HexColor::Rgba(rgba),
            None => HexColor::Invalid(text),
        }
    }
}

impl From<&str> for HexColor {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<HexColor> for String {
    fn from(color: HexColor) -> Self {
        color.to_string()
    }
}

impl std::fmt::Display for HexColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HexColor::Rgba([r, g, b, a]) => write!(f, "#{r:02x}{g:02x}{b:02x}{a:02x}"),
            HexColor::Invalid(text) => f.write_str(text),
        }
    }
}

/// Font selection in a style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FontRef {
    /// A variant of the current family: `{ "Variant": "bold" }`.
    Variant(FontVariant),
    /// A family alias of the [`FontSet`].
    Alias(String),
}

/// Font variants a [`FontFamily`] can provide.
pub const FONT_VARIANTS: [&str; 4] = ["regular", "bold", "italic", "bold_italic"];

/// A face of a font family, written by name: `"regular"`, `"bold"`, `"italic"` or
/// `"bold_italic"` (see [`FONT_VARIANTS`]).
///
/// An unknown name does not make the whole file fail: it is kept as
/// [`FontVariant::Unknown`], reported by validation, and ignored when rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum FontVariant {
    /// The regular face.
    Regular,
    /// The bold face.
    Bold,
    /// The italic face.
    Italic,
    /// The bold italic face.
    BoldItalic,
    /// A name that is not a variant, as written.
    Unknown(String),
}

impl FontVariant {
    /// The name of the variant, as written in a tag sheet.
    pub fn name(&self) -> &str {
        match self {
            FontVariant::Regular => "regular",
            FontVariant::Bold => "bold",
            FontVariant::Italic => "italic",
            FontVariant::BoldItalic => "bold_italic",
            FontVariant::Unknown(name) => name,
        }
    }
}

impl From<String> for FontVariant {
    fn from(name: String) -> Self {
        match name.as_str() {
            "regular" => FontVariant::Regular,
            "bold" => FontVariant::Bold,
            "italic" => FontVariant::Italic,
            "bold_italic" => FontVariant::BoldItalic,
            _ => FontVariant::Unknown(name),
        }
    }
}

impl From<&str> for FontVariant {
    fn from(name: &str) -> Self {
        name.to_owned().into()
    }
}

impl From<FontVariant> for String {
    fn from(variant: FontVariant) -> Self {
        variant.name().to_owned()
    }
}

/// A size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Size {
    /// Logical pixels.
    Px(f32),
    /// Relative to the current font size.
    Em(f32),
    /// Relative to the root font size.
    Rem(f32),
}

/// A style plus behaviors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Wrapper {
    /// Style of the covered text.
    pub style: TextStyle,
    /// Style added on top of `style` while the pointer is over the covered text. Only
    /// `color`, `underline`, `strikethrough` and `background` are applied.
    pub hover_style: Option<TextStyle>,
    /// Style added on top of `style` once the game has marked the tag as visited
    /// (`VisitedTags` in `ramage-bevy`). Only `color`, `underline`, `strikethrough` and
    /// `background` are applied.
    pub visited_style: Option<TextStyle>,
    /// Behavior when the pointer enters the covered text.
    pub on_hover: Option<Behavior>,
    /// Behavior on click.
    pub on_click: Option<Behavior>,
    /// Cursor shown over the covered text.
    pub cursor: Option<Cursor>,
}

/// A behavior triggered by a [`Wrapper`] tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub enum Behavior {
    /// Emit an event with this name.
    Emit(String),
}

/// Pointer cursor shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub enum Cursor {
    /// The default arrow.
    Default,
    /// A hand, for clickable text.
    Pointer,
    /// A text cursor.
    Text,
    /// A question mark.
    Help,
    /// Not allowed.
    NotAllowed,
}

/// Inline content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Inline {
    /// Where the content comes from.
    pub source: InlineSource,
    /// Height of the content.
    #[serde(default)]
    pub height: Option<Size>,
    /// Width of the content (keeps the aspect ratio when unset).
    #[serde(default)]
    pub width: Option<Size>,
}

/// Source of inline content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[non_exhaustive]
pub enum InlineSource {
    /// An icon of the [`IconSet`], named by the tag's value: `[icon=gold/]`.
    Icon,
}

/// Fonts: families by alias, with per-language overrides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FontSet {
    /// Families by alias.
    pub aliases: BTreeMap<String, FontFamily>,
    /// Alias used by default.
    pub default: String,
    /// Per language, alias replacements: `"ja": { "body": "body_cjk" }`.
    #[serde(default)]
    pub overrides: BTreeMap<String, BTreeMap<String, String>>,
    /// Font files tried, in order, for characters missing from the selected font.
    #[serde(default)]
    pub fallback: Vec<String>,
}

impl FontSet {
    /// The alias to use for `alias` in `language`, after overrides.
    pub fn resolve_alias<'a>(&'a self, alias: &'a str, language: Option<&str>) -> &'a str {
        language
            .and_then(|language| self.overrides.get(language))
            .and_then(|overrides| overrides.get(alias))
            .map_or(alias, String::as_str)
    }
}

/// Font files of a family.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct FontFamily {
    /// Regular face.
    pub regular: String,
    /// Bold face.
    #[serde(default)]
    pub bold: Option<String>,
    /// Italic face.
    #[serde(default)]
    pub italic: Option<String>,
    /// Bold italic face.
    #[serde(default)]
    pub bold_italic: Option<String>,
}

impl FontFamily {
    /// The file of a variant (see [`FONT_VARIANTS`]), if the family provides it.
    pub fn variant(&self, variant: &str) -> Option<&str> {
        match variant {
            "regular" => Some(&self.regular),
            "bold" => self.bold.as_deref(),
            "italic" => self.italic.as_deref(),
            "bold_italic" => self.bold_italic.as_deref(),
            _ => None,
        }
    }

    /// All the files of the family, with their variant name.
    pub fn files(&self) -> impl Iterator<Item = (&'static str, &str)> {
        FONT_VARIANTS
            .into_iter()
            .filter_map(|variant| self.variant(variant).map(|file| (variant, file)))
    }
}

/// Icons by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct IconSet {
    /// Icons by name.
    pub icons: BTreeMap<String, Icon>,
}

/// An icon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Icon {
    /// A whole image file.
    Image(String),
    /// A tile of a texture atlas.
    Atlas {
        /// Image file of the atlas.
        image: String,
        /// Tile size in pixels.
        tile: (u32, u32),
        /// Tile index, row by row.
        index: u32,
    },
}

impl Icon {
    /// The image file the icon comes from.
    pub fn image(&self) -> &str {
        match self {
            Icon::Image(image) | Icon::Atlas { image, .. } => image,
        }
    }
}

/// Parses a `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` color into sRGB bytes.
pub fn parse_color(color: &str) -> Option<[u8; 4]> {
    let hex = color.strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok().map(|d| d * 17);
    let pair = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    match hex.len() {
        3 => Some([digit(0)?, digit(1)?, digit(2)?, 255]),
        4 => Some([digit(0)?, digit(1)?, digit(2)?, digit(3)?]),
        6 => Some([pair(0)?, pair(2)?, pair(4)?, 255]),
        8 => Some([pair(0)?, pair(2)?, pair(4)?, pair(6)?]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_color("#d4a017"), Some([0xd4, 0xa0, 0x17, 255]));
        assert_eq!(parse_color("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(parse_color("#ff000080"), Some([255, 0, 0, 0x80]));
        assert_eq!(parse_color("d4a017"), None);
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("#ggg"), None);
    }

    #[test]
    fn font_and_icon_sets() {
        let fonts: FontSet = from_jsonc(
            r#"{
                "aliases": {
                    "body": { "regular": "fonts/Body.ttf", "bold": "fonts/Body-Bold.ttf" },
                    "body_cjk": { "regular": "fonts/BodyCjk.ttf" }
                },
                "default": "body",
                "overrides": { "ja": { "body": "body_cjk" } },
                "fallback": ["fonts/Symbols.ttf"]
            }"#,
        )
        .unwrap();
        assert_eq!(fonts.resolve_alias("body", Some("ja")), "body_cjk");
        assert_eq!(fonts.resolve_alias("body", Some("fr")), "body");
        assert_eq!(
            fonts.aliases["body"].variant("bold"),
            Some("fonts/Body-Bold.ttf")
        );
        assert_eq!(fonts.aliases["body"].files().count(), 2);

        let icons: IconSet = from_jsonc(
            r#"{ "icons": {
                "gold": { "Image": "icons/gold.png" },
                "wheat": { "Atlas": { "image": "icons/goods.png", "tile": [32, 32], "index": 7 } }
            } }"#,
        )
        .unwrap();
        assert_eq!(icons.icons["wheat"].image(), "icons/goods.png");
    }

    #[test]
    fn sheets_merge() {
        let base: TagSheet =
            from_jsonc(r##"{ "tags": { "b": { "Style": { "color": "#000" } }, "i": { "Custom": { "behavior": "x" } } } }"##)
                .unwrap();
        let theme: TagSheet = from_jsonc(
            r##"{ "extends": "base.jsonc", "tags": { "b": { "Style": { "color": "#fff" } } } }"##,
        )
        .unwrap();
        assert_eq!(theme.extends.as_deref(), Some("base.jsonc"));
        let merged = theme.merged_over(base);
        assert_eq!(merged.tags.len(), 2);
        assert_eq!(
            merged.get("b").unwrap().style().unwrap().color,
            Some(HexColor::Rgba([255, 255, 255, 255]))
        );
    }

    #[test]
    fn invalid_colors_and_variants_are_kept_not_rejected() {
        let sheet: TagSheet = from_jsonc(
            r##"{ "tags": {
                "ok": { "Style": { "color": "#d4a017", "font": { "Variant": "bold" } } },
                "bad": { "Style": { "color": "red", "background": "#12345", "font": { "Variant": "heavy" } } }
            } }"##,
        )
        .unwrap();
        let ok = sheet.get("ok").unwrap().style().unwrap();
        assert_eq!(
            ok.color.as_ref().and_then(HexColor::rgba),
            Some([0xd4, 0xa0, 0x17, 255])
        );
        assert_eq!(ok.font, Some(FontRef::Variant(FontVariant::Bold)));
        let bad = sheet.get("bad").unwrap().style().unwrap();
        assert_eq!(bad.color, Some(HexColor::Invalid("red".into())));
        assert_eq!(bad.background, Some(HexColor::Invalid("#12345".into())));
        assert_eq!(
            bad.font,
            Some(FontRef::Variant(FontVariant::Unknown("heavy".into())))
        );
    }

    #[test]
    fn custom_tags_can_style_and_interact() {
        let sheet: TagSheet = from_jsonc(
            r##"{ "tags": {
                "pause": { "Custom": { "behavior": "pause" } },
                "tip": { "Custom": {
                    "behavior": "tip",
                    "style": { "color": "#7fb3ff", "underline": true },
                    "on_hover": { "Emit": "tip_hover" },
                    "cursor": "Help"
                } }
            } }"##,
        )
        .unwrap();
        let pause = sheet.get("pause").unwrap();
        assert!(!pause.is_interactive());
        assert_eq!(pause.style(), Some(&TextStyle::default()));
        let tip = sheet.get("tip").unwrap();
        assert!(tip.is_interactive());
        assert_eq!(tip.style().unwrap().underline, Some(true));
        assert_eq!(tip.on_hover(), Some(&Behavior::Emit("tip_hover".into())));
        assert_eq!(tip.cursor(), Some(Cursor::Help));
        // The short form is gone.
        assert!(from_jsonc::<TagSheet>(r#"{ "tags": { "x": { "Custom": "x" } } }"#).is_err());
    }

    #[test]
    fn hover_and_visited_styles() {
        let sheet: TagSheet = from_jsonc(
            r##"{ "tags": {
                "link": { "Wrapper": {
                    "style": { "color": "#5dade2" },
                    "hover_style": { "color": "#aed6f1" },
                    "visited_style": { "color": "#9b7fd4", "underline": false }
                } },
                "plain": { "Wrapper": { "style": { "color": "#fff" } } },
                "hl": { "Custom": { "behavior": "hl", "hover_style": { "background": "#000" } } }
            } }"##,
        )
        .unwrap();
        let link = sheet.get("link").unwrap();
        assert_eq!(
            link.hover_style()
                .unwrap()
                .color
                .as_ref()
                .and_then(HexColor::rgba),
            Some([0xae, 0xd6, 0xf1, 255])
        );
        assert_eq!(link.visited_style().unwrap().underline, Some(false));
        assert_eq!(sheet.get("plain").unwrap().hover_style(), None);
        assert_eq!(sheet.get("plain").unwrap().visited_style(), None);
        let hl = sheet.get("hl").unwrap();
        assert!(hl.is_interactive());
        assert!(hl.hover_style().is_some());
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(
            from_jsonc::<TagSheet>(r##"{ "tags": { "b": { "Style": { "colour": "#fff" } } } }"##)
                .is_err()
        );
    }

    #[test]
    fn comments_keep_error_positions() {
        let source = "/* a block\n   comment */ {\n  // a line comment\n  \"tags\": { \"b\": { \"Style\": { \"colour\": \"#fff\" } } }\n}";
        let error = from_jsonc::<TagSheet>(source).unwrap_err();
        assert_eq!(error.line, 4, "{error}");
        assert!(
            error.message.starts_with("unknown field `colour`"),
            "{error}"
        );
        assert!(!error.message.contains("at line"), "{error}");
    }

    #[test]
    fn comment_markers_in_strings_are_text() {
        let sheet: TagSheet = from_jsonc(r#"{ "extends": "a//b /* c */ \"//\"" } // end"#).unwrap();
        assert_eq!(sheet.extends.as_deref(), Some(r#"a//b /* c */ "//""#));
    }
}
