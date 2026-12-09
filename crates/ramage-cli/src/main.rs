//! `ramage`: checks rich text assets and localized strings, for CI.
//!
//! ```text
//! ramage check assets/
//! ramage check examples/rich-text/assets --source shared=examples/shared
//! ```
//!
//! Checks the tag sheet, fonts and icons (and the files they reference), then every Fluent
//! message (`locales/<language>/*.ftl`), every RON string table
//! (`locales/<language>/*.ron`) and every Yarn Spinner string table (`dialogue/**/*.csv`): tags exist and are closed, icons exist, and all the translations
//! of a string use the same behavior tags (`[term=…]`, icons…) and the same variables.
//! A path written `name://path` in a RON file is read from the asset source given with
//! `--source name=DIR`, as Bevy reads it from the source registered under that name.
//! Exits with status 1 when an error is found.

mod assets;
mod report;
mod sources;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use ramage_core::{
    assets::{IconSet, TagSheet},
    validate::{Issue, Severity, Signature, check_text, signature},
};

use crate::{assets::AssetPaths, report::Report, sources::Text};

#[derive(Parser)]
#[command(version, about = "Validation tool for ramage rich text")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Checks assets and localized strings.
    Check(CheckArgs),
}

#[derive(clap::Args)]
struct CheckArgs {
    /// Asset root: paths in RON files are relative to it.
    #[arg(default_value = "assets")]
    root: PathBuf,
    /// Tag sheet `[default: <ROOT>/ui/tags.ron]`.
    #[arg(long)]
    tags: Option<PathBuf>,
    /// Font set, checked if it exists `[default: <ROOT>/ui/fonts.ron]`.
    #[arg(long)]
    fonts: Option<PathBuf>,
    /// Icon set, checked if it exists `[default: <ROOT>/ui/icons.ron]`.
    #[arg(long)]
    icons: Option<PathBuf>,
    /// Fluent files and RON string tables, one folder per language
    /// `[default: <ROOT>/locales]`.
    #[arg(long)]
    locales: Option<PathBuf>,
    /// Yarn Spinner string tables (*.csv) `[default: <ROOT>/dialogue]`.
    #[arg(long)]
    dialogue: Option<PathBuf>,
    /// Language the other translations are compared to [default: `en` if present, else the
    /// first language in alphabetical order].
    #[arg(long)]
    reference: Option<String>,
    /// Named asset source, as registered in Bevy with `register_asset_source`: paths written
    /// `NAME://path` in RON files are read under DIR. Repeatable.
    #[arg(long = "source", value_name = "NAME=DIR", value_parser = parse_source)]
    sources: Vec<(String, PathBuf)>,
    /// Exit with status 1 on warnings too.
    #[arg(long)]
    deny_warnings: bool,
    /// Also list successful checks.
    #[arg(short, long)]
    verbose: bool,
}

/// Parses a `--source NAME=DIR` value.
fn parse_source(value: &str) -> Result<(String, PathBuf), String> {
    match value.split_once('=') {
        Some((name, dir)) if !name.is_empty() && !dir.is_empty() => {
            Ok((name.to_owned(), PathBuf::from(dir)))
        }
        _ => Err(format!("expected NAME=DIR, got `{value}`")),
    }
}

fn main() -> ExitCode {
    let Command::Check(args) = Cli::parse().command;
    let report = check(&args);
    print!("{}", report.render(args.verbose));
    let failed = report.count(Severity::Error) > 0
        || (args.deny_warnings && report.count(Severity::Warning) > 0);
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn check(args: &CheckArgs) -> Report {
    let root = &args.root;
    let paths = AssetPaths {
        root: root.clone(),
        tags: args
            .tags
            .clone()
            .unwrap_or_else(|| root.join("ui/tags.ron")),
        fonts: args
            .fonts
            .clone()
            .unwrap_or_else(|| root.join("ui/fonts.ron")),
        icons: args
            .icons
            .clone()
            .unwrap_or_else(|| root.join("ui/icons.ron")),
        sources: args.sources.iter().cloned().collect(),
    };
    let mut report = Report::default();
    let loaded = assets::load_assets(&paths, &mut report);
    let Some(tags) = loaded.tags else {
        return report;
    };

    let locales = args.locales.clone().unwrap_or_else(|| root.join("locales"));
    let dialogue = args
        .dialogue
        .clone()
        .unwrap_or_else(|| root.join("dialogue"));
    let fluent = sources::fluent(root, &locales, &mut report);
    let strings = sources::strings(root, &locales, &mut report);
    let yarn = sources::yarn(root, &dialogue, &mut report);

    for texts in [&fluent, &strings, &yarn] {
        let signatures = check_texts(texts, &tags, loaded.icons.as_ref(), &mut report);
        check_consistency(texts, &signatures, args.reference.as_deref(), &mut report);
    }
    report
}

/// Checks each text on its own; returns the signature of each parsed text, by index.
fn check_texts(
    texts: &[Text],
    tags: &TagSheet,
    icons: Option<&IconSet>,
    report: &mut Report,
) -> BTreeMap<usize, Signature> {
    let mut signatures = BTreeMap::new();
    for (index, text) in texts.iter().enumerate() {
        let subject = format!("{} [{}]", text.key, text.language);
        let result = check_text(&text.text, tags, icons);
        let mut clean = result.issues.is_empty();
        for issue in result.issues {
            report.issue(&text.location, &subject, issue);
        }
        for (variant, rendering) in &text.variants {
            for issue in check_text(rendering, tags, icons).issues {
                clean = false;
                let message = format!("in variant [{variant}]: {}", issue.message);
                report.issue(
                    &text.location,
                    &subject,
                    Issue::new(issue.severity, message),
                );
            }
        }
        if clean {
            report.ok(&text.location, &subject);
        }
        if let Some(marked) = result.marked {
            signatures.insert(index, signature(&marked, tags));
        }
    }
    signatures
}

/// Compares the translations of each key with the reference language.
fn check_consistency(
    texts: &[Text],
    signatures: &BTreeMap<usize, Signature>,
    reference: Option<&str>,
    report: &mut Report,
) {
    let languages: BTreeSet<&str> = texts.iter().map(|t| t.language.as_str()).collect();
    if languages.len() < 2 {
        return;
    }
    let reference = reference
        .filter(|r| languages.contains(r))
        .or_else(|| languages.contains("en").then_some("en"))
        .unwrap_or_else(|| languages.first().expect("two languages or more"));

    let mut by_key: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for (index, text) in texts.iter().enumerate() {
        by_key
            .entry(&text.key)
            .or_default()
            .insert(&text.language, index);
    }
    for (key, translations) in by_key {
        for language in &languages {
            if !translations.contains_key(language) {
                let (_, &any) = translations
                    .iter()
                    .next()
                    .expect("at least one translation");
                report.issue(
                    &texts[any].location,
                    format!("{key} [{language}]"),
                    Issue::warning(format!("missing in `{language}`")),
                );
            }
        }
        let Some(&base) = translations.get(reference) else {
            continue;
        };
        for (&language, &index) in &translations {
            if language == reference {
                continue;
            }
            let text = &texts[index];
            let subject = format!("{key} [{language}]");
            for issue in compare(
                &texts[base],
                text,
                reference,
                signatures.get(&base),
                signatures.get(&index),
            ) {
                report.issue(&text.location, &subject, issue);
            }
        }
    }
}

/// Differences between a translation and the reference text.
fn compare(
    base: &Text,
    text: &Text,
    reference: &str,
    base_signature: Option<&Signature>,
    signature: Option<&Signature>,
) -> Vec<Issue> {
    let mut issues = Vec::new();
    for variable in text.variables.difference(&base.variables) {
        issues.push(Issue::error(format!(
            "uses ${variable}, which `{reference}` does not use: it is probably not provided"
        )));
    }
    for variable in base.variables.difference(&text.variables) {
        issues.push(Issue::warning(format!(
            "does not use ${variable} (used in `{reference}`)"
        )));
    }
    if let (Some(base), Some(signature)) = (base_signature, signature) {
        for (tags, base_tags, make) in [
            (
                &signature.behaviors,
                &base.behaviors,
                Issue::error as fn(String) -> Issue,
            ),
            (
                &signature.styles,
                &base.styles,
                Issue::warning as fn(String) -> Issue,
            ),
        ] {
            for tag in difference(base_tags, tags) {
                issues.push(make(format!("[{tag}] missing (present in `{reference}`)")));
            }
            for tag in difference(tags, base_tags) {
                issues.push(make(format!("[{tag}] not in `{reference}`")));
            }
        }
    }
    issues
}

/// Elements of `a` not in `b`, as multisets.
fn difference<'a>(a: &'a [String], b: &[String]) -> Vec<&'a str> {
    let mut remaining: Vec<&str> = b.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for item in a {
        match remaining.iter().position(|r| r == item) {
            Some(i) => {
                remaining.swap_remove(i);
            }
            None => out.push(item.as_str()),
        }
    }
    out
}
