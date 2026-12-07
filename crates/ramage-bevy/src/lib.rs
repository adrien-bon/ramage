//! Data-driven rich text for Bevy UI.
//!
//! Add [`RamagePlugin`], then spawn [`RichText`] entities. What tags do (style, tooltip,
//! inline icon, custom behavior) is described by a tag sheet, fonts and icons by two other RON
//! files; all three are assets, reloaded when they change on disk (with Bevy's
//! `file_watcher` feature).
//!
//! ```no_run
//! use bevy::prelude::*;
//! use ramage_bevy::prelude::*;
//!
//! fn main() {
//!     App::new()
//!         .add_plugins((
//!             DefaultPlugins,
//!             RamagePlugin::default()
//!                 .tags("ui/tags.ron")
//!                 .fonts("ui/fonts.ron")
//!                 .icons("ui/icons.ron"),
//!         ))
//!         .add_systems(Startup, setup)
//!         .add_observer(|event: On<TagEvent>| info!("{:?} {}", event.kind, event.name))
//!         .run();
//! }
//!
//! fn setup(mut commands: Commands) {
//!     commands.spawn(Camera2d);
//!     commands.spawn(RichText::literal("The [term=iron_price]iron[/term] price rises"));
//! }
//! ```

pub mod assets;
pub mod behaviors;
pub mod events;
mod geometry;
pub mod localization;
pub mod reveal;
pub mod rich_text;
#[cfg(feature = "strings-ron")]
pub mod strings;

use bevy::{asset::AssetEvent, picking::PickingSystems, prelude::*, ui::UiSystems};

pub use behaviors::{RamageAppExt, TagArgs, TagBehaviors};
pub use events::{TagEvent, TagEventKind};
pub use localization::{LanguageFiles, Locale, Resolver};
pub use ramage_core as core;
pub use ramage_core::{ArgValue, Args, TextResolver};
pub use reveal::{Reveal, RevealFinished};
pub use rich_text::{PAUSE_BEHAVIOR, RichSpan, RichText, RichTextSource, RichTextState};

use ramage_core::{
    assets::TagSheet,
    validate::{Severity, check_font_set, check_tag_sheet},
};

use assets::{
    FontSetAsset, FontSetLoader, IconSetAsset, IconSetLoader, TagSheetAsset, TagSheetLoader,
};

/// Everything needed to use ramage.
pub mod prelude {
    pub use crate::{
        Locale, RamageAppExt, RamagePlugin, Reveal, RevealFinished, RichText, TagArgs, TagEvent,
        TagEventKind,
    };
    pub use bevy::scene::bsn;
}

/// The ramage plugin: asset loaders, composition of [`RichText`], tag events.
///
/// Needs Bevy's `AssetPlugin`, and `ScenePlugin` for custom tag behaviors (both are in
/// `DefaultPlugins`).
#[derive(Debug, Clone)]
pub struct RamagePlugin {
    tags: Option<String>,
    fonts: Option<String>,
    icons: Option<String>,
}

impl Default for RamagePlugin {
    fn default() -> Self {
        Self {
            tags: Some("ui/tags.ron".into()),
            fonts: None,
            icons: None,
        }
    }
}

impl RamagePlugin {
    /// The tag sheet (default `ui/tags.ron`).
    pub fn tags(mut self, path: impl Into<String>) -> Self {
        self.tags = Some(path.into());
        self
    }

    /// The font set. Without one, texts use their own [`TextFont`], and bold or italic tags
    /// set the font's weight and style.
    pub fn fonts(mut self, path: impl Into<String>) -> Self {
        self.fonts = Some(path.into());
        self
    }

    /// The icon set, needed by `Inline(source: Icon)` tags.
    pub fn icons(mut self, path: impl Into<String>) -> Self {
        self.icons = Some(path.into());
        self
    }
}

/// The asset handles ramage composes with. Inserted at startup from the plugin's paths,
/// unless already present.
#[derive(Resource, Debug, Clone, Default)]
pub struct RamageAssets {
    /// The tag sheet.
    pub tags: Option<Handle<TagSheetAsset>>,
    /// The font set.
    pub fonts: Option<Handle<FontSetAsset>>,
    /// The icon set.
    pub icons: Option<Handle<IconSetAsset>>,
    /// Bumped every time one of these assets is loaded or modified: every text is then
    /// composed again.
    pub revision: u64,
}

/// Paths given to the plugin, used by the startup system.
#[derive(Resource, Clone)]
struct RamagePaths(RamagePlugin);

impl Plugin for RamagePlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<TagSheetAsset>()
            .init_asset::<FontSetAsset>()
            .init_asset::<IconSetAsset>()
            .register_asset_loader(TagSheetLoader)
            .register_asset_loader(FontSetLoader)
            .register_asset_loader(IconSetLoader)
            .init_resource::<TagBehaviors>()
            .init_resource::<Locale>()
            .init_resource::<Resolver>()
            .insert_resource(RamagePaths(self.clone()))
            .add_systems(PreStartup, load_assets)
            .add_systems(
                PostUpdate,
                (track_asset_changes, report_asset_issues, rich_text::compose)
                    .chain()
                    .before(UiSystems::Prepare),
            )
            .add_systems(PreUpdate, events::track_hover.after(PickingSystems::Hover))
            // Before `Update`, so that input handled there sees the reveal of the new text.
            .add_systems(PreUpdate, reveal::advance)
            .add_systems(
                PostUpdate,
                (reveal::apply, reveal::restore)
                    .chain()
                    .after(UiSystems::PostLayout),
            )
            .add_observer(events::on_click)
            .add_observer(rich_text::on_remove);
    }
}

fn load_assets(
    mut commands: Commands,
    paths: Res<RamagePaths>,
    existing: Option<Res<RamageAssets>>,
    server: Res<AssetServer>,
) {
    if existing.is_none() {
        let paths = &paths.0;
        commands.insert_resource(RamageAssets {
            tags: paths.tags.as_ref().map(|p| server.load(p.clone())),
            fonts: paths.fonts.as_ref().map(|p| server.load(p.clone())),
            icons: paths.icons.as_ref().map(|p| server.load(p.clone())),
            revision: 0,
        });
    }
    commands.remove_resource::<RamagePaths>();
}

/// Bumps [`RamageAssets::revision`] when one of the assets is (re)loaded.
fn track_asset_changes(
    assets: Option<ResMut<RamageAssets>>,
    mut tags: MessageReader<AssetEvent<TagSheetAsset>>,
    mut fonts: MessageReader<AssetEvent<FontSetAsset>>,
    mut icons: MessageReader<AssetEvent<IconSetAsset>>,
) {
    fn changed<A: Asset>(
        reader: &mut MessageReader<AssetEvent<A>>,
        handle: Option<&Handle<A>>,
    ) -> bool {
        let mut hit = false;
        for event in reader.read() {
            if let (
                AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id },
                Some(handle),
            ) = (event, handle)
                && *id == handle.id()
            {
                hit = true;
            }
        }
        hit
    }
    let Some(mut assets) = assets else {
        return;
    };
    let hit = changed(&mut tags, assets.tags.as_ref())
        | changed(&mut fonts, assets.fonts.as_ref())
        | changed(&mut icons, assets.icons.as_ref());
    if hit {
        assets.revision += 1;
    }
}

/// Logs the problems of the tag sheet and the font set (unknown font variant or alias, invalid
/// color...), once per [`RamageAssets::revision`], when every configured asset is loaded. The
/// texts still render: what is wrong is ignored.
fn report_asset_issues(
    assets: Option<Res<RamageAssets>>,
    server: Res<AssetServer>,
    tag_sheets: Res<Assets<TagSheetAsset>>,
    font_sets: Res<Assets<FontSetAsset>>,
    icon_sets: Res<Assets<IconSetAsset>>,
    mut reported: Local<Option<u64>>,
) {
    let Some(assets) = assets else {
        return;
    };
    if *reported == Some(assets.revision) {
        return;
    }
    let empty = TagSheet::default();
    let Some(resources) = rich_text::resources(
        &assets,
        &server,
        &tag_sheets,
        &font_sets,
        &icon_sets,
        &empty,
    ) else {
        return;
    };
    *reported = Some(assets.revision);
    let fonts = resources.fonts.map(|f| &f.data);
    let sheet_issues = check_tag_sheet(resources.tags, fonts)
        .into_iter()
        .map(|(tag, issue)| (format!("tag sheet, [{tag}]"), issue));
    let font_issues = fonts
        .map(check_font_set)
        .unwrap_or_default()
        .into_iter()
        .map(|issue| ("font set".to_owned(), issue));
    for (place, issue) in sheet_issues.chain(font_issues) {
        match issue.severity {
            Severity::Error => error!("ramage-bevy: {place}: {}", issue.message),
            Severity::Warning => warn!("ramage-bevy: {place}: {}", issue.message),
        }
    }
}
