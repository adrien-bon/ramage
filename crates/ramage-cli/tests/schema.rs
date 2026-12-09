//! The JSON Schemas committed in `schemas/` match the asset types (`just schemas` rewrites them).

use std::{path::Path, process::Command};

#[test]
fn committed_schemas_are_up_to_date() {
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    let fresh = Path::new(env!("CARGO_TARGET_TMPDIR")).join("schemas");
    let status = Command::new(env!("CARGO_BIN_EXE_ramage"))
        .arg("schema")
        .arg(&fresh)
        .status()
        .expect("run ramage");
    assert!(status.success());
    for name in [
        "tags.schema.json",
        "fonts.schema.json",
        "icons.schema.json",
        "strings.schema.json",
    ] {
        let expected = std::fs::read_to_string(fresh.join(name)).expect("generated schema");
        let actual = std::fs::read_to_string(committed.join(name)).unwrap_or_default();
        assert!(
            actual == expected,
            "schemas/{name} is out of date: run `just schemas`"
        );
    }
}
