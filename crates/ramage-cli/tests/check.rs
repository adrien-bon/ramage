//! Runs the `ramage` binary on the assets of every example and on a broken fixture.

use std::{path::Path, process::Command};

fn run(root: &Path, args: &[&str]) -> (bool, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ramage"))
        .arg("check")
        .arg(root)
        .args(args)
        .output()
        .expect("run ramage");
    (
        output.status.success(),
        String::from_utf8(output.stdout).expect("UTF-8 output"),
    )
}

#[test]
fn example_assets_are_valid() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let shared = format!("shared={}", examples.join("shared").display());
    let mut checked = 0;
    for entry in std::fs::read_dir(&examples).expect("read examples/") {
        let root = entry.expect("example entry").path().join("assets");
        if !root.is_dir() {
            continue;
        }
        let (success, output) = run(&root, &["--source", &shared]);
        assert!(success, "{}:\n{output}", root.display());
        assert!(
            output.ends_with("0 error(s), 0 warning(s)\n"),
            "{}:\n{output}",
            root.display()
        );
        checked += 1;
    }
    assert!(checked > 0, "no example assets found");
}

#[test]
fn broken_fixture_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken");
    let (success, output) = run(&root, &[]);
    assert!(!success, "{output}");
    let expected = [
        // Assets.
        "ui/fonts.jsonc  body.regular  ERROR  [invalid-file] unknown asset source `nowhere` (pass --source nowhere=DIR)",
        "ui/icons.jsonc  iron  ERROR  [missing-file] file not found: icons/missing.png",
        "ui/icons.jsonc  coin  ERROR  [icon-frames] `frames` needs `fps`, the frames per second",
        "ui/icons.jsonc  twice  ERROR  [icon-source] the icon has two sources: set `image` or `atlas`, not both",
        "[bad]  ERROR  [invalid-color] color `gold` is not a #rgb, #rgba, #rrggbb or #rrggbbaa color",
        // Texts on their own.
        "locales/fr/ui.ftl:2  road-danger [fr]  ERROR  [unknown-tag] unknown tag [danger]",
        "locales/fr/ui.ftl:3  unclosed [fr]  ERROR  [unclosed-tag] [b] is never closed (tag at character 3)",
        "dialogue/lines.csv:3  line:a [fr]  ERROR  [syntax] expected a tag or property name, found `/`",
        "dialogue/lines.csv:4  line:b [en]  ERROR  [unknown-icon] unknown icon [icon=gold/]",
        // Between languages.
        "road-danger [fr]  ERROR  [tag-mismatch] [term=bandits] missing (present in `en`)",
        "iron-price [fr]  ERROR  [variable-mismatch] uses $reason, which `en` does not use",
        "only-english [fr]  WARN   [missing-translation] missing in `fr`",
        // String tables.
        "locales/fr/strings.jsonc:2  hp [fr]  ERROR  [unknown-tag] unknown tag [blink]",
        "hp [fr]  ERROR  [variable-mismatch] uses $extra, which `en` does not use",
        "unclosed [en]  WARN   [missing-translation] missing in `en`",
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

#[test]
fn an_unknown_reference_language_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken");
    let output = Command::new(env!("CARGO_BIN_EXE_ramage"))
        .arg("check")
        .arg(&root)
        .args(["--reference", "xx"])
        .output()
        .expect("run ramage");
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 output");
    assert!(
        stderr.contains("warning: --reference xx: no string in this language"),
        "{stderr}"
    );
}
