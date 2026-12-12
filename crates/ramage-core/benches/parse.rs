//! Parsing and segmenting a long text with many tags: `cargo bench -p ramage-core`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};

/// About 10 KB of dialogue with 500 tags: styles, nested and overlapping ranges, icons, and
/// characters that make graphemes of several `char`s.
fn long_text() -> String {
    let line = "The [b]iron[/b] price rises [icon=iron/] by [gold][b]+18%[/b][/gold]: \
                [term=war]demand é👍🏽 from the army[/term][shake amp=2] now[/shake]. ";
    line.repeat(70)
}

fn parse(c: &mut Criterion) {
    let text = long_text();
    c.bench_function("parse 10 KB, 500 tags", |b| {
        b.iter(|| ramage_core::parse(black_box(&text)).unwrap());
    });
    let marked = ramage_core::parse(&text).unwrap();
    c.bench_function("segments 10 KB, 500 tags", |b| {
        b.iter(|| black_box(&marked).segments());
    });
}

criterion_group!(benches, parse);
criterion_main!(benches);
