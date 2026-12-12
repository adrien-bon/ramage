//! Fluent localization for [`ramage_bevy`]: a [`TextResolver`] backed by `fluent-bundle`, and a
//! plugin that loads `.ftl` files for the active [`Locale`] and rebuilds the resolver when the
//! language or the files change.
//!
//! ```no_run
//! use bevy::prelude::*;
//! use ramage_bevy::prelude::*;
//! use ramage_fluent::RamageFluentPlugin;
//!
//! App::new()
//!     .add_plugins((
//!         DefaultPlugins,
//!         RamagePlugin::default().tags("ui/tags.jsonc"),
//!         RamageFluentPlugin::new(["locales/{lang}/ui.ftl"]),
//!     ))
//!     .insert_resource(Locale::new("fr").with_fallback("en"))
//!     .add_systems(Startup, |mut commands: Commands| {
//!         commands.spawn(RichText::key_with("iron-price", Args::new().with("pct", 18)));
//!     });
//! ```
//!
//! Markup goes through Fluent untouched: `[b]{ $count }[/b]` is fine, `{ }` belongs to Fluent
//! and `[ ]` to ramage. String arguments are escaped by ramage before they reach Fluent,
//! so a player named `[b]Ada[/b]` is shown as written.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.svg",
    html_favicon_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.png"
)]

use std::sync::Arc;

use bevy::{asset::AssetLoader, prelude::*};
use fluent_bundle::{
    FluentArgs, FluentError, FluentResource, FluentValue, concurrent::FluentBundle,
};
use ramage_bevy::{ArgValue, Args, LanguageFiles, Locale, Resolver, TextResolver};
use unic_langid::LanguageIdentifier;

/// A parsed `.ftl` file.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct FtlAsset(pub Arc<FluentResource>);

/// Error while loading a `.ftl` file.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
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
    /// defined twice in one language keep their first definition. [`RamageFluentPlugin`]
    /// builds one from the `.ftl` files of the [`Locale`]; build one directly to test messages.
    ///
    /// ```
    /// use std::sync::Arc;
    /// use fluent_bundle::FluentResource;
    /// use ramage_bevy::{Args, TextResolver};
    /// use ramage_fluent::FluentResolver;
    ///
    /// let ftl = |source: &str| Arc::new(FluentResource::try_new(source.to_owned()).unwrap());
    /// let resolver = FluentResolver::new([
    ///     ("fr", vec![ftl("stock = Il reste [b]{ $n }[/b] caisses.")]),
    ///     ("en", vec![ftl("stock = [b]{ $n }[/b] crates left.\nbye = Bye")]),
    /// ]);
    /// let args = Args::new().with("n", 3);
    /// assert_eq!(resolver.resolve("stock", &args).unwrap(), "Il reste [b]3[/b] caisses.");
    /// assert_eq!(resolver.resolve("bye", &args).unwrap(), "Bye");
    /// ```
    pub fn new<'a>(
        languages: impl IntoIterator<Item = (&'a str, Vec<Arc<FluentResource>>)>,
    ) -> Self {
        let mut active = None;
        let bundles = languages
            .into_iter()
            .map(|(language, resources)| {
                active.get_or_insert_with(|| language.to_owned());
                let id: LanguageIdentifier = language.parse().unwrap_or_else(|_| {
                    warn!("ramage-fluent: invalid language identifier `{language}`");
                    LanguageIdentifier::default()
                });
                let mut bundle = FluentBundle::new_concurrent(vec![id]);
                // Unicode isolation marks around arguments would end up in the displayed text.
                bundle.set_use_isolating(false);
                for resource in resources {
                    if let Err(errors) = bundle.add_resource(resource) {
                        for error in errors {
                            warn!("ramage-fluent: {language}: {error}");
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

    /// The active language: the first one the resolver was built with.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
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
            warn!("ramage-fluent: `{key}`: {error}");
        }
        Some(text.into_owned())
    }
}

fn fluent_args(args: &Args) -> FluentArgs<'_> {
    let mut fluent = FluentArgs::with_capacity(args.len());
    for (name, value) in args.iter() {
        let value = match value {
            ArgValue::String(s) => FluentValue::from(s.as_str()),
            // Fluent numbers are `f64`: an integer they cannot hold exactly goes as text.
            ArgValue::Integer(i) if i.unsigned_abs() <= 1 << f64::MANTISSA_DIGITS => {
                FluentValue::from(*i)
            }
            ArgValue::Integer(i) => FluentValue::from(i.to_string()),
            ArgValue::Number(n) => FluentValue::from(*n),
            ArgValue::Bool(b) => FluentValue::from(if *b { "true" } else { "false" }),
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
}

/// Loads `.ftl` files for the active [`Locale`] (and its fallbacks) and installs a
/// [`FluentResolver`]. Needs [`RamagePlugin`](ramage_bevy::RamagePlugin).
#[derive(Debug, Clone)]
pub struct RamageFluentPlugin {
    patterns: Vec<String>,
}

impl Default for RamageFluentPlugin {
    fn default() -> Self {
        Self::new(["locales/{lang}/ui.ftl"])
    }
}

impl RamageFluentPlugin {
    /// The Fluent files, as path patterns where `{lang}` stands for the language:
    /// `locales/{lang}/ui.ftl`. Files of the same language are searched in order.
    pub fn new(patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            patterns: patterns.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Resource)]
struct FluentFiles(LanguageFiles<FtlAsset>);

impl Plugin for RamageFluentPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<FtlAsset>()
            .register_asset_loader(FtlLoader)
            .insert_resource(FluentFiles(LanguageFiles::new(self.patterns.clone())))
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
        assert_eq!(fr.language(), "fr");
    }

    #[test]
    fn integers_and_booleans_reach_fluent() {
        let en = resolver(&[(
            "en",
            "big = { $n }\ndoor = { $open ->\n    [true] Open\n   *[false] Closed\n}\n",
        )]);
        let big = (1u64 << 53) + 1;
        assert_eq!(
            en.resolve("big", &Args::new().with("n", big)).unwrap(),
            big.to_string()
        );
        assert_eq!(
            en.resolve("door", &Args::new().with("open", true)).unwrap(),
            "Open"
        );
        assert_eq!(
            en.resolve("door", &Args::new().with("open", false))
                .unwrap(),
            "Closed"
        );
    }

    #[test]
    fn escaped_arguments_cannot_inject_tags() {
        let en = resolver(&[("en", EN)]);
        let args = Args::new()
            .with("name", "[b]Mallory[/b]")
            .escaped()
            .into_owned();
        let text = en.resolve("hello", &args).unwrap();
        let marked = ramage_bevy::core::parse(&text).unwrap();
        assert_eq!(marked.text(), "Hello, [b]Mallory[/b]!");
        assert!(marked.attributes().is_empty());
    }
}
