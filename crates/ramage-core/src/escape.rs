use std::borrow::Cow;

/// Escapes a string so that the parser shows it verbatim: `[`, `]` and `\` get a leading `\`.
///
/// Use it on every untrusted value inserted into a string that will be parsed (a player name
/// in a localized message, for instance), so that it cannot inject tags.
///
/// ```
/// use ramage_core::{escape, parse};
///
/// let name = "Bob [b]the bold[/b]";
/// let marked = parse(&format!("Hello {}!", escape(name))).unwrap();
/// assert_eq!(marked.text(), "Hello Bob [b]the bold[/b]!");
/// assert!(marked.attributes().is_empty());
/// ```
#[must_use]
pub fn escape(text: &str) -> Cow<'_, str> {
    if !text.contains(['[', ']', '\\']) {
        return Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if matches!(c, '[' | ']' | '\\') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    Cow::Owned(escaped)
}
