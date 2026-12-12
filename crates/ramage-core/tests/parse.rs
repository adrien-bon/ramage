//! Parser behavior. Expected values follow Yarn Spinner's markup parser; the
//! `ramage-compat-tests` crate checks the same cases against Yarn itself.

use proptest::prelude::*;
use ramage_core::{
    Attribute, MarkedText, ParseErrorKind, Segment, Value, Warning, escape, parse, parse_lenient,
    parse_with_warnings,
};

/// `(name, position, length)` of every attribute.
fn spans(marked: &MarkedText) -> Vec<(&str, usize, usize)> {
    marked
        .attributes()
        .iter()
        .map(|a| (a.name.as_str(), a.position, a.length))
        .collect()
}

fn ok(input: &str) -> MarkedText {
    parse(input).unwrap_or_else(|e| panic!("{input:?}: {e}"))
}

fn err(input: &str) -> ParseErrorKind {
    parse(input).expect_err(input).kind
}

#[test]
fn plain_text() {
    let marked = ok("Hello, world!");
    assert_eq!(marked.text(), "Hello, world!");
    assert!(marked.attributes().is_empty());
    assert!(ok("").text().is_empty());
}

#[test]
fn open_and_close() {
    let marked = ok("The [b]iron[/b] price");
    assert_eq!(marked.text(), "The iron price");
    assert_eq!(spans(&marked), [("b", 4, 4)]);
    assert_eq!(marked.covered_text(&marked.attributes()[0]), "iron");
}

#[test]
fn main_value_and_properties() {
    let marked = ok(
        r#"[term=iron_price]iron[/term] [shake amp=3 speed=2.5 on=true mood=happy label="a \"b\" \\ c"]x[/shake]"#,
    );
    let term = &marked.attributes()[0];
    assert_eq!(term.value(), Some(&Value::String("iron_price".into())));
    let shake = &marked.attributes()[1];
    assert_eq!(shake.property("amp"), Some(&Value::Integer(3)));
    assert_eq!(shake.property("speed"), Some(&Value::Float(2.5)));
    assert_eq!(shake.property("on"), Some(&Value::Bool(true)));
    assert_eq!(shake.property("mood"), Some(&Value::String("happy".into())));
    assert_eq!(
        shake.property("label"),
        Some(&Value::String(r#"a "b" \ c"#.into()))
    );
    assert_eq!(shake.value(), None);
}

#[test]
fn whitespace_inside_tags() {
    let marked = ok("[ b ]x[ / b ] [ term = iron  amp = 2 ]y[ / ]");
    assert_eq!(marked.text(), "x y");
    assert_eq!(spans(&marked), [("b", 0, 1), ("term", 2, 1)]);
    assert_eq!(
        marked.attributes()[1].property("amp"),
        Some(&Value::Integer(2))
    );
}

#[test]
fn numbers() {
    let value = |input: &str| ok(input).attributes()[0].value().cloned();
    assert_eq!(value("[p=0/]"), Some(Value::Integer(0)));
    assert_eq!(value("[p=1.05/]"), Some(Value::Float(1.05)));
    assert_eq!(value("[p=4294967295/]"), Some(Value::Integer(u32::MAX)));
    assert!(matches!(
        err("[p=4294967296/]"),
        ParseErrorKind::NumberTooLarge(_)
    ));
    assert_eq!(err("[p=1./]"), ParseErrorKind::MissingFraction);
    // No negative numbers, as in Yarn.
    assert_eq!(err("[p=-1/]"), ParseErrorKind::NoIdentifier('-'));
}

#[test]
fn identifiers() {
    assert_eq!(ok("[été]x[/été]").attributes()[0].name, "été");
    assert_eq!(ok("[a_1]x[/a_1]").attributes()[0].name, "a_1");
    // `-` is not allowed in names nor in bare values: quote them.
    assert_eq!(
        err("[term=iron-price]x[/term]"),
        ParseErrorKind::NoIdentifier('-')
    );
    assert_eq!(
        ok(r#"[term="iron-price"]x[/term]"#).attributes()[0].value(),
        Some(&Value::String("iron-price".into()))
    );
}

#[test]
fn nesting() {
    let marked = ok("[b][gold]+18 %[/gold][/b]");
    assert_eq!(marked.text(), "+18 %");
    assert_eq!(spans(&marked), [("b", 0, 5), ("gold", 0, 5)]);
}

#[test]
fn overlapping() {
    let marked = ok("[b]a [i]b[/b] c[/i] end");
    assert_eq!(marked.text(), "a b c end");
    assert_eq!(spans(&marked), [("b", 0, 3), ("i", 2, 3)]);
}

#[test]
fn same_name_closes_most_recent() {
    let marked = ok("[b]a[b]b[/b]c[/b]");
    assert_eq!(marked.text(), "abc");
    // Sorted by source position: the outer [b] first.
    assert_eq!(spans(&marked), [("b", 0, 3), ("b", 1, 1)]);
}

#[test]
fn close_all() {
    let marked = ok("[b][i]all[/] done");
    assert_eq!(marked.text(), "all done");
    assert_eq!(spans(&marked), [("b", 0, 3), ("i", 0, 3)]);
}

#[test]
fn self_closing() {
    let marked = ok("Iron[icon=iron/] rises");
    assert_eq!(marked.text(), "Iron rises");
    assert_eq!(spans(&marked), [("icon", 4, 0)]);
    assert!(marked.attributes()[0].is_point());
}

#[test]
fn whitespace_around_self_closing_tags_is_kept() {
    // Unlike Yarn, a self-closing tag after whitespace does not remove the whitespace after it.
    let marked = ok("rises [icon=iron/] by");
    assert_eq!(marked.text(), "rises  by");
    assert_eq!(spans(&marked), [("icon", 6, 0)]);
    assert_eq!(ok("[icon=iron/] rises").text(), " rises");
    assert_eq!(ok("a [x/]  b").text(), "a   b");
    // `trimwhitespace` is an ordinary property, of any type.
    assert_eq!(ok("a [b trimwhitespace=true] x[/b]").text(), "a  x");
    assert_eq!(
        ok("a [x trimwhitespace=1/] b").attributes()[0].property("trimwhitespace"),
        Some(&Value::Integer(1))
    );
}

#[test]
fn escapes() {
    assert_eq!(ok(r"\[not a tag\]").text(), "[not a tag]");
    assert_eq!(ok(r"back\\slash").text(), r"back\slash");
    assert_eq!(ok(r"lone \ backslash").text(), r"lone \ backslash");
    assert_eq!(ok(r"\\[b]x[/b]").text(), r"\x");
    assert_eq!(ok("a ] b").text(), "a ] b");
    // `[[` is not an escape.
    assert!(parse("[[").is_err());
}

#[test]
fn nomarkup() {
    let marked = ok("[nomarkup][b]raw[/b][/nomarkup] after");
    assert_eq!(marked.text(), "[b]raw[/b] after");
    assert_eq!(spans(&marked), [("nomarkup", 0, 10)]);
    assert_eq!(
        marked.attributes()[0].property("contents"),
        Some(&Value::String("[b]raw[/b]".into()))
    );
    assert_eq!(ok("[nomarkup]é [b][/]!").text(), "é [b]!");
    assert_eq!(ok("[nomarkup/]x").text(), "x");
    assert!(matches!(
        err("[nomarkup]x"),
        ParseErrorKind::UnterminatedNoMarkup(_)
    ));
}

#[test]
fn graphemes_and_normalization() {
    // Positions count grapheme clusters: the emoji with a skin tone counts for one.
    let marked = ok("👍🏽 [b]x[/b]");
    assert_eq!(spans(&marked), [("b", 2, 1)]);
    assert_eq!(marked.grapheme_count(), 3);
    assert_eq!(marked.covered_text(&marked.attributes()[0]), "x");
    // The input is NFC-normalized: e + combining acute becomes é.
    let marked = ok("e\u{301}[b]x[/b]");
    assert_eq!(marked.text(), "éx");
    assert_eq!(marked.text().chars().count(), 2);
    assert_eq!(spans(&marked), [("b", 1, 1)]);
}

#[test]
fn errors() {
    assert_eq!(err("[b"), ParseErrorKind::UnexpectedEnd);
    assert_eq!(err("[b=]x"), ParseErrorKind::NoIdentifier(']'));
    assert_eq!(err("[]"), ParseErrorKind::NoIdentifier(']'));
    assert_eq!(
        err("[b/x]"),
        ParseErrorKind::UnexpectedCharacter {
            expected: ']',
            found: 'x'
        }
    );
    assert_eq!(err(r#"[b x="\n"/]"#), ParseErrorKind::InvalidEscape('n'));
    assert_eq!(err("x[/b]"), ParseErrorKind::UnmatchedClose("b".into()));
    let error = parse("ok [b] [/i]").unwrap_err();
    assert_eq!(error.source_position, 7);
    assert_eq!(
        error.to_string(),
        "closing tag [/i] has no matching opening tag (tag at character 7)"
    );
}

#[test]
fn unclosed_tags_are_dropped_with_a_warning() {
    let (marked, warnings) = parse_with_warnings("a [b]bold [i]x[/i]").unwrap();
    assert_eq!(marked.text(), "a bold x");
    assert_eq!(spans(&marked), [("i", 7, 1)]);
    assert_eq!(
        warnings,
        [Warning::UnclosedTag {
            name: "b".into(),
            source_position: 2
        }]
    );
}

#[test]
fn lenient_parsing_keeps_broken_text_readable() {
    assert_eq!(parse_lenient("[b]ok[/b]").text(), "ok");
    let broken = parse_lenient("oops [/b] here");
    assert_eq!(broken.text(), "oops [/b] here");
    assert!(broken.attributes().is_empty());
}

#[test]
fn segments_cut_at_every_boundary() {
    let marked = ok("a [b]b [i]c[/b] d[/i][icon=x/]");
    let segments: Vec<(String, Vec<usize>)> = marked
        .segments()
        .into_iter()
        .map(|s| match s {
            Segment::Text { text, active, .. } => (text.to_owned(), active),
            Segment::Point { attribute, .. } => {
                (format!("<{}>", marked.attributes()[attribute].name), vec![])
            }
        })
        .collect();
    assert_eq!(
        segments,
        [
            ("a ".to_owned(), vec![]),
            ("b ".to_owned(), vec![0]),
            ("c".to_owned(), vec![0, 1]),
            (" d".to_owned(), vec![1]),
            ("<icon>".to_owned(), vec![]),
        ]
    );
}

#[test]
fn segments_of_points_and_empty_texts() {
    assert!(MarkedText::default().segments().is_empty());
    let marked = ok("[icon=a/]");
    assert_eq!(
        marked.segments(),
        [Segment::Point {
            position: 0,
            attribute: 0,
            active: vec![],
        }]
    );
    let marked = ok("x[a/][b/]y");
    let kinds: Vec<bool> = marked
        .segments()
        .iter()
        .map(|s| matches!(s, Segment::Point { .. }))
        .collect();
    assert_eq!(kinds, [false, true, true, false]);
}

/// Names of the ranges around each point of `source`.
fn around_points(marked: &MarkedText) -> Vec<Vec<String>> {
    marked
        .segments()
        .into_iter()
        .filter_map(|s| match s {
            Segment::Point { active, .. } => Some(
                active
                    .iter()
                    .map(|&i| marked.attributes()[i].name.clone())
                    .collect(),
            ),
            Segment::Text { .. } => None,
        })
        .collect()
}

#[test]
fn points_at_range_boundaries_follow_the_source_order() {
    let names = |source: &str| around_points(&ok(source));
    assert_eq!(names("[a]x[i/][/a]"), [vec!["a"]]);
    assert_eq!(names("[a]x[/a][i/]"), [Vec::<&str>::new()]);
    assert_eq!(names("[i/][a]x[/a]"), [Vec::<&str>::new()]);
    assert_eq!(names("[a][i/]x[/a]"), [vec!["a"]]);
    assert_eq!(names("[a]x[i/][/]"), [vec!["a"]]);
    assert_eq!(names("[a][b]x[i/][/b][/a]"), [vec!["a", "b"]]);
    assert_eq!(names("[a][b]x[/b][i/][/a]"), [vec!["a"]]);
}

#[test]
fn points_without_closing_positions_use_grapheme_positions() {
    let range = |position, length| Attribute {
        name: "a".into(),
        position,
        length,
        properties: Default::default(),
        source_position: 0,
        close_source_position: None,
    };
    let point = |position| Attribute {
        name: "i".into(),
        position,
        length: 0,
        properties: Default::default(),
        source_position: 0,
        close_source_position: None,
    };
    let marked = MarkedText::new("xy", vec![range(0, 1), point(0), point(1)]);
    assert_eq!(around_points(&marked), [vec!["a"], vec![]]);
}

#[test]
fn marked_text_from_parts_clamps_positions() {
    let attribute = Attribute {
        name: "b".into(),
        position: 2,
        length: 10,
        properties: Default::default(),
        source_position: 0,
        close_source_position: None,
    };
    let marked = MarkedText::new("abcd", vec![attribute]);
    assert_eq!(marked.covered_text(&marked.attributes()[0]), "cd");
    assert_eq!(marked.segments().len(), 2);
}

#[test]
fn source_positions_point_at_the_brackets() {
    let marked = ok("a [b]x[/b] [i/] [c]y[/]");
    let positions: Vec<(usize, Option<usize>)> = marked
        .attributes()
        .iter()
        .map(|a| (a.source_position, a.close_source_position))
        .collect();
    assert_eq!(positions, [(2, Some(6)), (11, None), (16, Some(20))]);
    // Counted in characters of the NFC input: `e` + combining acute is one character.
    let marked = ok("e\u{301}é[b]x[/b]");
    assert_eq!(marked.attributes()[0].source_position, 2);
    assert_eq!(marked.attributes()[0].close_source_position, Some(6));
    assert_eq!(parse("ab [b").unwrap_err().source_position, 3);
}

#[test]
fn whitespace_inside_numbers_and_repeated_properties() {
    let value = |input: &str| ok(input).attributes()[0].value().cloned();
    assert_eq!(value("[p = 1 . 5 /]"), Some(Value::Float(1.5)));
    assert_eq!(value("[p=007/]"), Some(Value::Integer(7)));
    assert_eq!(value("[p=false/]"), Some(Value::Bool(false)));
    assert_eq!(value("[p=True/]"), Some(Value::String("True".into())));
    assert_eq!(value(r#"[p="3"/]"#), Some(Value::String("3".into())));
    // A later property of the same name wins.
    assert_eq!(value("[p=1 p=2/]"), Some(Value::Integer(2)));
    // Names may start with a digit.
    assert_eq!(ok("[1]x[/1]").attributes()[0].name, "1");
}

#[test]
fn more_errors() {
    use ParseErrorKind::{NoIdentifier, UnexpectedCharacter, UnexpectedEnd};
    assert_eq!(err("[b "), UnexpectedEnd);
    assert_eq!(err("["), UnexpectedEnd);
    assert_eq!(err("[p=12"), UnexpectedEnd);
    assert_eq!(err("[p=1."), UnexpectedEnd);
    assert_eq!(err(r#"[p="ab"#), UnexpectedEnd);
    assert_eq!(err(r#"[p="a\"#), UnexpectedEnd);
    assert_eq!(err("[/"), UnexpectedEnd);
    assert_eq!(
        err("[b x]"),
        UnexpectedCharacter {
            expected: '=',
            found: ']'
        }
    );
    assert_eq!(
        err("[p=1abc/]"),
        UnexpectedCharacter {
            expected: '=',
            found: '/'
        }
    );
    assert_eq!(
        err("[/b x]"),
        UnexpectedCharacter {
            expected: ']',
            found: 'x'
        }
    );
    assert_eq!(err("[b x=]"), NoIdentifier(']'));
    assert_eq!(err("[b=\"x\" =1]"), NoIdentifier('='));
    assert_eq!(err("[/ /]"), NoIdentifier('/'));
    // Tags are paired once the whole input is read: a malformed tag wins over an earlier
    // unmatched closing tag.
    assert_eq!(parse("[/a] [b").unwrap_err().kind, UnexpectedEnd);
    assert_eq!(
        parse("[/a] [/c]").unwrap_err().kind,
        ParseErrorKind::UnmatchedClose("a".into())
    );
    assert_eq!(parse("[b [/a]").unwrap_err().kind, NoIdentifier('['));
}

#[test]
fn nomarkup_details() {
    // The closing tag may contain whitespace, and other closing tags are raw text.
    let marked = ok("[nomarkup]a[/b][ / nomarkup ]c");
    assert_eq!(marked.text(), "a[/b]c");
    assert_eq!(spans(&marked), [("nomarkup", 0, 5)]);
    assert_eq!(marked.attributes()[0].close_source_position, Some(15));
    // Escapes are raw text too.
    assert_eq!(ok(r"[nomarkup]\[[/nomarkup]").text(), r"\[");
    // A nested [nomarkup] is raw text; the first closing tag ends it.
    let marked = ok("[nomarkup][nomarkup]x[/nomarkup]");
    assert_eq!(marked.text(), "[nomarkup]x");
    // Properties are kept, and `contents` is set.
    let marked = ok("[nomarkup a=1]x[/]");
    let attribute = &marked.attributes()[0];
    assert_eq!(attribute.property("a"), Some(&Value::Integer(1)));
    assert_eq!(
        attribute.property("contents"),
        Some(&Value::String("x".into()))
    );
    // A self-closing [nomarkup/] has no contents.
    assert_eq!(
        ok("[nomarkup/]x").attributes()[0].property("contents"),
        None
    );
    // An empty [nomarkup].
    let marked = ok("[nomarkup][/nomarkup]");
    assert_eq!(
        marked.attributes()[0].property("contents"),
        Some(&Value::String(String::new()))
    );
    // An unterminated one is reported at its opening tag.
    let error = parse("ab [nomarkup]x[/nomarkupx]").unwrap_err();
    assert_eq!(error.source_position, 3);
    assert_eq!(
        error.kind,
        ParseErrorKind::UnterminatedNoMarkup("nomarkup".into())
    );
}

#[test]
fn close_all_with_nothing_open_and_warnings_order() {
    assert_eq!(ok("a[/]b").text(), "ab");
    assert!(ok("a[/]b").attributes().is_empty());
    let (_, warnings) = parse_with_warnings("[a][b]x[c]").unwrap();
    let names: Vec<&str> = warnings
        .iter()
        .map(|w| match w {
            Warning::UnclosedTag { name, .. } => name.as_str(),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(names, ["a", "b", "c"]);
    assert_eq!(
        warnings[2].to_string(),
        "[c] is never closed (tag at character 7)"
    );
}

#[test]
fn lenient_parsing_normalizes_the_input() {
    let broken = parse_lenient("e\u{301} [/b]");
    assert_eq!(broken.text(), "é [/b]");
}

proptest! {
    /// Any escaped string is shown verbatim (after NFC normalization).
    #[test]
    fn escaped_text_round_trips(text in "\\PC*") {
        use unicode_normalization::UnicodeNormalization;
        let marked = parse(&escape(&text)).unwrap();
        prop_assert_eq!(marked.text(), text.nfc().collect::<String>());
        prop_assert!(marked.attributes().is_empty());
    }

    /// Mixing escaped values with real tags never moves the tags.
    #[test]
    fn escaped_values_do_not_inject_tags(value in "[\\[\\]\\\\a-z/= ]{0,12}") {
        let marked = parse(&format!("[b]{}[/b]", escape(&value))).unwrap();
        prop_assert_eq!(marked.attributes().len(), 1);
        prop_assert_eq!(marked.text(), value.as_str());
    }

    /// A tag sits after as many graphemes as the text before it has, counted on that text
    /// alone, even where the next character extends its last grapheme (combining accents,
    /// skin tones, joiners, flags).
    #[test]
    fn tag_positions_count_the_graphemes_before_them(
        pieces in proptest::collection::vec("[ae👍🏽🇫🇷\u{301}\u{1F3FD}\u{200D}]{0,4}", 1..6)
    ) {
        use unicode_normalization::UnicodeNormalization;
        use unicode_segmentation::UnicodeSegmentation;
        let input: String = pieces.iter().map(|piece| format!("{piece}[t/]")).collect();
        let marked = parse(&input).unwrap();
        let mut before = String::new();
        for (piece, attribute) in pieces.iter().zip(marked.attributes()) {
            // `[` and `]` are starters: normalization never crosses a tag.
            before.extend(piece.nfc());
            prop_assert_eq!(attribute.position, before.graphemes(true).count());
        }
    }

    /// Segments match the definition: a run between two boundaries lists every range that
    /// covers it, and a point every range that encloses it, attributes past the text included.
    #[test]
    fn segments_match_their_definition(
        text in "[ab👍🏽]{0,6}",
        ranges in proptest::collection::vec((0usize..9, 0usize..4, 0usize..40, proptest::option::of(0usize..40)), 0..6)
    ) {
        let attributes = ranges
            .into_iter()
            .map(|(position, length, source, close)| Attribute {
                name: "t".into(),
                position,
                length,
                properties: Default::default(),
                source_position: source,
                close_source_position: close,
            })
            .collect();
        let marked = MarkedText::new(text, attributes);
        prop_assert_eq!(marked.segments(), naive_segments(&marked));
    }

    /// The parser never panics.
    #[test]
    fn never_panics(input in "[\\[\\]\\\\/=\" a-z0-9.é👍🏽\u{301}]{0,24}") {
        let _ = parse(&input);
        let _ = parse_lenient(&input);
    }
}

/// The segments of a marked text computed straight from their definition, to check the faster
/// computation against.
fn naive_segments(marked: &MarkedText) -> Vec<Segment<'_>> {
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
        for (attribute, point) in attributes.iter().enumerate() {
            if point.is_point() && point.position.min(len) == start {
                let active = (0..attributes.len())
                    .filter(|&a| attributes[a].encloses(point))
                    .collect();
                out.push(Segment::Point {
                    position: start,
                    attribute,
                    active,
                });
            }
        }
        let Some(&end) = boundaries.get(i + 1) else {
            break;
        };
        let active = (0..attributes.len())
            .filter(|&a| {
                let a = &attributes[a];
                !a.is_point() && a.position <= start && a.end() >= end
            })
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
