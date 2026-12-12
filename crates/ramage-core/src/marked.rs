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
    /// [`source_location`](crate::source_location) gives its line and column.
    pub source_position: usize,
    /// Index, in characters (`char`) of the NFC-normalized source, of the `[` of the tag that
    /// closed the range (`[/term]` or `[/]`). `None` for a self-closing tag, and for attributes
    /// built elsewhere (Yarn lines): see [`Attribute::encloses`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub close_source_position: Option<usize>,
}

impl Attribute {
    /// The main value: `iron_price` for `[term=iron_price]`.
    #[must_use]
    pub fn value(&self) -> Option<&Value> {
        self.properties.get(&self.name)
    }

    /// A property by name.
    #[must_use]
    pub fn property(&self, name: &str) -> Option<&Value> {
        self.properties.get(name)
    }

    /// Grapheme position right after the attribute.
    #[must_use]
    pub fn end(&self) -> usize {
        self.position + self.length
    }

    /// Whether the attribute marks a point (self-closing tag) rather than a range.
    #[must_use]
    pub fn is_point(&self) -> bool {
        self.length == 0
    }

    /// Whether this range contains the self-closing tag `point`, so that the point takes the
    /// style and the zone of the range.
    ///
    /// A point at a boundary of the range is inside or outside depending on where it is
    /// written: `[term]wheat[icon/][/term]` is inside, `[term]wheat[/term][icon/]` and
    /// `[icon/][term]wheat[/term]` are not. When the closing tag is unknown
    /// ([`close_source_position`](Self::close_source_position) is `None`), a point at the start
    /// of the range is inside and a point at its end is not.
    #[must_use]
    pub fn encloses(&self, point: &Attribute) -> bool {
        if self.is_point() || !point.is_point() {
            return false;
        }
        match self.close_source_position {
            Some(close) => {
                self.source_position < point.source_position && point.source_position < close
            }
            None => self.position <= point.position && point.position < self.end(),
        }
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
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The attributes, sorted by position of their opening tag in the source.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Splits the marked text into its parts.
    #[must_use]
    pub fn into_parts(self) -> (String, Vec<Attribute>) {
        (self.text, self.attributes)
    }

    /// Number of graphemes of the text.
    #[must_use]
    pub fn grapheme_count(&self) -> usize {
        self.grapheme_offsets.len() - 1
    }

    /// Byte offset of a grapheme position (clamped to the end of the text).
    #[must_use]
    pub fn byte_offset(&self, position: usize) -> usize {
        self.grapheme_offsets[position.min(self.grapheme_count())]
    }

    /// Byte range of the text covered by an attribute.
    #[must_use]
    pub fn byte_range(&self, attribute: &Attribute) -> Range<usize> {
        self.byte_offset(attribute.position)..self.byte_offset(attribute.end())
    }

    /// The text covered by an attribute.
    #[must_use]
    pub fn covered_text(&self, attribute: &Attribute) -> &str {
        &self.text[self.byte_range(attribute)]
    }

    /// Cuts the text at every attribute boundary. See [`Segment`].
    ///
    /// ```
    /// use ramage_core::{Segment, parse};
    ///
    /// // Overlapping tags: `b` covers `iron price`, `i` covers `price rises`.
    /// let marked = parse("[b]iron [i]price[/b] rises[/i][icon=up/]").unwrap();
    /// let runs: Vec<(&str, Vec<usize>)> = marked
    ///     .segments()
    ///     .into_iter()
    ///     .filter_map(|segment| match segment {
    ///         Segment::Text { text, active, .. } => Some((text, active)),
    ///         Segment::Point { .. } => None,
    ///     })
    ///     .collect();
    /// // Attribute 0 is `b`, 1 is `i` (in the order of their opening tags).
    /// assert_eq!(runs, [("iron ", vec![0]), ("price", vec![0, 1]), (" rises", vec![1])]);
    /// assert!(matches!(
    ///     marked.segments().last(),
    ///     Some(Segment::Point { position: 16, attribute: 2, .. })
    /// ));
    /// ```
    #[must_use]
    pub fn segments(&self) -> Vec<Segment<'_>> {
        segments::segments(self)
    }
}

impl std::str::FromStr for MarkedText {
    type Err = crate::ParseError;

    /// Parses markup, like [`parse`](crate::parse).
    ///
    /// ```
    /// use ramage_core::MarkedText;
    ///
    /// let marked: MarkedText = "The [b]iron[/b] price".parse().unwrap();
    /// assert_eq!(marked.text(), "The iron price");
    /// ```
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        crate::parse(input)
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
