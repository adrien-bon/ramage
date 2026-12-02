//! Runs the `gildtext` binary on the example assets and on a broken fixture.

use std::{path::Path, process::Command};

fn run(root: &Path) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_gildtext"))
        .arg("check")
        .arg(root)
        .output()
        .expect("run gildtext");
    (
        output.status.success(),
        String::from_utf8(output.stdout).expect("UTF-8 output"),
    )
}

#[test]
fn example_assets_are_valid() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let (success, output) = run(&root);
    assert!(success, "{output}");
    assert!(output.ends_with("0 error(s), 0 warning(s)\n"), "{output}");
}

#[test]
fn broken_fixture_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken");
    let (success, output) = run(&root);
    assert!(!success, "{output}");
    let expected = [
        // Assets.
        "ui/icons.ron  iron  ERROR  file not found: icons/missing.png",
        "[bad]  ERROR  color `gold` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color",
        // Texts on their own.
        "locales/fr/ui.ftl:2  road-danger [fr]  ERROR  unknown tag [danger]",
        "locales/fr/ui.ftl:3  unclosed [fr]  ERROR  [b] is never closed (tag at character 3)",
        "dialogue/lines.csv:3  line:a [fr]  ERROR  expected a tag or property name, found `/`",
        "dialogue/lines.csv:4  line:b [en]  ERROR  unknown icon [icon=gold/]",
        // Between languages.
        "road-danger [fr]  ERROR  [term=bandits] missing (present in `en`)",
        "iron-price [fr]  ERROR  uses $reason, which `en` does not use",
        "only-english [fr]  WARN   missing in `fr`",
        // String tables.
        "locales/fr/strings.ron:2  hp [fr]  ERROR  unknown tag [blink]",
        "hp [fr]  ERROR  uses $extra, which `en` does not use",
        "unclosed [en]  WARN   missing in `en`",
    ];
    // Compare with the column padding squeezed.
    let squeezed: Vec<String> = output
        .lines()
        .map(|l| {
            l.split("  ")
                .filter(|p| !p.is_empty())
                .map(str::trim)
                .collect::<Vec<_>>()
                .join("  ")
        })
        .collect();
    for line in expected {
        let line = line
            .split("  ")
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("  ");
        assert!(
            squeezed.iter().any(|l| l.contains(&line)),
            "missing `{line}` in:\n{output}"
        );
    }
}
