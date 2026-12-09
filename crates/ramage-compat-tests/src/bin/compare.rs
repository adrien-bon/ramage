//! Prints how ramage and Yarn Spinner parse each line given on the command line.
//!
//! ```sh
//! just compare "[b]bold[/b]" "a \\[b] c"
//! ```

fn main() {
    for line in std::env::args().skip(1) {
        let (ours, yarn) = (
            ramage_compat_tests::ramage(&line),
            ramage_compat_tests::yarn(&line),
        );
        let mark = if ours.agrees_with(&yarn) {
            "same"
        } else {
            "DIFF"
        };
        println!("{mark} {line:?}\n  ramage: {ours:?}\n  yarn:     {yarn:?}");
    }
}
