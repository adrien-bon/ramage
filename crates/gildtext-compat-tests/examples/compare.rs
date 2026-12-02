//! Prints how gildtext and Yarn Spinner parse each line given on the command line.

fn main() {
    for line in std::env::args().skip(1) {
        let (ours, yarn) = (
            gildtext_compat_tests::gildtext(&line),
            gildtext_compat_tests::yarn(&line),
        );
        let mark = if ours.agrees_with(&yarn) {
            "same"
        } else {
            "DIFF"
        };
        println!("{mark} {line:?}\n  gildtext: {ours:?}\n  yarn:     {yarn:?}");
    }
}
