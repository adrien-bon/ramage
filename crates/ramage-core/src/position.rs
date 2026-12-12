//! Line and column of a [`source_position`](crate::Attribute::source_position).

use unicode_normalization::UnicodeNormalization;

/// Where a tag is in the text that was parsed: see [`source_location`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourcePosition {
    /// Line, from 1.
    pub line: usize,
    /// Column, from 1, in characters (`char`).
    pub column: usize,
    /// Byte offset in the NFC-normalized text (equal to the offset in the input when the input
    /// is already NFC, the usual case).
    pub byte: usize,
}

/// The line and column of a source position given by the parser: the
/// [`source_position`](crate::Attribute::source_position) of an attribute, or of a
/// [`ParseError`](crate::ParseError) or a [`Warning`](crate::Warning).
///
/// Those positions count characters of the NFC-normalized input, which suits no editor: this
/// turns one into a line and a column (both from 1) to show to a person, and a byte offset to
/// slice the text with. `input` is the string given to the parser. A position past the end
/// gives the end of the text.
///
/// ```
/// use ramage_core::{parse, source_location};
///
/// let input = "Héllo\nthe [b]iron[/b]";
/// let marked = parse(input).unwrap();
/// let at = source_location(input, marked.attributes()[0].source_position);
/// assert_eq!((at.line, at.column), (2, 5));
/// assert_eq!(&input[at.byte..at.byte + 3], "[b]");
/// ```
#[must_use]
pub fn source_location(input: &str, source_position: usize) -> SourcePosition {
    let mut at = SourcePosition {
        line: 1,
        column: 1,
        byte: 0,
    };
    for c in input.nfc().take(source_position) {
        at.byte += c.len_utf8();
        if c == '\n' {
            at.line += 1;
            at.column = 1;
        } else {
            at.column += 1;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn errors_and_attributes_have_a_line_and_column() {
        let error = parse("one\ntwo [b x]").unwrap_err();
        let at = source_location("one\ntwo [b x]", error.source_position);
        assert_eq!((at.line, at.column, at.byte), (2, 5, 8));
        // Past the end: the end of the text.
        let end = source_location("ab", 10);
        assert_eq!((end.line, end.column, end.byte), (1, 3, 2));
        // A decomposed `é` (e + combining accent) is one character once normalized.
        let input = "e\u{301}[b]x[/b]";
        let marked = parse(input).unwrap();
        let at = source_location(input, marked.attributes()[0].source_position);
        assert_eq!((at.line, at.column, at.byte), (1, 2, 2));
    }
}
