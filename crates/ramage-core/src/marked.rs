use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use crate::{Properties, Segment, Value, segments};

/// A range of a [`MarkedText`] covered by a tag.
///
/// Positions and lengths count **grapheme clusters** of the plain text (what a reader sees as
/// one character), like Yarn Spinner: `👍🏽` counts for one. A self-closing tag
/// (`[icon=iron/]`) gives an attribute of length 0.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Attribute {
    /// Tag name: `b` for `[b]`.
    pub name: String,
    /// First grapheme covered.
    pub position: usize,
    /// Number of graphemes covered.
    pub length: usize,
    /// Properties, including the main value of `[name=value]` stored under `name`.
    pub properties: Properties,
    /// Index, in characters (`char`) of the NFC-normalized source, of the opening `[`.
    pub source_position: usize,
}

impl Attribute {
    /// The main value: `iron_price` for `[term=iron_price]`.
    pub fn value(&self) -> Option<&Value> {
        self.properties.get(&self.name)
    }

    /// A property by name.
    pub fn property(&self, name: &str) -> Option<&Value> {
        self.properties.get(name)
    }

    /// Grapheme position right after the attribute.
    pub fn end(&self) -> usize {
        self.position + self.length
    }

    /// Whether the attribute marks a point (self-closing tag) rather than a range.
    pub fn is_point(&self) -> bool {
        self.length == 0
    }
}

/// Plain text plus attribute ranges, which may overlap.
///
/// Produced by [`crate::parse`], or built from attributes computed elsewhere (Yarn Spinner
/// lines) with [`MarkedText::new`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "Parts", into = "Parts"))]
pub struct MarkedText {
    text: String,
    attributes: Vec<Attribute>,
    /// Byte offset of each grapheme, plus the text length at the end.
    grapheme_offsets: Vec<usize>,
}

impl Default for MarkedText {
    fn default() -> Self {
        Self::plain("")
    }
}

impl MarkedText {
    /// Builds a marked text from its parts. Attribute positions past the end of the text are
    /// clamped when they are used.
    pub fn new(text: impl Into<String>, attributes: Vec<Attribute>) -> Self {
        let text = text.into();
        let grapheme_offsets = text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(text.len()))
            .collect();
        Self {
            text,
            attributes,
            grapheme_offsets,
        }
    }

    /// A text without any attribute.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, Vec::new())
    }

    /// The plain text, tags removed.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The attributes, sorted by position of their opening tag in the source.
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Splits the marked text into its parts.
    pub fn into_parts(self) -> (String, Vec<Attribute>) {
        (self.text, self.attributes)
    }

    /// Number of graphemes of the text.
    pub fn grapheme_count(&self) -> usize {
        self.grapheme_offsets.len() - 1
    }

    /// Byte offset of a grapheme position (clamped to the end of the text).
    pub fn byte_offset(&self, position: usize) -> usize {
        self.grapheme_offsets[position.min(self.grapheme_count())]
    }

    /// Byte range of the text covered by an attribute.
    pub fn byte_range(&self, attribute: &Attribute) -> Range<usize> {
        self.byte_offset(attribute.position)..self.byte_offset(attribute.end())
    }

    /// The text covered by an attribute.
    pub fn covered_text(&self, attribute: &Attribute) -> &str {
        &self.text[self.byte_range(attribute)]
    }

    /// Cuts the text at every attribute boundary. See [`Segment`].
    pub fn segments(&self) -> Vec<Segment<'_>> {
        segments::segments(self)
    }
}

/// Serialized form of [`MarkedText`]: the grapheme index is rebuilt on load.
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
struct Parts {
    text: String,
    attributes: Vec<Attribute>,
}

#[cfg(feature = "serde")]
impl From<Parts> for MarkedText {
    fn from(parts: Parts) -> Self {
        MarkedText::new(parts.text, parts.attributes)
    }
}

#[cfg(feature = "serde")]
impl From<MarkedText> for Parts {
    fn from(marked: MarkedText) -> Self {
        let (text, attributes) = marked.into_parts();
        Parts { text, attributes }
    }
}
