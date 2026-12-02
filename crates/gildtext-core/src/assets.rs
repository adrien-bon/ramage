//! Asset formats, read from RON files: tags ([`TagSheet`]), fonts ([`FontSet`]) and icons
//! ([`IconSet`]).
//!
//! These are plain data types, shared by the Bevy plugin (asset loaders) and the validation
//! tool. Load them with [`from_ron`], which enables the RON extensions the formats rely on.
//!
//! ```
//! use gildtext_core::assets::{TagDef, TagSheet, from_ron};
//!
//! let sheet: TagSheet = from_ron(r##"(
//!     tags: {
//!         "b": Style(font: Variant("bold")),
//!         "gold": Style(color: "#d4a017"),
//!         "term": Wrapper(
//!             style: (color: "#7fb3ff", underline: true),
//!             on_hover: Emit("term_hover"),
//!             cursor: Pointer,
//!         ),
//!         "icon": Inline(source: Icon, height: Em(1.0)),
//!         "shake": Custom("shake"),
//!     },
//! )"##).unwrap();
//! assert!(matches!(sheet.get("term"), Some(TagDef::Wrapper(_))));
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// Error returned by [`from_ron`].
pub type RonError = ron::error::SpannedError;

/// Parses a RON asset, with the `implicit_some` and `unwrap_variant_newtypes` extensions
/// enabled (so that `color: "#fff"` and `Style(color: "#fff")` are accepted).
pub fn from_ron<T: DeserializeOwned>(source: &str) -> Result<T, RonError> {
    ron::Options::default()
        .with_default_extension(
            ron::extensions::Extensions::IMPLICIT_SOME
                | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
        )
        .from_str(source)
}

/// The tag vocabulary: what each tag name means.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
pub enum TagDef {
    /// Changes how the covered text looks; styles stack.
    Style(TextStyle),
    /// A style plus behaviors (hover, click) on the covered text.
    Wrapper(Wrapper),
    /// Replaced by inline content (an image); used self-closing: `[icon=gold/]`.
    Inline(Inline),
    /// A behavior registered in Rust under this name.
    Custom(String),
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
            _ => None,
        }
    }
}

/// Text style properties; unset properties are inherited from the enclosing tags.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TextStyle {
    /// Font: a variant of the current family, or another family.
    pub font: Option<FontRef>,
    /// Text color, `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    pub color: Option<String>,
    /// Font size.
    pub size: Option<Size>,
    /// Underline the text.
    pub underline: Option<bool>,
    /// Strike the text through.
    pub strikethrough: Option<bool>,
    /// Background color behind the text.
    pub background: Option<String>,
}

/// Font selection in a style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FontRef {
    /// A variant of the current family: `regular`, `bold`, `italic` or `bold_italic`.
    Variant(String),
    /// A family alias of the [`FontSet`].
    Alias(String),
}

/// Font variants a [`FontFamily`] can provide.
pub const FONT_VARIANTS: [&str; 4] = ["regular", "bold", "italic", "bold_italic"];

/// A size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
#[serde(default, deny_unknown_fields)]
pub struct Wrapper {
    /// Style of the covered text.
    pub style: TextStyle,
    /// Behavior when the pointer enters the covered text.
    pub on_hover: Option<Behavior>,
    /// Behavior on click.
    pub on_click: Option<Behavior>,
    /// Cursor shown over the covered text.
    pub cursor: Option<Cursor>,
}

/// A behavior triggered by a [`Wrapper`] tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Behavior {
    /// Emit an event with this name.
    Emit(String),
}

/// Pointer cursor shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
pub enum InlineSource {
    /// An icon of the [`IconSet`], named by the tag's value: `[icon=gold/]`.
    Icon,
}

/// Fonts: families by alias, with per-language overrides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
#[serde(deny_unknown_fields)]
pub struct IconSet {
    /// Icons by name.
    pub icons: BTreeMap<String, Icon>,
}

/// An icon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        let fonts: FontSet = from_ron(
            r#"(
                aliases: {
                    "body": (regular: "fonts/Body.ttf", bold: "fonts/Body-Bold.ttf"),
                    "body_cjk": (regular: "fonts/BodyCjk.ttf"),
                },
                default: "body",
                overrides: { "ja": { "body": "body_cjk" } },
                fallback: ["fonts/Symbols.ttf"],
            )"#,
        )
        .unwrap();
        assert_eq!(fonts.resolve_alias("body", Some("ja")), "body_cjk");
        assert_eq!(fonts.resolve_alias("body", Some("fr")), "body");
        assert_eq!(
            fonts.aliases["body"].variant("bold"),
            Some("fonts/Body-Bold.ttf")
        );
        assert_eq!(fonts.aliases["body"].files().count(), 2);

        let icons: IconSet = from_ron(
            r#"(icons: {
                "gold": Image("icons/gold.png"),
                "wheat": Atlas(image: "icons/goods.png", tile: (32, 32), index: 7),
            })"#,
        )
        .unwrap();
        assert_eq!(icons.icons["wheat"].image(), "icons/goods.png");
    }

    #[test]
    fn sheets_merge() {
        let base: TagSheet =
            from_ron(r##"(tags: { "b": Style(color: "#000"), "i": Custom("x") })"##).unwrap();
        let theme: TagSheet =
            from_ron(r##"(extends: "base.ron", tags: { "b": Style(color: "#fff") })"##).unwrap();
        assert_eq!(theme.extends.as_deref(), Some("base.ron"));
        let merged = theme.merged_over(base);
        assert_eq!(merged.tags.len(), 2);
        assert_eq!(
            merged.get("b").unwrap().style().unwrap().color.as_deref(),
            Some("#fff")
        );
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(from_ron::<TagSheet>(r##"(tags: { "b": Style(colour: "#fff") })"##).is_err());
    }
}
