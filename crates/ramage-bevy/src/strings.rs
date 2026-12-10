//! Built-in resolver over JSONC string tables (feature `strings-jsonc`), for applications that do
//! not use Fluent: `locales/{lang}/strings.jsonc`, key → string with markup and `{name}`
//! placeholders. See [`ramage_core::strings`].

use bevy::{asset::AssetLoader, prelude::*};
use ramage_core::strings::{StringTable, TableResolver};

use crate::{
    assets::LoadError,
    localization::{LanguageFiles, Locale, Resolver},
};

/// A string table asset.
#[derive(Asset, TypePath, Debug, Clone, Default)]
pub struct StringTableAsset(pub StringTable);

/// Loads [`StringTableAsset`]s.
#[derive(Debug, Default, TypePath)]
pub struct StringTableLoader;

impl AssetLoader for StringTableLoader {
    type Asset = StringTableAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &(),
        _load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<StringTableAsset, LoadError> {
        Ok(StringTableAsset(crate::assets::read_jsonc(reader).await?))
    }

    fn extensions(&self) -> &[&str] {
        &["strings.jsonc"]
    }
}

/// Resolves [`RichText::key`](crate::RichText::key) texts from JSONC string tables, one file
/// (or more) per language. Needs [`RamagePlugin`](crate::RamagePlugin).
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::{prelude::*, strings::RamageStringsPlugin};
/// App::new().add_plugins((
///     DefaultPlugins,
///     RamagePlugin::default().tags("ui/tags.jsonc"),
///     RamageStringsPlugin::new(["locales/{lang}/strings.jsonc"]),
/// ));
/// ```
#[derive(Debug, Clone)]
pub struct RamageStringsPlugin {
    patterns: Vec<String>,
}

impl Default for RamageStringsPlugin {
    fn default() -> Self {
        Self::new(["locales/{lang}/strings.jsonc"])
    }
}

impl RamageStringsPlugin {
    /// The string tables, as path patterns where `{lang}` stands for the language. Tables of
    /// the same language are searched in order.
    pub fn new(patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            patterns: patterns.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Resource)]
struct StringFiles(LanguageFiles<StringTableAsset>);

impl Plugin for RamageStringsPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<StringTableAsset>()
            .register_asset_loader(StringTableLoader)
            .insert_resource(StringFiles(LanguageFiles::new(self.patterns.clone())))
            .add_systems(PreUpdate, update_resolver);
    }
}

fn update_resolver(
    locale: Res<Locale>,
    server: Res<AssetServer>,
    assets: Res<Assets<StringTableAsset>>,
    mut events: MessageReader<AssetEvent<StringTableAsset>>,
    mut files: ResMut<StringFiles>,
    mut resolver: ResMut<Resolver>,
) {
    if !files.0.update(&locale, &server, &assets, &mut events) {
        return;
    }
    let tables = files
        .0
        .files(&assets)
        .into_iter()
        .flat_map(|(_, tables)| tables)
        .map(|table| table.0.clone())
        .collect();
    resolver.set(TableResolver::new(locale.language.clone(), tables));
}
