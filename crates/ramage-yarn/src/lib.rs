//! [Yarn Spinner](https://yarnspinner.dev) integration for [`ramage_bevy`], on
//! `bevy_yarnspinner`. Yarn Spinner runs and translates the dialogue; this crate holds the glue
//! that follows ramage's internals:
//!
//! - [`convert_line`] turns a Yarn line into the speaker's name and a [`MarkedText`], which
//!   [`RichText::attributed`](ramage_bevy::RichText::attributed) shows with the same tag
//!   sheet, fonts, icons and tag events ([`TagHovered`](ramage_bevy::TagHovered),
//!   [`TagClicked`](ramage_bevy::TagClicked)...) as the rest of the interface;
//! - [`RamageYarnPlugin`] keeps the language of every dialogue runner in step with ramage's
//!   [`Locale`].
//!
//! The dialogue box itself (layout, colors, keys) belongs to each game: the `yarn` example has
//! one in `examples/yarn/src/dialogue.rs`, made to be copied and adapted.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_yarnspinner::{events::PresentLine, prelude::*};
//! use ramage_bevy::prelude::*;
//! use ramage_yarn::{RamageYarnPlugin, convert_line};
//!
//! #[derive(Component)]
//! struct DialogueLine;
//!
//! App::new()
//!     .add_plugins((
//!         DefaultPlugins,
//!         YarnSpinnerPlugin::new(),
//!         RamagePlugin::default().tags("ui/tags.jsonc"),
//!         RamageYarnPlugin,
//!     ))
//!     .add_observer(present_line);
//!
//! fn present_line(
//!     present: On<PresentLine>,
//!     mut commands: Commands,
//!     line: Single<Entity, With<DialogueLine>>,
//! ) {
//!     let (_speaker, marked) = convert_line(&present.line);
//!     commands.entity(*line).insert(RichText::attributed(marked));
//! }
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.svg",
    html_favicon_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.png"
)]

use bevy::prelude::*;
use bevy_yarnspinner::prelude::*;
use ramage_bevy::{
    Locale, best_language,
    core::{Attribute, MarkedText, Properties, Value, validate::BUILTIN_TAGS},
};

/// A Yarn line as ramage sees it: the speaker's name, and the text without it, with its
/// attributes. Yarn's own markers (`character`, `nomarkup`, `select`...) are dropped.
#[must_use]
pub fn convert_line(line: &LocalizedLine) -> (Option<String>, MarkedText) {
    let name = line.character_name().map(|n| n.trim().to_owned());
    let line = match line.attribute("character") {
        Some(character) => line.delete_range(character),
        None => line.clone(),
    };
    let attributes = line
        .attributes
        .iter()
        .filter(|a| !BUILTIN_TAGS.contains(&a.name.as_str()))
        .map(|a| Attribute {
            name: a.name.clone(),
            position: a.position,
            length: a.length,
            properties: a
                .properties
                .iter()
                .map(|(k, v)| (k.clone(), convert_value(v)))
                .collect::<Properties>(),
            source_position: a.source_position,
            // Yarn does not say where a range closes.
            close_source_position: None,
        })
        .collect();
    (name, MarkedText::new(line.text, attributes))
}

fn convert_value(value: &MarkupValue) -> Value {
    match value {
        MarkupValue::Integer(i) => Value::Integer(*i),
        MarkupValue::Float(f) => Value::Float(*f),
        MarkupValue::String(s) => Value::String(s.clone()),
        MarkupValue::Bool(b) => Value::Bool(*b),
    }
}

/// Keeps the language of every dialogue runner in step with ramage's [`Locale`]: a new runner
/// starts in the locale's language, and the next lines of running dialogues follow a change.
/// Needs `YarnSpinnerPlugin` and a [`Locale`] (inserted by
/// [`RamagePlugin`](ramage_bevy::RamagePlugin)).
#[derive(Debug, Clone, Default)]
pub struct RamageYarnPlugin;

impl Plugin for RamageYarnPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_language.run_if(resource_exists::<Locale>))
            .add_observer(new_runner);
    }
}

/// The language of the Yarn project for the locale: the first language of the locale's chain
/// that matches one of the project's, as [`best_language`] matches (`fr` finds `fr-FR`).
fn yarn_language(locale: &Locale, project: &YarnProject) -> Option<Language> {
    let localizations = project.localizations()?;
    let supported: Vec<String> = localizations
        .supported_languages()
        .map(ToString::to_string)
        .collect();
    let language = pick_language(&locale.chain(), &supported).map(Language::from);
    if language.is_none() {
        warn!(
            "ramage-yarn: the Yarn project has no localization for `{}`",
            locale.language
        );
    }
    language
}

/// Keeps the language of every dialogue runner in step with ramage's [`Locale`]. The line
/// on screen stays as is; the next ones come in the new language.
fn sync_language(
    locale: Res<Locale>,
    project: Option<Res<YarnProject>>,
    mut runners: Query<&mut DialogueRunner>,
) {
    if !locale.is_changed() {
        return;
    }
    let Some(language) = project.and_then(|p| yarn_language(&locale, &p)) else {
        return;
    };
    for mut runner in &mut runners {
        if runner.text_language().as_ref() != Some(&language) {
            runner.set_text_language(language.clone());
        }
    }
}

/// A new runner starts in the locale's language, before its first line.
fn new_runner(
    add: On<Add<DialogueRunner>>,
    locale: Option<Res<Locale>>,
    project: Option<Res<YarnProject>>,
    mut runners: Query<&mut DialogueRunner>,
) {
    let (Some(locale), Some(project)) = (locale, project) else {
        return;
    };
    if let Some(language) = yarn_language(&locale, &project)
        && let Ok(mut runner) = runners.get_mut(add.entity)
        && runner.text_language().as_ref() != Some(&language)
    {
        runner.set_text_language(language);
    }
}

/// The first language of `chain` that matches one of `supported`, spelled as in `supported`.
fn pick_language<'a>(chain: &[&str], supported: &'a [String]) -> Option<&'a str> {
    chain
        .iter()
        .find_map(|language| best_language(language, supported.iter().map(String::as_str)))
}

#[cfg(test)]
mod tests {
    use bevy::platform::collections::HashMap;

    use super::*;

    #[test]
    fn picks_the_closest_yarn_language() {
        let supported = ["en".to_owned(), "fr-FR".to_owned()];
        assert_eq!(pick_language(&["fr"], &supported), Some("fr-FR"));
        assert_eq!(pick_language(&["de", "en-GB"], &supported), Some("en"));
        assert_eq!(pick_language(&["de"], &supported), None);
    }

    #[test]
    fn converts_lines_without_the_character_name() {
        let line = LocalizedLine {
            id: "line:a".into(),
            text: "Merchant: The iron price rises.".into(),
            attributes: vec![
                MarkupAttribute {
                    name: "character".into(),
                    position: 0,
                    length: 10,
                    properties: HashMap::from([("name".to_owned(), "Merchant".into())]),
                    source_position: 0,
                },
                MarkupAttribute {
                    name: "term".into(),
                    position: 14,
                    length: 4,
                    properties: HashMap::from([("term".to_owned(), "iron_price".into())]),
                    source_position: 14,
                },
                MarkupAttribute {
                    name: "pause".into(),
                    position: 30,
                    length: 0,
                    properties: HashMap::from([("pause".to_owned(), MarkupValue::Float(0.5))]),
                    source_position: 30,
                },
            ],
            metadata: vec![],
            assets: Default::default(),
        };
        let (name, marked) = convert_line(&line);
        assert_eq!(name.as_deref(), Some("Merchant"));
        assert_eq!(marked.text(), "The iron price rises.");
        let attributes: Vec<(&str, usize, usize)> = marked
            .attributes()
            .iter()
            .map(|a| (a.name.as_str(), a.position, a.length))
            .collect();
        assert_eq!(attributes, [("term", 4, 4), ("pause", 20, 0)]);
        assert_eq!(
            marked.attributes()[0].value(),
            Some(&Value::String("iron_price".into()))
        );
        assert_eq!(marked.attributes()[1].value(), Some(&Value::Float(0.5)));
    }
}
