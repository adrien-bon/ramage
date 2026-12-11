//! ramage-core must parse every line like Yarn Spinner, except the documented differences.
//!
//! Lines are written as they would appear in a `.yarn` file. They avoid what the Yarn
//! language itself interprets before the markup parser: `#` (line tags), `{ }`
//! (expressions), `//` (comments), leading and trailing whitespace.

use ramage_compat_tests::{Outcome, ramage, yarn};

/// Lines both parsers must agree on.
const CASES: &[&str] = &[
    // Plain text and simple tags.
    "Hello, world!",
    "The [b]iron[/b] price",
    "[b]bold[/b]",
    "[b][gold]+18 %[/gold][/b]",
    // Values and properties.
    "[term=iron_price]iron[/term]",
    "[shake amp=3 speed=2.5 on=true mood=happy]x[/shake]",
    r#"[term="iron price"]iron[/term]"#,
    "[p=0/]x",
    "[p=4294967295/]x",
    "[p=12.5/]x",
    "[p=true/]x [q=false/]y",
    "[ b ]x[ / b ] [ term = iron  amp = 2 ]y[ / ]",
    "[été]x[/été]",
    "[a_1]x[/a_1]",
    // Nesting, overlapping, same names, close-all.
    "[b]a [i]b[/b] c[/i] end",
    "[b]a[b]b[/b]c[/b]",
    "[b][i]all[/] done",
    "[a]1[b]2[c]3[/b]4[/]5",
    // Self-closing tags (where Yarn removes no whitespace).
    "Iron[icon=iron/] rises",
    "rises[icon=iron/] by",
    "[icon=iron/] rises",
    "a [x/][y/] b",
    "rises [icon=iron trimwhitespace=false/] by",
    "a[b trimwhitespace=true] x[/b]",
    "a [/] b",
    "pause[pause=0.5/] here",
    // Escapes.
    r"\[not a tag\]",
    r"back\\slash",
    "a ] b",
    // nomarkup.
    "[nomarkup][b]raw[/b][/nomarkup] after",
    "[nomarkup/]x",
    // Graphemes and normalization.
    "👍🏽 [b]x[/b]",
    "e\u{301}[b]x[/b]",
    "Thumbs 👍🏽 then [b]bold[/b] and é.",
    // A `Name:` prefix (Yarn's character attribute is ignored in the comparison).
    "Merchant: The [term=iron_price]iron[/term] rises[icon=iron/] since the war.",
    // Unclosed tags are dropped by both.
    "a [b]bold [i]x[/i]",
    "[b]x",
    // Errors: both must reject.
    "x[/b]",
    "ok [b] [/i]",
    "[b",
    "[b=]x",
    "[]",
    "[b/x]",
    r#"[b x="\n"/]"#,
    "[term=iron-price]x[/term]",
    "[p=-1/]x",
    "[nomarkup]x",
    "[[",
];

/// Why lines with whitespace after a self-closing tag differ.
const TRIMMING: &str = "ramage keeps the text as written; Yarn removes the whitespace after a \
     self-closing tag that follows whitespace, and honors `trimwhitespace`";

/// Lines where ramage deliberately differs from Yarn Spinner, with the reason. The test
/// fails if one of them starts to agree: the list must then be updated.
const KNOWN_DIFFERENCES: &[(&str, &str)] = &[
    ("rises [icon=iron/] by", TRIMMING),
    ("a [x/]  b", TRIMMING),
    ("a [b trimwhitespace=true] x[/b]", TRIMMING),
    ("a [x trimwhitespace=1/] b", TRIMMING),
    (
        "[p=1.05/]x",
        "Yarn reads the fraction as an integer and loses its leading zeros (1.5)",
    ),
    (
        r"\\[b]x[/b]",
        "the Yarn compiler turns `\\\\` into `\\` before the markup parser, which then sees an \
         escaped bracket; ramage reads an escaped backslash followed by a tag",
    ),
    (
        "[nomarkup]é [b][/] after",
        "Yarn mixes byte and character offsets when it looks for the end of a nomarkup tag",
    ),
    (
        r#"[label text="a \"quoted\" \\ string"]x[/label]"#,
        "Yarn's line syntax only allows `\\` before a character it can escape; quoted markup \
         strings with escapes must be escaped twice in a .yarn file",
    ),
    (
        r"lone \ backslash",
        "Yarn's line syntax rejects a `\\` that escapes nothing; ramage shows it",
    ),
];

#[test]
fn ramage_parses_like_yarn_spinner() {
    let mut failures = Vec::new();
    for line in CASES {
        let (ours, theirs) = (ramage(line), yarn(line));
        if !ours.agrees_with(&theirs) {
            failures.push(format!(
                "{line:?}\n  ramage: {ours:?}\n  yarn:     {theirs:?}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} difference(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn known_differences_still_differ() {
    for (line, reason) in KNOWN_DIFFERENCES {
        // Yarn may panic on some of these: count a panic as a failure.
        let theirs = std::panic::catch_unwind(|| yarn(line))
            .unwrap_or_else(|_| Outcome::Failed("panic".into()));
        let ours = ramage(line);
        assert!(
            !ours.agrees_with(&theirs),
            "{line:?} now parses the same in both ({reason}): move it to CASES\n  {ours:?}"
        );
    }
}

#[test]
fn errors_are_reported_by_both() {
    // Sanity check of the harness itself: an error case is an error on both sides.
    assert!(matches!(ramage("x[/b]"), Outcome::Failed(_)));
    assert!(matches!(yarn("x[/b]"), Outcome::Failed(_)));
}
