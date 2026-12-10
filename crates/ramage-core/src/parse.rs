//! Markup parser, a port of Yarn Spinner's `LineParser` (yarnspinner_runtime 0.10).
//!
//! Same input, same output: the `ramage-compat-tests` crate checks it against Yarn
//! Spinner itself. Deliberate differences, all on inputs Yarn gets wrong:
//! - `\\` is an escape for `\` (Yarn's compiler handles it before the markup parser);
//! - float fractions keep their leading zeros (`1.05` is not read as `1.5`);
//! - an integer too large for `u32` is an error, not a panic;
//! - `[nomarkup]` contents with non-ASCII characters are cut at the right place;
//! - no implicit `character` attribute: that is a dialogue concern, handled by Yarn.

use std::{collections::VecDeque, fmt};

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use crate::{Attribute, MarkedText, Properties, Value};

/// Property that asks to remove (or keep, with `false`) the whitespace after a tag.
pub const TRIM_WHITESPACE_PROPERTY: &str = "trimwhitespace";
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
    /// `trimwhitespace` is not a boolean.
    #[error("property `trimwhitespace` of [{name}] must be true or false, not a {found}")]
    TrimWhitespaceNotBool {
        /// Tag name.
        name: String,
        /// Type of the value found.
        found: &'static str,
    },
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

/// Parses a string with markup. See the crate documentation for the syntax.
pub fn parse(input: &str) -> Result<MarkedText, ParseError> {
    parse_with_warnings(input).map(|(marked, _)| marked)
}

/// Like [`parse`], and also reports accepted but suspicious markup (unclosed tags).
pub fn parse_with_warnings(input: &str) -> Result<(MarkedText, Vec<Warning>), ParseError> {
    Parser::new(input).run()
}

/// Like [`parse`], but never fails: on error, the whole input is returned as plain text, tags
/// included, so that a broken string stays readable in production.
pub fn parse_lenient(input: &str) -> MarkedText {
    parse(input).unwrap_or_else(|_| MarkedText::plain(input.nfc().collect::<String>()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TagType {
    Open,
    Close,
    SelfClosing,
    CloseAll,
}

#[derive(Debug, Clone)]
struct Marker {
    tag_type: TagType,
    name: Option<String>,
    properties: Properties,
    position: usize,
    source_position: usize,
}

impl Marker {
    /// The attribute of an opening (or self-closing) marker; `close` is the source position of
    /// the closing tag, if any.
    fn into_attribute(self, length: usize, close: Option<usize>) -> Attribute {
        Attribute {
            name: self.name.unwrap_or_default(),
            position: self.position,
            length,
            properties: self.properties,
            source_position: self.source_position,
            close_source_position: close,
        }
    }
}

type KindResult<T> = Result<T, ParseErrorKind>;

struct Parser {
    input: Vec<char>,
    cursor: usize,
}

impl Parser {
    fn new(input: &str) -> Self {
        Self {
            input: input.nfc().collect(),
            cursor: 0,
        }
    }

    fn run(mut self) -> Result<(MarkedText, Vec<Warning>), ParseError> {
        let mut text = String::new();
        let mut markers = Vec::new();
        // Last input character processed, escaped brackets excepted (as in Yarn).
        let mut last_character: Option<char> = None;

        while let Some(character) = self.next() {
            match character {
                '\\' => {
                    if let Some(next @ ('[' | ']' | '\\')) = self.peek() {
                        self.cursor += 1;
                        text.push(next);
                        continue;
                    }
                    text.push(character);
                }
                '[' => {
                    let source_position = self.cursor - 1;
                    let position = text.graphemes(true).count();
                    let error = |kind| ParseError {
                        kind,
                        source_position,
                    };
                    let mut marker = self
                        .parse_marker(position, source_position)
                        .map_err(error)?;

                    let is_nomarkup = marker.name.as_deref() == Some(NOMARKUP_TAG);
                    if is_nomarkup && marker.tag_type == TagType::Open {
                        let contents = self.raw_text_up_to_close().map_err(error)?;
                        text.push_str(&contents);
                        marker
                            .properties
                            .insert(CONTENTS_PROPERTY.to_owned(), Value::String(contents));
                    }

                    // A tag preceded by whitespace removes the whitespace that follows it:
                    // by default for self-closing tags, on request (`trimwhitespace=true`)
                    // for the others. Like Yarn, the start of the text does not count as
                    // whitespace.
                    let preceded_by_whitespace = last_character.is_some_and(char::is_whitespace);
                    let mut trim = false;
                    if preceded_by_whitespace {
                        trim = marker.tag_type == TagType::SelfClosing && !is_nomarkup;
                        if let Some(value) = marker.properties.get(TRIM_WHITESPACE_PROPERTY) {
                            trim = value.as_bool().ok_or_else(|| {
                                error(ParseErrorKind::TrimWhitespaceNotBool {
                                    name: marker.name.clone().unwrap_or_default(),
                                    found: value.type_name(),
                                })
                            })?;
                        }
                    }
                    if trim && self.peek().is_some_and(char::is_whitespace) {
                        self.cursor += 1;
                    }
                    markers.push(marker);
                }
                _ => text.push(character),
            }
            last_character = Some(character);
        }

        let (attributes, warnings) = build_attributes(markers)?;
        Ok((MarkedText::new(text, attributes), warnings))
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.cursor).copied()
    }

    fn next(&mut self) -> Option<char> {
        let character = self.peek();
        if character.is_some() {
            self.cursor += 1;
        }
        character
    }

    /// Skips whitespace. Like Yarn, reaching the end of the text here is an error: this is
    /// only called inside a tag.
    fn skip_whitespace(&mut self) -> KindResult<()> {
        loop {
            match self.peek() {
                None => return Err(ParseErrorKind::UnexpectedEnd),
                Some(c) if c.is_whitespace() => self.cursor += 1,
                Some(_) => return Ok(()),
            }
        }
    }

    fn peek_is(&mut self, expected: char) -> KindResult<bool> {
        self.skip_whitespace()?;
        Ok(self.peek() == Some(expected))
    }

    fn expect(&mut self, expected: char) -> KindResult<()> {
        self.skip_whitespace()?;
        match self.next() {
            None => Err(ParseErrorKind::UnexpectedEnd),
            Some(found) if found != expected => {
                Err(ParseErrorKind::UnexpectedCharacter { expected, found })
            }
            Some(_) => Ok(()),
        }
    }

    /// Parses the inside of a tag, after its `[`.
    fn parse_marker(&mut self, position: usize, source_position: usize) -> KindResult<Marker> {
        let marker = |tag_type, name, properties| Marker {
            tag_type,
            name,
            properties,
            position,
            source_position,
        };

        if self.peek_is('/')? {
            self.expect('/')?;
            if self.peek_is(']')? {
                self.expect(']')?;
                return Ok(marker(TagType::CloseAll, None, Properties::new()));
            }
            let name = self.parse_identifier()?;
            self.expect(']')?;
            return Ok(marker(TagType::Close, Some(name), Properties::new()));
        }

        let name = self.parse_identifier()?;
        let mut properties = Properties::new();
        if self.peek_is('=')? {
            self.expect('=')?;
            let value = self.parse_value()?;
            properties.insert(name.clone(), value);
        }
        loop {
            self.skip_whitespace()?;
            match self.peek() {
                Some(']') => {
                    self.cursor += 1;
                    return Ok(marker(TagType::Open, Some(name), properties));
                }
                Some('/') => {
                    self.cursor += 1;
                    self.expect(']')?;
                    return Ok(marker(TagType::SelfClosing, Some(name), properties));
                }
                _ => {
                    let property = self.parse_identifier()?;
                    self.expect('=')?;
                    let value = self.parse_value()?;
                    properties.insert(property, value);
                }
            }
        }
    }

    /// Letters, digits and `_` (Unicode alphanumerics included).
    fn parse_identifier(&mut self) -> KindResult<String> {
        self.skip_whitespace()?;
        let mut identifier = String::new();
        match self.next() {
            None => return Err(ParseErrorKind::UnexpectedEnd),
            Some(c) if c.is_alphanumeric() || c == '_' => identifier.push(c),
            Some(c) => return Err(ParseErrorKind::NoIdentifier(c)),
        }
        while let Some(c) = self.peek().filter(|c| c.is_alphanumeric() || *c == '_') {
            identifier.push(c);
            self.cursor += 1;
        }
        Ok(identifier)
    }

    fn parse_value(&mut self) -> KindResult<Value> {
        self.skip_whitespace()?;
        if self.peek().is_some_and(|c| c.is_ascii_digit()) {
            let integer = self.parse_digits()?;
            if !self.peek_is('.')? {
                return integer
                    .parse()
                    .map(Value::Integer)
                    .map_err(|_| ParseErrorKind::NumberTooLarge(integer));
            }
            self.expect('.')?;
            let fraction = self.parse_digits()?;
            if fraction.is_empty() {
                return Err(ParseErrorKind::MissingFraction);
            }
            let float = format!("{integer}.{fraction}");
            return float
                .parse()
                .map(Value::Float)
                .map_err(|_| ParseErrorKind::NumberTooLarge(float));
        }
        if self.peek_is('"')? {
            return self.parse_string().map(Value::String);
        }
        let word = self.parse_identifier()?;
        Ok(match word.as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => Value::String(word),
        })
    }

    fn parse_digits(&mut self) -> KindResult<String> {
        self.skip_whitespace()?;
        let mut digits = String::new();
        loop {
            match self.peek() {
                None => return Err(ParseErrorKind::UnexpectedEnd),
                Some(c) if c.is_ascii_digit() => {
                    digits.push(c);
                    self.cursor += 1;
                }
                Some(_) => return Ok(digits),
            }
        }
    }

    /// A double-quoted string, where `\"` and `\\` are the only escapes.
    fn parse_string(&mut self) -> KindResult<String> {
        self.expect('"')?;
        let mut string = String::new();
        loop {
            match self.next() {
                None => return Err(ParseErrorKind::UnexpectedEnd),
                Some('"') => return Ok(string),
                Some('\\') => match self.next() {
                    None => return Err(ParseErrorKind::UnexpectedEnd),
                    Some(c @ ('"' | '\\')) => string.push(c),
                    Some(c) => return Err(ParseErrorKind::InvalidEscape(c)),
                },
                Some(c) => string.push(c),
            }
        }
    }

    /// For `[nomarkup]`: the raw text up to `[/nomarkup]` or `[/]` (whitespace allowed inside
    /// the closing tag), which is left unread so that it is parsed as a normal closing tag.
    fn raw_text_up_to_close(&mut self) -> KindResult<String> {
        let start = self.cursor;
        let end = (start..self.input.len())
            .find(|&i| self.closes_nomarkup_at(i))
            .ok_or_else(|| ParseErrorKind::UnterminatedNoMarkup(NOMARKUP_TAG.to_owned()))?;
        self.cursor = end;
        Ok(self.input[start..end].iter().collect())
    }

    /// Whether `[ / nomarkup ]` or `[ / ]` starts at `index`.
    fn closes_nomarkup_at(&self, index: usize) -> bool {
        let input = &self.input;
        let skip_ws = |mut i: usize| {
            while input.get(i).is_some_and(|c| c.is_whitespace()) {
                i += 1;
            }
            i
        };
        if input.get(index) != Some(&'[') {
            return false;
        }
        let mut i = skip_ws(index + 1);
        if input.get(i) != Some(&'/') {
            return false;
        }
        i = skip_ws(i + 1);
        let name: Vec<char> = NOMARKUP_TAG.chars().collect();
        if input.get(i..i + name.len()) == Some(&name[..]) {
            i = skip_ws(i + name.len());
        }
        input.get(i) == Some(&']')
    }
}

/// Pairs opening and closing tags, like Yarn: a closing tag closes the most recent open tag
/// of the same name, `[/]` closes all open tags, and tags left open produce no attribute.
fn build_attributes(markers: Vec<Marker>) -> Result<(Vec<Attribute>, Vec<Warning>), ParseError> {
    let mut open: VecDeque<Marker> = VecDeque::new();
    let mut attributes = Vec::with_capacity(markers.len());
    for marker in markers {
        match marker.tag_type {
            TagType::Open => open.push_front(marker),
            TagType::Close => {
                let index = open
                    .iter()
                    .position(|o| o.name == marker.name)
                    .ok_or_else(|| ParseError {
                        kind: ParseErrorKind::UnmatchedClose(
                            marker.name.clone().unwrap_or_default(),
                        ),
                        source_position: marker.source_position,
                    })?;
                let opening = open.remove(index).expect("index found above");
                let length = marker.position - opening.position;
                attributes.push(opening.into_attribute(length, Some(marker.source_position)));
            }
            TagType::SelfClosing => attributes.push(marker.into_attribute(0, None)),
            TagType::CloseAll => {
                for opening in open.drain(..) {
                    let length = marker.position - opening.position;
                    attributes.push(opening.into_attribute(length, Some(marker.source_position)));
                }
            }
        }
    }
    attributes.sort_by_key(|a| a.source_position);
    let mut warnings: Vec<Warning> = open
        .into_iter()
        .map(|m| Warning::UnclosedTag {
            name: m.name.unwrap_or_default(),
            source_position: m.source_position,
        })
        .collect();
    warnings.sort_by_key(
        |Warning::UnclosedTag {
             source_position, ..
         }| *source_position,
    );
    Ok((attributes, warnings))
}
