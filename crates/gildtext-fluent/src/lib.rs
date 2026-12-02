//! Fluent localization for [`gildtext`]: a [`TextResolver`] backed by `fluent-bundle`, and a
//! plugin that loads `.ftl` files for the active [`Locale`] and rebuilds the resolver when the
//! language or the files change.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use gildtext::prelude::*;
//! use gildtext_fluent::GildTextFluent;
//!
//! App::new()
//!     .add_plugins((
//!         DefaultPlugins,
//!         GildTextPlugin::default(),
//!         GildTextFluent::new(["ui.ftl"]),
//!     ))
//!     .insert_resource(Locale::new("fr").with_fallback("en"))
//!     .add_systems(Startup, |mut commands: Commands| {
//!         commands.spawn(RichText::key("iron-price").arg("pct", 18));
//!     });
//! ```
//!
//! Markup goes through Fluent untouched: `[b]{ $count }[/b]` is fine, `{ }` belongs to Fluent
//! and `[ ]` to gildtext. String arguments are escaped by gildtext before they reach Fluent,
//! so a player named `[b]Ada[/b]` is shown as written.

use std::sync::Arc;

use bevy::{asset::AssetLoader, prelude::*};
use fluent_bundle::{
    FluentArgs, FluentError, FluentResource, FluentValue, concurrent::FluentBundle,
};
use gildtext::{ArgValue, Args, LanguageFiles, Locale, Resolver, TextResolver};
use unic_langid::LanguageIdentifier;

/// A parsed `.ftl` file.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct FtlAsset(pub Arc<FluentResource>);

/// Error while loading a `.ftl` file.
#[derive(Debug, thiserror::Error)]
pub enum FtlError {
    /// The file could not be read.
    #[error("cannot read the file: {0}")]
    Io(#[from] std::io::Error),
    /// The file is not UTF-8.
    #[error("the file is not UTF-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

/// Loads [`FtlAsset`]s. Syntax errors are logged; the entries that parse are kept.
#[derive(Debug, Default, TypePath)]
pub struct FtlLoader;

impl AssetLoader for FtlLoader {
    type Asset = FtlAsset;
    type Settings = ();
    type Error = FtlError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &(),
        load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<FtlAsset, FtlError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let source = String::from_utf8(bytes)?;
        let resource = FluentResource::try_new(source).unwrap_or_else(|(resource, errors)| {
            for error in errors {
                warn!("{}: invalid Fluent: {error}", load_context.path());
            }
            resource
        });
        Ok(FtlAsset(Arc::new(resource)))
    }

    fn extensions(&self) -> &[&str] {
        &["ftl"]
    }
}

/// A [`TextResolver`] over Fluent bundles: the active language first, then its fallbacks.
///
/// Keys are message ids (`iron-price`) or message attributes (`iron-price.tooltip`).
pub struct FluentResolver {
    language: String,
    bundles: Vec<FluentBundle<Arc<FluentResource>>>,
}

impl std::fmt::Debug for FluentResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FluentResolver")
            .field("language", &self.language)
            .field("bundles", &self.bundles.len())
            .finish()
    }
}

impl FluentResolver {
    /// A resolver for `languages` (active language first), each with its resources. Messages
    /// defined twice in one language keep their first definition.
    pub fn new<'a>(
        languages: impl IntoIterator<Item = (&'a str, Vec<Arc<FluentResource>>)>,
    ) -> Self {
        let mut active = None;
        let bundles = languages
            .into_iter()
            .map(|(language, resources)| {
                active.get_or_insert_with(|| language.to_owned());
                let id: LanguageIdentifier = language.parse().unwrap_or_else(|_| {
                    warn!("gildtext-fluent: invalid language identifier `{language}`");
                    LanguageIdentifier::default()
                });
                let mut bundle = FluentBundle::new_concurrent(vec![id]);
                // Unicode isolation marks around arguments would end up in the displayed text.
                bundle.set_use_isolating(false);
                for resource in resources {
                    if let Err(errors) = bundle.add_resource(resource) {
                        for error in errors {
                            warn!("gildtext-fluent: {language}: {error}");
                        }
                    }
                }
                bundle
            })
            .collect();
        Self {
            language: active.unwrap_or_default(),
            bundles,
        }
    }

    /// Formats a message in one bundle, errors logged.
    fn format(
        bundle: &FluentBundle<Arc<FluentResource>>,
        key: &str,
        args: &FluentArgs,
    ) -> Option<String> {
        let (id, attribute) = match key.split_once('.') {
            Some((id, attribute)) => (id, Some(attribute)),
            None => (key, None),
        };
        let message = bundle.get_message(id)?;
        let pattern = match attribute {
            Some(attribute) => message.get_attribute(attribute)?.value(),
            None => message.value()?,
        };
        let mut errors: Vec<FluentError> = Vec::new();
        let text = bundle.format_pattern(pattern, Some(args), &mut errors);
        for error in errors {
            warn!("gildtext-fluent: `{key}`: {error}");
        }
        Some(text.into_owned())
    }
}

fn fluent_args(args: &Args) -> FluentArgs<'_> {
    let mut fluent = FluentArgs::with_capacity(args.iter().count());
    for (name, value) in args.iter() {
        let value = match value {
            ArgValue::String(s) => FluentValue::from(s.as_str()),
            ArgValue::Number(n) => FluentValue::from(*n),
        };
        fluent.set(name, value);
    }
    fluent
}

impl TextResolver for FluentResolver {
    fn resolve(&self, key: &str, args: &Args) -> Option<String> {
        let args = fluent_args(args);
        self.bundles
            .iter()
            .find_map(|bundle| Self::format(bundle, key, &args))
    }

    fn revision(&self) -> u64 {
        0
    }

    fn language(&self) -> Option<&str> {
        Some(&self.language)
    }
}

/// Loads `.ftl` files for the active [`Locale`] (and its fallbacks) and installs a
/// [`FluentResolver`]. Needs [`GildTextPlugin`](gildtext::GildTextPlugin).
#[derive(Debug, Clone)]
pub struct GildTextFluent {
    dir: String,
    files: Vec<String>,
}

impl GildTextFluent {
    /// The Fluent files of each language, relative to `<dir>/<language>/` (`dir` is `locales`
    /// unless changed with [`GildTextFluent::dir`]).
    pub fn new(files: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            dir: "locales".into(),
            files: files.into_iter().map(Into::into).collect(),
        }
    }

    /// The folder holding one sub-folder per language.
    pub fn dir(mut self, dir: impl Into<String>) -> Self {
        self.dir = dir.into();
        self
    }
}

#[derive(Resource)]
struct FluentFiles(LanguageFiles<FtlAsset>);

impl Plugin for GildTextFluent {
    fn build(&self, app: &mut App) {
        let dir = self.dir.trim_end_matches('/');
        let patterns = self
            .files
            .iter()
            .map(|file| format!("{dir}/{{lang}}/{file}"));
        app.init_asset::<FtlAsset>()
            .register_asset_loader(FtlLoader)
            .insert_resource(FluentFiles(LanguageFiles::new(patterns)))
            .add_systems(PreUpdate, update_resolver);
    }
}

fn update_resolver(
    locale: Res<Locale>,
    server: Res<AssetServer>,
    assets: Res<Assets<FtlAsset>>,
    mut events: MessageReader<AssetEvent<FtlAsset>>,
    mut files: ResMut<FluentFiles>,
    mut resolver: ResMut<Resolver>,
) {
    if !files.0.update(&locale, &server, &assets, &mut events) {
        return;
    }
    let languages = files.0.files(&assets).into_iter().map(|(language, files)| {
        let resources = files.into_iter().map(|file| file.0.clone()).collect();
        (language, resources)
    });
    resolver.set(FluentResolver::new(languages));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolver(sources: &[(&'static str, &str)]) -> FluentResolver {
        FluentResolver::new(sources.iter().map(|(language, source)| {
            let resource = FluentResource::try_new(source.to_string()).expect("valid Fluent");
            (*language, vec![Arc::new(resource)])
        }))
    }

    const EN: &str = "stock = { $count ->\n    [one] [b]One[/b] crate left.\n   *[other] [b]{ $count }[/b] crates left.\n}\nhello = Hello, { $name }!\n    .tooltip = [b]Greeting[/b]\nonly-en = English only\n";
    const FR: &str = "stock = { $count ->\n    [one] Il reste [b]{ $count }[/b] caisse.\n   *[other] Il reste [b]{ $count }[/b] caisses.\n}\nhello = Bonjour, { $name } !\n";

    #[test]
    fn plurals_follow_the_language() {
        let en = resolver(&[("en", EN)]);
        let fr = resolver(&[("fr", FR)]);
        let count = |n: u32| Args::new().with("count", n);
        assert_eq!(
            en.resolve("stock", &count(1)).unwrap(),
            "[b]One[/b] crate left."
        );
        assert_eq!(
            en.resolve("stock", &count(0)).unwrap(),
            "[b]0[/b] crates left."
        );
        assert_eq!(
            en.resolve("stock", &count(5)).unwrap(),
            "[b]5[/b] crates left."
        );
        // In French, 0 and 1 are both singular.
        assert_eq!(
            fr.resolve("stock", &count(0)).unwrap(),
            "Il reste [b]0[/b] caisse."
        );
        assert_eq!(
            fr.resolve("stock", &count(2)).unwrap(),
            "Il reste [b]2[/b] caisses."
        );
    }

    #[test]
    fn falls_back_and_reads_attributes() {
        let fr = resolver(&[("fr", FR), ("en", EN)]);
        let args = Args::new().with("name", "Ada");
        assert_eq!(fr.resolve("hello", &args).unwrap(), "Bonjour, Ada !");
        assert_eq!(fr.resolve("only-en", &args).unwrap(), "English only");
        assert_eq!(
            fr.resolve("hello.tooltip", &args).unwrap(),
            "[b]Greeting[/b]"
        );
        assert_eq!(fr.resolve("missing", &args), None);
        assert_eq!(fr.language(), Some("fr"));
    }

    #[test]
    fn escaped_arguments_cannot_inject_tags() {
        let en = resolver(&[("en", EN)]);
        let args = Args::new().with("name", "[b]Mallory[/b]").escaped();
        let text = en.resolve("hello", &args).unwrap();
        let marked = gildtext::core::parse(&text).unwrap();
        assert_eq!(marked.text(), "Hello, [b]Mallory[/b]!");
        assert!(marked.attributes().is_empty());
    }
}
