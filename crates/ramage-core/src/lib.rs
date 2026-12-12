//! Bevy-free core of [`ramage-bevy`](https://crates.io/crates/ramage-bevy).
//!
//! - [`parse`] turns a string with BBCode-like markup into a [`MarkedText`]: the plain text
//!   plus a list of possibly overlapping [`Attribute`] ranges. The syntax is the one of the
//!   [Yarn Spinner](https://yarnspinner.dev) markup parser, and so is the output, with a few
//!   deliberate differences: notably, the text is kept as written, where Yarn removes the
//!   whitespace after a self-closing tag that follows whitespace.
//! - [`MarkedText::segments`] cuts the text at attribute boundaries, ready to be turned into
//!   styled text spans.
//! - [`interpolate`] fills `{name}` placeholders with arguments, for string tables and
//!   literal texts.
//! - [`escape`] protects untrusted values (player names, ...) before they are inserted in a
//!   string that will be parsed.
//! - [`TextResolver`] is the single point of contact with localization crates.
//! - [`source_location`] turns a tag's position, as the parser gives it, into a line and a
//!   column.
//! - With the `assets` feature: the JSONC asset formats ([`assets`]), their validation
//!   ([`validate`]), and simple string tables with their resolver ([`strings`]), for
//!   applications that do not use Fluent.
//!
//! ```
//! let marked = ramage_core::parse("The [b]iron[/b] price rises [icon=iron/]").unwrap();
//! assert_eq!(marked.text(), "The iron price rises ");
//! let bold = &marked.attributes()[0];
//! assert_eq!((bold.name.as_str(), bold.position, bold.length), ("b", 4, 4));
//! ```
//!
//! # Markup
//!
//! Tags are written in square brackets, as in Yarn Spinner (curly braces are left to
//! localization engines such as Fluent):
//!
//! | Form | Example | Gives |
//! | --- | --- | --- |
//! | Open / close | `[b]bold[/b]` | An attribute `b` covering `bold` |
//! | Main value | `[term=iron_price]iron[/term]` | The value, stored under the tag name: [`Attribute::value`] |
//! | Properties | `[shake amp=3 speed=2.5]…[/shake]` | Typed [`Value`]s: [`Attribute::property`] |
//! | Self-closing | `[icon=gold/]` | An attribute of length 0, a point of the text ([`Attribute::is_point`]) |
//! | Close all | `[/]` | Closes every open tag |
//! | Escapes | `\[`, `\]`, `\\` | The characters themselves |
//! | Raw text | `[nomarkup][b][/nomarkup]` | `[b]` shown as written; the attribute keeps it in [`CONTENTS_PROPERTY`] |
//!
//! - **Names** of tags and properties, and bare values, are made of letters, digits and `_`
//!   (Unicode letters included). Quote anything else: `[term="iron-price"]`. Inside quotes,
//!   `\"` and `\\` are the only escapes.
//! - **Values** are integers (`3`), floats (`2.5`), `true` / `false`, or strings (bare words or
//!   quoted). There are no negative numbers, as in Yarn Spinner: `[shake amp=-3]` is an error;
//!   write `amp="-3"` and convert it where it is used.
//! - **Whitespace** is allowed inside a tag (`[ b ]`, `[shake amp = 3]`). Around a tag, the text
//!   is kept as written: `[icon=iron/] iron` has a space between the icon and the word.
//! - **Nesting**: tags may nest and overlap (`[b]a [i]b[/b] c[/i]`). A closing tag closes the
//!   most recent open tag of its name. A tag never closed produces no attribute:
//!   [`parse_with_warnings`] reports it as a [`Warning`].
//! - **Positions** ([`Attribute::position`], [`Attribute::length`]) count grapheme clusters
//!   of the plain text, what a reader sees as one character: `👍🏽` counts for one. The input is
//!   normalized to NFC first. [`Attribute::source_position`] points at the tag in the input;
//!   [`source_location`] turns it into a line and a column.
//! - **Errors**: a malformed tag, a closing tag without an opening one, or an unclosed
//!   `[nomarkup]` is a [`ParseError`]. [`parse_lenient`] never fails: it shows the input as
//!   plain text instead, so that a broken string stays readable in production.
//!
//! The syntax and the output match Yarn Spinner's markup parser, and the
//! `ramage-compat-tests` crate checks them against Yarn Spinner itself. They differ on purpose
//! in a few points:
//!
//! - the text is kept as written: Yarn removes the whitespace after a self-closing tag that
//!   follows whitespace (unless it has `trimwhitespace=false`);
//! - `\\` is an escape for `\` (Yarn's compiler handles it before its markup parser);
//! - float fractions keep their leading zeros (`1.05` is not read as `1.5`);
//! - an integer too large for `u32` is an error, not a panic;
//! - `[nomarkup]` contents with non-ASCII characters are cut at the right place;
//! - there is no implicit `character` attribute: that is a dialogue concern, handled by Yarn.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.svg",
    html_favicon_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.png"
)]

mod escape;
mod interpolate;
mod marked;
mod parse;
mod position;
mod resolver;
mod segments;
mod value;

#[cfg(feature = "assets")]
pub mod assets;
#[cfg(feature = "assets")]
pub mod strings;
#[cfg(feature = "assets")]
pub mod validate;

pub use escape::escape;
pub use interpolate::{interpolate, placeholders};
pub use marked::{Attribute, MarkedText};
pub use parse::{
    CONTENTS_PROPERTY, NOMARKUP_TAG, ParseError, ParseErrorKind, Warning, parse, parse_lenient,
    parse_with_warnings,
};
pub use position::{SourcePosition, source_location};
pub use resolver::{ArgValue, Args, NullResolver, TextResolver};
pub use segments::Segment;
pub use value::{Properties, Value};
