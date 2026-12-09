use std::ops::Range;

use crate::MarkedText;

/// A piece of a [`MarkedText`] with a constant set of attributes.
///
/// Overlapping attributes need no special case: the text is cut at every boundary, and each
/// [`Segment::Text`] lists all the attributes that cover it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment<'a> {
    /// A run of text.
    Text {
        /// The text of the run.
        text: &'a str,
        /// Byte range in [`MarkedText::text`].
        bytes: Range<usize>,
        /// Grapheme range.
        graphemes: Range<usize>,
        /// Indices, in [`MarkedText::attributes`], of the attributes covering the run, in
        /// attribute order.
        active: Vec<usize>,
    },
    /// A zero-length attribute (self-closing tag) at a position.
    Point {
        /// Grapheme position.
        position: usize,
        /// Index of the attribute in [`MarkedText::attributes`].
        attribute: usize,
        /// Indices, in [`MarkedText::attributes`], of the ranges around the point (see
        /// [`Attribute::encloses`](crate::Attribute::encloses)), in attribute order.
        active: Vec<usize>,
    },
}

pub(crate) fn segments(marked: &MarkedText) -> Vec<Segment<'_>> {
    let len = marked.grapheme_count();
    let attributes = marked.attributes();
    let mut boundaries = vec![0, len];
    for attribute in attributes {
        boundaries.push(attribute.position.min(len));
        boundaries.push(attribute.end().min(len));
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut out = Vec::new();
    for (i, &start) in boundaries.iter().enumerate() {
        out.extend(
            attributes
                .iter()
                .enumerate()
                .filter(|(_, a)| a.is_point() && a.position.min(len) == start)
                .map(|(attribute, point)| Segment::Point {
                    position: start,
                    attribute,
                    active: attributes
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| a.encloses(point))
                        .map(|(index, _)| index)
                        .collect(),
                }),
        );
        let Some(&end) = boundaries.get(i + 1) else {
            break;
        };
        let active = attributes
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.is_point() && a.position <= start && a.end() >= end)
            .map(|(index, _)| index)
            .collect();
        let bytes = marked.byte_offset(start)..marked.byte_offset(end);
        out.push(Segment::Text {
            text: &marked.text()[bytes.clone()],
            bytes,
            graphemes: start..end,
            active,
        });
    }
    out
}
