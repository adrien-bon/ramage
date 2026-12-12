//! Markup parser. The syntax is described in the [crate documentation](crate#markup).

use std::fmt;

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use crate::{Attribute, MarkedText, Properties, Value};

/// Tag whose contents are kept verbatim: `[nomarkup][b][/nomarkup]` shows `[b]`.
pub const NOMARKUP_TAG: &str = "nomarkup";
/// Property of a `nomarkup` attribute holding its raw contents.
pub const CONTENTS_PROPERTY: &str = "contents";

/// Why a string could not be parsed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// The text ended inside a tag.
    #[error("unexpected end of text inside a tag")]
    UnexpectedEnd,
    /// A specific character was expected.
    #[error("expected `{expected}`, found `{found}`")]
    UnexpectedCharacter {
        /// The expected character.
        expected: char,
        /// The character found.
        found: char,
    },
    /// A tag or property name was expected (letters, digits, `_`).
    #[error("expected a tag or property name, found `{0}`")]
    NoIdentifier(char),
    /// A number had no digits after its decimal point.
    #[error("expected digits after the decimal point")]
    MissingFraction,
    /// An integer does not fit in 32 bits.
    #[error("number `{0}` is too large")]
    NumberTooLarge(String),
    /// Only `\"` and `\\` are allowed in a quoted string.
    #[error("invalid escape sequence `\\{0}` in a quoted string")]
    InvalidEscape(char),
    /// A closing tag has no matching opening tag.
    #[error("closing tag [/{0}] has no matching opening tag")]
    UnmatchedClose(String),
    /// A `[nomarkup]` tag is never closed.
    #[error("[{0}] is never closed")]
    UnterminatedNoMarkup(String),
}

/// A parse error, with the position of the tag where it happened.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub struct ParseError {
    /// What went wrong.
    pub kind: ParseErrorKind,
    /// Index, in characters of the NFC-normalized input, of the `[` of the faulty tag.
    /// [`source_location`](crate::source_location) gives its line and column.
    pub source_position: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (tag at character {})",
            self.kind, self.source_position
        )
    }
}

/// Something the parser accepts, like Yarn does, but that is probably a mistake.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// An opening tag never closed: it produces no attribute.
    UnclosedTag {
        /// Tag name.
        name: String,
        /// Index, in characters of the NFC-normalized input, of its `[`.
        source_position: usize,
    },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::UnclosedTag {
                name,
                source_position,
            } => write!(
                f,
                "[{name}] is never closed (tag at character {source_position})"
            ),
        }
    }
}

/// Parses a string with markup. See the [crate documentation](crate#markup) for the syntax.
///
/// # Errors
///
/// A [`ParseError`] when a tag is malformed (an unexpected character, a missing name, an invalid
/// number or escape), when a closing tag has no matching opening tag, or when a `[nomarkup]` is
/// never closed. An opening tag that is never closed is not an error: it produces no attribute
/// (see [`parse_with_warnings`]).
pub fn parse(input: &str) -> Result<MarkedText, ParseError> {
    parse_with_warnings(input).map(|(marked, _)| marked)
}

/// Like [`parse`], and also reports accepted but suspicious markup (unclosed tags).
///
/// ```
/// use ramage_core::{Warning, parse_with_warnings};
///
/// let (marked, warnings) = parse_with_warnings("[b]bold, never closed").unwrap();
/// assert!(marked.attributes().is_empty());
/// assert!(matches!(&warnings[..], [Warning::UnclosedTag { name, .. }] if name == "b"));
/// ```
///
/// # Errors
///
/// The same as [`parse`].
pub fn parse_with_warnings(input: &str) -> Result<(MarkedText, Vec<Warning>), ParseError> {
    let source: String = input.nfc().collect();
    let (text, tags) = read(&source)?;
    let positions = grapheme_positions(&text, tags.iter().map(|tag| tag.offset));
    let (attributes, warnings) = pair(tags, &positions)?;
    Ok((MarkedText::new(text, attributes), warnings))
}

/// Like [`parse`], but never fails: on error, the whole input is returned as plain text, tags
/// included, so that a broken string stays readable in production.
#[must_use]
pub fn parse_lenient(input: &str) -> MarkedText {
    parse(input).unwrap_or_else(|_| MarkedText::plain(input.nfc().collect::<String>()))
}

/// A tag as read, before pairing.
#[derive(Debug)]
struct Tag {
    kind: TagKind,
    /// Byte offset in the plain text where the tag sits.
    offset: usize,
    /// Character index of its `[` in the NFC input.
    source_position: usize,
}

/// The four forms of a tag.
#[derive(Debug)]
enum TagKind {
    /// `[name ...]`.
    Open {
        name: String,
        properties: Properties,
    },
    /// `[name .../]`.
    SelfClosing {
        name: String,
        properties: Properties,
    },
    /// `[/name]`.
    Close(String),
    /// `[/]`.
    CloseAll,
}

/// A cursor over a string, keeping both the byte offset and the character index.
#[derive(Debug, Clone)]
struct Cursor<'a> {
    source: &'a str,
    /// Byte offset of the next character.
    byte: usize,
    /// Character index of the next character.
    char: usize,
}

impl<'a> Cursor<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            byte: 0,
            char: 0,
        }
    }

    /// The rest of the input.
    fn rest(&self) -> &'a str {
        &self.source[self.byte..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Consumes and returns the next character.
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.byte += c.len_utf8();
        self.char += 1;
        Some(c)
    }

    /// Consumes the next character if it satisfies `accept`.
    fn bump_if(&mut self, accept: impl FnOnce(char) -> bool) -> Option<char> {
        self.peek().filter(|&c| accept(c))?;
        self.bump()
    }

    /// Consumes the next `bytes` bytes (a whole number of characters), returning them.
    fn take(&mut self, bytes: usize) -> &'a str {
        let taken = &self.rest()[..bytes];
        self.byte += bytes;
        self.char += taken.chars().count();
        taken
    }

    fn skip_whitespace(&mut self) {
        while self.bump_if(char::is_whitespace).is_some() {}
    }

    /// Skips whitespace, then returns the next character without consuming it.
    fn peek_token(&mut self) -> Result<char, ParseErrorKind> {
        self.skip_whitespace();
        self.peek().ok_or(ParseErrorKind::UnexpectedEnd)
    }

    /// Skips whitespace, then consumes `expected`.
    fn expect(&mut self, expected: char) -> Result<(), ParseErrorKind> {
        match self.peek_token()? {
            found if found == expected => {
                self.bump();
                Ok(())
            }
            found => Err(ParseErrorKind::UnexpectedCharacter { expected, found }),
        }
    }

    /// Reads a name (letters, digits, `_`), after skipping whitespace.
    fn name(&mut self) -> Result<&'a str, ParseErrorKind> {
        let first = self.peek_token()?;
        if !is_name_char(first) {
            return Err(ParseErrorKind::NoIdentifier(first));
        }
        let len = self
            .rest()
            .find(|c| !is_name_char(c))
            .unwrap_or(self.rest().len());
        Ok(self.take(len))
    }

    /// Reads ASCII digits, possibly none.
    fn digits(&mut self) -> &'a str {
        let len = self
            .rest()
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(self.rest().len());
        self.take(len)
    }
}

/// Whether `c` may appear in a tag or property name.
fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Reads the NFC input: the plain text, and the tags in input order.
fn read(source: &str) -> Result<(String, Vec<Tag>), ParseError> {
    let mut cursor = Cursor::new(source);
    let mut text = String::with_capacity(source.len());
    let mut tags = Vec::new();
    loop {
        // Plain text up to the next tag or escape, copied in one go.
        let run = cursor
            .rest()
            .find(['[', '\\'])
            .unwrap_or(cursor.rest().len());
        text.push_str(cursor.take(run));
        let Some(c) = cursor.bump() else { break };
        match c {
            '\\' => match cursor.bump_if(|next| matches!(next, '[' | ']' | '\\')) {
                Some(escaped) => text.push(escaped),
                None => text.push('\\'),
            },
            '[' => {
                let source_position = cursor.char - 1;
                let error = |kind| ParseError {
                    kind,
                    source_position,
                };
                let mut kind = read_tag(&mut cursor).map_err(error)?;
                let offset = text.len();
                if let TagKind::Open { name, properties } = &mut kind
                    && name == NOMARKUP_TAG
                {
                    let len = find_nomarkup_end(cursor.rest())
                        .ok_or_else(|| error(ParseErrorKind::UnterminatedNoMarkup(name.clone())))?;
                    let raw = cursor.take(len);
                    text.push_str(raw);
                    properties.insert(CONTENTS_PROPERTY.to_owned(), Value::String(raw.to_owned()));
                }
                tags.push(Tag {
                    kind,
                    offset,
                    source_position,
                });
            }
            c => text.push(c),
        }
    }
    Ok((text, tags))
}

/// Reads a tag, the cursor being right after its `[`.
fn read_tag(cursor: &mut Cursor<'_>) -> Result<TagKind, ParseErrorKind> {
    if cursor.peek_token()? == '/' {
        cursor.bump();
        if cursor.peek_token()? == ']' {
            cursor.bump();
            return Ok(TagKind::CloseAll);
        }
        let name = cursor.name()?.to_owned();
        cursor.expect(']')?;
        return Ok(TagKind::Close(name));
    }
    let name = cursor.name()?.to_owned();
    let mut properties = Properties::new();
    if cursor.peek_token()? == '=' {
        cursor.bump();
        properties.insert(name.clone(), read_value(cursor)?);
    }
    loop {
        match cursor.peek_token()? {
            ']' => {
                cursor.bump();
                return Ok(TagKind::Open { name, properties });
            }
            '/' => {
                cursor.bump();
                cursor.expect(']')?;
                return Ok(TagKind::SelfClosing { name, properties });
            }
            _ => {
                let key = cursor.name()?.to_owned();
                cursor.expect('=')?;
                properties.insert(key, read_value(cursor)?);
            }
        }
    }
}

/// Reads a property value: a number, a quoted string or a bare word.
fn read_value(cursor: &mut Cursor<'_>) -> Result<Value, ParseErrorKind> {
    match cursor.peek_token()? {
        c if c.is_ascii_digit() => read_number(cursor),
        '"' => {
            cursor.bump();
            read_quoted(cursor).map(Value::String)
        }
        _ => Ok(match cursor.name()? {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            word => Value::String(word.to_owned()),
        }),
    }
}

/// Reads an integer or a float, the cursor being on its first digit.
fn read_number(cursor: &mut Cursor<'_>) -> Result<Value, ParseErrorKind> {
    let integer = cursor.digits();
    if cursor.peek_token()? != '.' {
        return integer
            .parse()
            .map(Value::Integer)
            .map_err(|_| ParseErrorKind::NumberTooLarge(integer.to_owned()));
    }
    cursor.bump();
    cursor.skip_whitespace();
    let fraction = cursor.digits();
    if fraction.is_empty() {
        // Reaching the end here is still an end inside the tag.
        cursor.peek().ok_or(ParseErrorKind::UnexpectedEnd)?;
        return Err(ParseErrorKind::MissingFraction);
    }
    let float = format!("{integer}.{fraction}");
    float
        .parse()
        .map(Value::Float)
        .map_err(|_| ParseErrorKind::NumberTooLarge(float))
}

/// Reads a quoted string, the cursor being right after its opening `"`.
fn read_quoted(cursor: &mut Cursor<'_>) -> Result<String, ParseErrorKind> {
    let mut value = String::new();
    loop {
        match cursor.bump().ok_or(ParseErrorKind::UnexpectedEnd)? {
            '"' => return Ok(value),
            '\\' => match cursor.bump().ok_or(ParseErrorKind::UnexpectedEnd)? {
                c @ ('"' | '\\') => value.push(c),
                c => return Err(ParseErrorKind::InvalidEscape(c)),
            },
            c => value.push(c),
        }
    }
}

/// Byte length of the raw contents of a `[nomarkup]`: up to the first `[/nomarkup]` or `[/]`,
/// whitespace allowed inside. `None` if there is none.
///
/// Linear: a candidate is only rejected after reading whitespace, `/` and a name, none of
/// which contains the next candidate `[`.
fn find_nomarkup_end(raw: &str) -> Option<usize> {
    raw.match_indices('[')
        .map(|(start, _)| start)
        .find(|&start| closes_nomarkup(&raw[start + 1..]))
}

/// Whether `after` (the text after a `[`) starts with the rest of a `[/nomarkup]` or `[/]`.
fn closes_nomarkup(after: &str) -> bool {
    let mut cursor = Cursor::new(after);
    if cursor.expect('/').is_err() {
        return false;
    }
    if cursor.peek_token() == Ok(']') {
        return true;
    }
    cursor.name() == Ok(NOMARKUP_TAG) && cursor.expect(']').is_ok()
}

/// Grapheme position of each byte offset (nondecreasing) of `text`: the number of graphemes
/// that start before it.
fn grapheme_positions(text: &str, offsets: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut starts = text
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .peekable();
    let mut count = 0;
    offsets
        .map(|offset| {
            while starts.next_if(|&start| start < offset).is_some() {
                count += 1;
            }
            count
        })
        .collect()
}

/// Pairs opening and closing tags into attributes, sorted by opening tag, and warns about the
/// tags left open.
fn pair(tags: Vec<Tag>, positions: &[usize]) -> Result<(Vec<Attribute>, Vec<Warning>), ParseError> {
    // One slot per opening or self-closing tag, in input order; `true` while still open.
    let mut slots: Vec<(Attribute, bool)> = Vec::new();
    // Slots of the tags still open, oldest first.
    let mut open: Vec<usize> = Vec::new();
    let close = |slot: &mut (Attribute, bool), position: usize, source_position: usize| {
        slot.0.length = position - slot.0.position;
        slot.0.close_source_position = Some(source_position);
        slot.1 = false;
    };
    for (tag, &position) in tags.into_iter().zip(positions) {
        let attribute = |name: String, properties| Attribute {
            name,
            position,
            length: 0,
            properties,
            source_position: tag.source_position,
            close_source_position: None,
        };
        match tag.kind {
            TagKind::Open { name, properties } => {
                open.push(slots.len());
                slots.push((attribute(name, properties), true));
            }
            TagKind::SelfClosing { name, properties } => {
                slots.push((attribute(name, properties), false));
            }
            TagKind::Close(name) => {
                let Some(at) = open.iter().rposition(|&i| slots[i].0.name == name) else {
                    return Err(ParseError {
                        kind: ParseErrorKind::UnmatchedClose(name),
                        source_position: tag.source_position,
                    });
                };
                let index = open.remove(at);
                close(&mut slots[index], position, tag.source_position);
            }
            TagKind::CloseAll => {
                for index in open.drain(..) {
                    close(&mut slots[index], position, tag.source_position);
                }
            }
        }
    }
    let mut attributes = Vec::with_capacity(slots.len());
    let mut warnings = Vec::new();
    for (attribute, still_open) in slots {
        if still_open {
            warnings.push(Warning::UnclosedTag {
                name: attribute.name,
                source_position: attribute.source_position,
            });
        } else {
            attributes.push(attribute);
        }
    }
    Ok((attributes, warnings))
}
