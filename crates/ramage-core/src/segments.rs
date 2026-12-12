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
    let index_of = |position: usize| {
        boundaries
            .binary_search(&position.min(len))
            .expect("every attribute bound is a boundary")
    };

    // A range covers the runs between the boundary of its start and the boundary of its end:
    // it enters the active set at the first, leaves it at the second. Points are grouped by
    // boundary.
    let mut enter: Vec<Vec<usize>> = vec![Vec::new(); boundaries.len()];
    let mut leave: Vec<Vec<usize>> = vec![Vec::new(); boundaries.len()];
    let mut points: Vec<Vec<usize>> = vec![Vec::new(); boundaries.len()];
    for (index, attribute) in attributes.iter().enumerate() {
        if attribute.is_point() {
            points[index_of(attribute.position)].push(index);
        } else {
            enter[index_of(attribute.position)].push(index);
            leave[index_of(attribute.end())].push(index);
        }
    }

    let mut out = Vec::new();
    // Indices of the ranges covering the current run, in attribute order.
    let mut active: Vec<usize> = Vec::new();
    for (i, &start) in boundaries.iter().enumerate() {
        out.extend(points[i].iter().map(|&attribute| {
            let point = &attributes[attribute];
            Segment::Point {
                position: start,
                attribute,
                active: attributes
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| a.encloses(point))
                    .map(|(index, _)| index)
                    .collect(),
            }
        }));
        active.retain(|index| !leave[i].contains(index));
        for &index in &enter[i] {
            let at = active.partition_point(|&a| a < index);
            active.insert(at, index);
        }
        let Some(&end) = boundaries.get(i + 1) else {
            break;
        };
        let bytes = marked.byte_offset(start)..marked.byte_offset(end);
        out.push(Segment::Text {
            text: &marked.text()[bytes.clone()],
            bytes,
            graphemes: start..end,
            active: active.clone(),
        });
    }
    out
}
