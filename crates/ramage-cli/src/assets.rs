//! Loading and checking of the JSONC assets and of the files they reference.

use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
};

use ramage_core::validate::IssueKind;
use ramage_core::{
    assets::{FontSet, IconSet, TagSheet, from_jsonc},
    validate::{check_font_set, check_icon_set, check_tag_sheet},
};
use serde::de::DeserializeOwned;

use crate::report::Report;

/// The assets of a project, as far as they could be loaded.
#[derive(Debug, Default)]
pub(crate) struct Assets {
    pub tags: Option<TagSheet>,
    pub fonts: Option<FontSet>,
    pub icons: Option<IconSet>,
}

/// Where to find the assets.
#[derive(Debug)]
pub(crate) struct AssetPaths {
    /// Asset root: paths inside JSONC files are relative to it, as with Bevy's asset server.
    pub root: PathBuf,
    pub tags: PathBuf,
    pub fonts: PathBuf,
    pub icons: PathBuf,
    /// Named asset sources, as registered in Bevy: `name://path` is read under `sources[name]`.
    pub sources: BTreeMap<String, PathBuf>,
}

impl AssetPaths {
    /// The file an asset path refers to: relative to the root, or to a named source
    /// (`name://path`).
    pub(crate) fn resolve(&self, asset: &str) -> Result<PathBuf, String> {
        match asset.split_once("://") {
            None => Ok(self.root.join(asset)),
            Some((name, path)) => match self.sources.get(name) {
                Some(dir) => Ok(dir.join(path)),
                None => Err(format!(
                    "unknown asset source `{name}` (pass --source {name}=DIR)"
                )),
            },
        }
    }
}

/// Path of `path` relative to the asset root, for display.
pub(crate) fn display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn load<T: DeserializeOwned>(paths: &AssetPaths, path: &Path, report: &mut Report) -> Option<T> {
    let location = display(&paths.root, path);
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            report.error(
                IssueKind::MissingFile,
                location,
                "",
                format!("cannot read: {error}"),
            );
            return None;
        }
    };
    match from_jsonc(&source) {
        Ok(value) => Some(value),
        Err(error) => {
            report.error(
                IssueKind::InvalidFile,
                format!("{location}:{}", error.line),
                "",
                format!("invalid JSON: {}", error.message),
            );
            None
        }
    }
}

/// Loads a tag sheet and the chain of sheets it extends.
fn load_tags(paths: &AssetPaths, report: &mut Report) -> Option<TagSheet> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut next = Some(paths.tags.clone());
    while let Some(path) = next.take() {
        if !seen.insert(path.clone()) {
            report.error(
                IssueKind::InvalidFile,
                display(&paths.root, &path),
                "",
                "`extends` forms a cycle",
            );
            return None;
        }
        let sheet: TagSheet = load(paths, &path, report)?;
        if let Some(base) = &sheet.extends {
            match paths.resolve(base) {
                Ok(base) => next = Some(base),
                Err(error) => {
                    report.error(
                        IssueKind::InvalidFile,
                        display(&paths.root, &path),
                        "",
                        error,
                    );
                    return None;
                }
            }
        }
        chain.push(sheet);
    }
    chain
        .into_iter()
        .rev()
        .reduce(|base, sheet| sheet.merged_over(base))
}

/// Loads and checks the assets. Fonts and icons are optional: missing files are skipped.
pub(crate) fn load_assets(paths: &AssetPaths, report: &mut Report) -> Assets {
    let mut assets = Assets {
        tags: load_tags(paths, report),
        ..Default::default()
    };
    if paths.fonts.exists() {
        assets.fonts = load(paths, &paths.fonts, report);
    }
    if paths.icons.exists() {
        assets.icons = load(paths, &paths.icons, report);
    }

    if let Some(fonts) = &assets.fonts {
        let location = display(&paths.root, &paths.fonts);
        for issue in check_font_set(fonts) {
            report.issue(&location, "", issue);
        }
        for (alias, family) in &fonts.aliases {
            for (variant, file) in family.files() {
                check_file(
                    paths,
                    &location,
                    &format!("{alias}.{}", variant.name()),
                    file,
                    report,
                );
            }
        }
        for file in &fonts.fallback {
            check_file(paths, &location, "fallback", file, report);
        }
    }
    if let Some(icons) = &assets.icons {
        let location = display(&paths.root, &paths.icons);
        for (name, issue) in check_icon_set(icons) {
            report.issue(&location, name, issue);
        }
        for (name, icon) in &icons.icons {
            if !icon.image().is_empty() {
                check_file(paths, &location, name, icon.image(), report);
            }
        }
    }
    if let Some(tags) = &assets.tags {
        let location = display(&paths.root, &paths.tags);
        let issues = check_tag_sheet(tags, assets.fonts.as_ref());
        for (tag, issue) in issues {
            report.issue(&location, format!("[{tag}]"), issue);
        }
        report.ok(location, format!("{} tag(s)", tags.tags.len()));
    }
    assets
}

fn check_file(paths: &AssetPaths, location: &str, subject: &str, file: &str, report: &mut Report) {
    match paths.resolve(file) {
        Ok(path) if path.is_file() => report.ok(location, subject),
        Ok(_) => report.error(
            IssueKind::MissingFile,
            location,
            subject,
            format!("file not found: {file}"),
        ),
        Err(error) => report.error(IssueKind::InvalidFile, location, subject, error),
    }
}
