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

#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo.svg"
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
