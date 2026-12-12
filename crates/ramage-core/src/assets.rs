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
//!         "b": { "style": { "font": { "variant": "bold" } } },
//!         "gold": { "style": { "color": "#d4a017" } },
//!         "term": { "span": {
//!             "style": { "color": "#7fb3ff", "underline": true },
//!             "onHover": { "emit": "term_hover" },
//!             "cursor": "pointer"
//!         } },
//!         "icon": { "inline": { "source": "icon", "height": { "em": 1.0 } } },
//!         "shake": { "span": { "behavior": "shake" } }
//!     }
//! }"##).unwrap();
//! assert!(matches!(sheet.get("term"), Some(TagDef::Span(_))));
//! assert_eq!(sheet.get("shake").and_then(TagDef::behavior), Some("shake"));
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
///
/// # Errors
///
/// A [`JsoncError`], with its line and column, when the text is not valid JSON once comments are
/// removed, or does not match `T` (an unknown field, a missing one, a wrong type).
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
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&TagDef> {
        self.tags.get(name)
    }

    /// The sheet with one more tag (replacing a tag of the same name), to write a sheet in
    /// Rust.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, def: TagDef) -> Self {
        self.tags.insert(name.into(), def);
        self
    }

    /// This sheet on top of `base`: tags defined here win. The result extends nothing.
    #[must_use]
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
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[expect(
    clippy::large_enum_variant,
    reason = "a sheet holds a few dozen tags, loaded once: boxing `Span` would only make it \
              harder to write"
)]
pub enum TagDef {
    /// Changes how the covered text looks; styles stack.
    Style(TextStyle),
    /// A style, interaction (hover, click, cursor) and a behavior written in Rust, all
    /// optional. Self-closing (`[pause=0.5/]`, `[sound=chime/]`), it marks a point of the text
    /// that a progressive reveal announces.
    Span(SpanTag),
    /// Replaced by inline content (an image); used self-closing: `[icon=gold/]`.
    Inline(Inline),
}

impl TagDef {
    /// Short name of the kind of tag, as written in a tag sheet, for messages.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            TagDef::Style(_) => "style",
            TagDef::Span(_) => "span",
            TagDef::Inline(_) => "inline",
        }
    }

    /// The text style the tag applies, if any.
    #[must_use]
    pub fn style(&self) -> Option<&TextStyle> {
        match self {
            TagDef::Style(style) => Some(style),
            TagDef::Span(span) => Some(&span.style),
            TagDef::Inline(_) => None,
        }
    }

    /// The span definition, for a `span` tag.
    #[must_use]
    pub fn span(&self) -> Option<&SpanTag> {
        match self {
            TagDef::Span(span) => Some(span),
            _ => None,
        }
    }

    /// Name of the behavior registered in Rust, if any.
    #[must_use]
    pub fn behavior(&self) -> Option<&str> {
        self.span().and_then(|span| span.behavior.as_deref())
    }

    /// Behavior when the pointer enters the covered text.
    #[must_use]
    pub fn on_hover(&self) -> Option<&Behavior> {
        self.span().and_then(|span| span.on_hover.as_ref())
    }

    /// Behavior on click.
    #[must_use]
    pub fn on_click(&self) -> Option<&Behavior> {
        self.span().and_then(|span| span.on_click.as_ref())
    }

    /// Style added on top of [`TagDef::style`] while the pointer is over the covered text.
    #[must_use]
    pub fn hover_style(&self) -> Option<&TextStyle> {
        self.span().and_then(|span| span.hover_style.as_ref())
    }

    /// Style added on top of [`TagDef::style`] once the game has marked the tag as visited.
    #[must_use]
    pub fn visited_style(&self) -> Option<&TextStyle> {
        self.span().and_then(|span| span.visited_style.as_ref())
    }

    /// Cursor shown over the covered text.
    #[must_use]
    pub fn cursor(&self) -> Option<Cursor> {
        self.span().and_then(|span| span.cursor)
    }

    /// Whether the covered text is interactive: a `span` tag with `onHover`, `onClick`,
    /// `cursor`, `hoverStyle` or `visitedStyle`.
    pub fn is_interactive(&self) -> bool {
        self.span().is_some_and(SpanTag::is_interactive)
    }
}

/// A `span` tag: everything is optional.
///
/// ```jsonc
/// "term":  { "span": {
///   "style": { "color": "#7fb3ff", "underline": true },
///   "hoverStyle": { "color": "#b3d1ff" },
///   "onHover": { "emit": "term_hover" },
///   "cursor": "help"
/// } },
/// "shake": { "span": { "behavior": "shake" } },
/// "pause": { "span": { "behavior": "pause" } },
/// "sound": { "span": {} },
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct SpanTag {
    /// Name of a behavior written in Rust (`register_tag_behavior` in `ramage-bevy`), applied to
    /// the covered text. `pause` is built in: `[pause=0.5/]` pauses a progressive reveal.
    pub behavior: Option<String>,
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

impl SpanTag {
    /// Whether the covered text reacts to the pointer: with `onHover`, `onClick`, `cursor`,
    /// `hoverStyle` or `visitedStyle`.
    #[must_use]
    pub fn is_interactive(&self) -> bool {
        self.on_hover.is_some()
            || self.on_click.is_some()
            || self.cursor.is_some()
            || self.hover_style.is_some()
            || self.visited_style.is_some()
    }
}

/// Text style properties; unset properties are inherited from the enclosing tags.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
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
    #[must_use]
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
#[serde(rename_all = "camelCase")]
pub enum FontRef {
    /// A variant of the current family: `{ "variant": "bold" }`.
    Variant(FontVariant),
    /// A family alias of the [`FontSet`]: `{ "alias": "title" }`.
    Alias(String),
}

/// A face of a font family, written by name: `"regular"`, `"bold"`, `"italic"` or
/// `"boldItalic"` (see [`FontVariant::ALL`]).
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
    /// The variants a [`FontFamily`] can provide.
    pub const ALL: [FontVariant; 4] = [
        FontVariant::Regular,
        FontVariant::Bold,
        FontVariant::Italic,
        FontVariant::BoldItalic,
    ];

    /// The name of the variant, as written in a tag sheet.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            FontVariant::Regular => "regular",
            FontVariant::Bold => "bold",
            FontVariant::Italic => "italic",
            FontVariant::BoldItalic => "boldItalic",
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
            "boldItalic" => FontVariant::BoldItalic,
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
#[serde(rename_all = "camelCase")]
pub enum Size {
    /// Logical pixels.
    Px(f32),
    /// Relative to the current font size.
    Em(f32),
    /// Relative to the root font size.
    Rem(f32),
    /// Percentage of the viewport width: `{ "vw": 2 }`.
    Vw(f32),
    /// Percentage of the viewport height: `{ "vh": 3 }`.
    Vh(f32),
    /// Percentage of the smaller of the viewport width and height: `{ "vmin": 2 }`.
    Vmin(f32),
    /// Percentage of the larger of the viewport width and height: `{ "vmax": 2 }`.
    Vmax(f32),
}

/// What a tag does when the pointer interacts with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Behavior {
    /// Emit an event with this name: `{ "emit": "term_hover" }`.
    Emit(String),
}

/// Pointer cursor shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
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
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum InlineSource {
    /// An icon of the [`IconSet`], named by the tag's value: `[icon=gold/]`.
    Icon,
}

/// Fonts: families by alias, with per-language overrides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
#[serde(deny_unknown_fields, rename_all = "camelCase")]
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
    /// The file of a variant, if the family provides it.
    #[must_use]
    pub fn variant(&self, variant: &FontVariant) -> Option<&str> {
        match variant {
            FontVariant::Regular => Some(&self.regular),
            FontVariant::Bold => self.bold.as_deref(),
            FontVariant::Italic => self.italic.as_deref(),
            FontVariant::BoldItalic => self.bold_italic.as_deref(),
            FontVariant::Unknown(_) => None,
        }
    }

    /// All the files of the family, with their variant.
    pub fn files(&self) -> impl Iterator<Item = (FontVariant, &str)> {
        FontVariant::ALL
            .into_iter()
            .filter_map(|variant| self.variant(&variant).map(|file| (variant, file)))
    }
}

/// Icons by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct IconSet {
    /// Icons by name.
    pub icons: BTreeMap<String, Icon>,
}

/// An icon: an image file or a tile of an atlas, with how to show it.
///
/// Exactly one source, `image` or `atlas`, is expected; validation reports otherwise.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Icon {
    /// A whole image file.
    #[serde(default)]
    pub image: Option<String>,
    /// A tile (or an animation of tiles) of a texture atlas.
    #[serde(default)]
    pub atlas: Option<IconAtlas>,
    /// Tint multiplied with the image: a color, or `"text"` for the color of the text around
    /// the icon (hover and visited styles included). Untinted when unset.
    #[serde(default)]
    pub tint: Option<IconTint>,
    /// Height of the icon, instead of the `inline` tag's.
    #[serde(default)]
    pub height: Option<Size>,
    /// Width of the icon, instead of the `inline` tag's.
    #[serde(default)]
    pub width: Option<Size>,
    /// Flips the image horizontally.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_x: bool,
    /// Flips the image vertically.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_y: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Icon {
    /// An icon showing a whole image file.
    pub fn from_image(image: impl Into<String>) -> Self {
        Self {
            image: Some(image.into()),
            ..Self::default()
        }
    }

    /// The image file the icon comes from (the atlas file for an atlas icon), whatever its
    /// form. Empty when the icon has no source.
    #[must_use]
    pub fn image(&self) -> &str {
        self.image
            .as_deref()
            .or(self.atlas.as_ref().map(|atlas| atlas.image.as_str()))
            .unwrap_or_default()
    }
}

/// A texture atlas: a grid of tiles, read row by row, like Bevy's `TextureAtlasLayout::from_grid`.
///
/// Either `index` (one tile) or `frames` with `fps` (an animation) is expected; validation
/// reports otherwise.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct IconAtlas {
    /// Image file of the atlas.
    pub image: String,
    /// Tile size in pixels.
    pub tile: (u32, u32),
    /// Space between tiles in pixels, horizontally and vertically.
    #[serde(default)]
    pub padding: Option<(u32, u32)>,
    /// Space before the first tile in pixels, from the left and from the top.
    #[serde(default)]
    pub offset: Option<(u32, u32)>,
    /// Tile index, row by row.
    #[serde(default)]
    pub index: Option<u32>,
    /// Tile indices of an animation, in order.
    #[serde(default)]
    pub frames: Option<Vec<u32>>,
    /// Frames per second of the animation.
    #[serde(default)]
    pub fps: Option<f32>,
}

impl IconAtlas {
    /// The tiles shown: the frames of an animation, else the single tile (`index`, 0 when
    /// unset).
    #[must_use]
    pub fn tiles(&self) -> std::borrow::Cow<'_, [u32]> {
        match &self.frames {
            Some(frames) if !frames.is_empty() => frames.into(),
            _ => vec![self.index.unwrap_or(0)].into(),
        }
    }
}

/// The tint of an icon: `"text"`, or a color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum IconTint {
    /// The color of the text around the icon.
    Text,
    /// A color (kept even when malformed, and reported by validation).
    Color(HexColor),
}

impl From<String> for IconTint {
    fn from(text: String) -> Self {
        if text == "text" {
            IconTint::Text
        } else {
            IconTint::Color(HexColor::from(text))
        }
    }
}

impl From<IconTint> for String {
    fn from(tint: IconTint) -> Self {
        match tint {
            IconTint::Text => "text".to_owned(),
            IconTint::Color(color) => color.into(),
        }
    }
}

/// Parses a `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` color into sRGB bytes.
#[must_use]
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
            fonts.aliases["body"].variant(&FontVariant::Bold),
            Some("fonts/Body-Bold.ttf")
        );
        assert_eq!(fonts.aliases["body"].files().count(), 2);

        let icons: IconSet = from_jsonc(
            r#"{ "icons": {
                "gold": { "image": "icons/gold.png" },
                "wheat": { "atlas": { "image": "icons/goods.png", "tile": [32, 32], "index": 7 } }
            } }"#,
        )
        .unwrap();
        assert_eq!(icons.icons["wheat"].image(), "icons/goods.png");
    }

    #[test]
    fn icon_forms() {
        let icons: IconSet = from_jsonc(
            r##"{ "icons": {
                "gold":  { "image": "icons/gold.png" },
                "coin":  { "atlas": { "image": "icons/coin.png", "tile": [16, 16], "padding": [1, 2], "offset": [3, 4], "frames": [0, 1, 2, 3], "fps": 8 } },
                "warn":  { "image": "icons/warn.png", "tint": "text" },
                "star":  { "image": "icons/star.png", "tint": "#ffd700", "height": { "em": 1.2 }, "flipX": true },
                "bad":   { "image": "icons/bad.png", "tint": "gold" }
            } }"##,
        )
        .unwrap();
        assert_eq!(icons.icons["gold"], Icon::from_image("icons/gold.png"));
        let coin = icons.icons["coin"].atlas.as_ref().unwrap();
        assert_eq!(*coin.tiles(), [0, 1, 2, 3]);
        assert_eq!((coin.padding, coin.offset), (Some((1, 2)), Some((3, 4))));
        assert_eq!(coin.fps, Some(8.0));
        assert_eq!(icons.icons["coin"].image(), "icons/coin.png");
        assert_eq!(icons.icons["warn"].tint, Some(IconTint::Text));
        let star = &icons.icons["star"];
        assert_eq!(
            star.tint,
            Some(IconTint::Color(HexColor::Rgba([0xff, 0xd7, 0, 255])))
        );
        assert_eq!(star.height, Some(Size::Em(1.2)));
        assert!(star.flip_x && !star.flip_y);
        // A malformed tint is kept, for validation to report.
        assert_eq!(
            icons.icons["bad"].tint,
            Some(IconTint::Color(HexColor::Invalid("gold".into())))
        );
        assert!(
            from_jsonc::<IconSet>(r#"{ "icons": { "x": { "image": "a.png", "flip": true } } }"#)
                .is_err()
        );
    }

    #[test]
    fn sheets_merge() {
        let base: TagSheet =
            from_jsonc(r##"{ "tags": { "b": { "style": { "color": "#000" } }, "i": { "span": { "behavior": "x" } } } }"##)
                .unwrap();
        let theme: TagSheet = from_jsonc(
            r##"{ "extends": "base.jsonc", "tags": { "b": { "style": { "color": "#fff" } } } }"##,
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
                "ok": { "style": { "color": "#d4a017", "font": { "variant": "bold" } } },
                "bad": { "style": { "color": "red", "background": "#12345", "font": { "variant": "heavy" } } }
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
                "pause": { "span": { "behavior": "pause" } },
                "tip": { "span": {
                    "behavior": "tip",
                    "style": { "color": "#7fb3ff", "underline": true },
                    "onHover": { "emit": "tip_hover" },
                    "cursor": "help"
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
        // Every field is optional.
        let empty = from_jsonc::<TagSheet>(r#"{ "tags": { "x": { "span": {} } } }"#).unwrap();
        assert!(!empty.get("x").unwrap().is_interactive());
        assert_eq!(empty.get("x").unwrap().behavior(), None);
    }

    #[test]
    fn hover_and_visited_styles() {
        let sheet: TagSheet = from_jsonc(
            r##"{ "tags": {
                "link": { "span": {
                    "style": { "color": "#5dade2" },
                    "hoverStyle": { "color": "#aed6f1" },
                    "visitedStyle": { "color": "#9b7fd4", "underline": false }
                } },
                "plain": { "span": { "style": { "color": "#fff" } } },
                "hl": { "span": { "behavior": "hl", "hoverStyle": { "background": "#000" } } }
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
        // A span with only a style does not react to the pointer.
        assert!(!sheet.get("plain").unwrap().is_interactive());
        let hl = sheet.get("hl").unwrap();
        assert!(hl.is_interactive());
        assert!(hl.hover_style().is_some());
    }

    #[test]
    fn names_are_camel_case() {
        let fonts: FontSet = from_jsonc(
            r#"{ "aliases": { "body": { "regular": "r.ttf", "boldItalic": "bi.ttf" } }, "default": "body" }"#,
        )
        .unwrap();
        assert_eq!(
            fonts.aliases["body"].variant(&FontVariant::BoldItalic),
            Some("bi.ttf")
        );
        let sheet: TagSheet = from_jsonc(
            r##"{ "tags": { "x": { "span": { "style": { "font": { "variant": "boldItalic" }, "size": { "rem": 2 } }, "cursor": "notAllowed" } } } }"##,
        )
        .unwrap();
        let x = sheet.get("x").unwrap();
        assert_eq!(
            x.style().unwrap().font,
            Some(FontRef::Variant(FontVariant::BoldItalic))
        );
        assert_eq!(x.cursor(), Some(Cursor::NotAllowed));
        // The old PascalCase names are rejected.
        assert!(from_jsonc::<TagSheet>(r##"{ "tags": { "x": { "Style": {} } } }"##).is_err());
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(
            from_jsonc::<TagSheet>(r##"{ "tags": { "b": { "style": { "colour": "#fff" } } } }"##)
                .is_err()
        );
    }

    #[test]
    fn comments_keep_error_positions() {
        let source = "/* a block\n   comment */ {\n  // a line comment\n  \"tags\": { \"b\": { \"style\": { \"colour\": \"#fff\" } } }\n}";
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
