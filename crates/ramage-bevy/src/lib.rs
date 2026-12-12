#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.svg",
    html_favicon_url = "https://raw.githubusercontent.com/adrien-bon/ramage/main/branding/logo_icon.png"
)]

pub mod assets;
pub mod behaviors;
pub mod events;
mod geometry;
pub mod localization;
pub mod reveal;
pub mod rich_text;
#[cfg(feature = "strings-jsonc")]
pub mod strings;
pub mod visited;

use bevy::{asset::AssetEvent, picking::PickingSystems, prelude::*, ui::UiSystems};

pub use behaviors::{RamageAppExt, TagArgs, TagBehaviors};
pub use events::{TagClicked, TagHovered, TagInfo, TagUnhovered};
pub use localization::{LanguageFiles, Locale, Resolver, best_language};
pub use ramage_core as core;
pub use ramage_core::{ArgValue, Args, TextResolver};
pub use reveal::{Reveal, RevealFinished, RevealReachedTag};
pub use rich_text::{
    AnimatedIcon, PAUSE_BEHAVIOR, RichSpan, RichText, RichTextSource, RichTextState,
};
pub use visited::VisitedTags;

use ramage_core::{
    assets::TagSheet,
    validate::{Severity, check_font_set, check_icon_set, check_tag_sheet},
};

use assets::{
    FontSetAsset, FontSetLoader, IconSetAsset, IconSetLoader, TagSheetAsset, TagSheetLoader,
};

/// Everything needed to use ramage.
pub mod prelude {
    pub use crate::{
        ArgValue, Args, Locale, RamageAppExt, RamageAssets, RamagePlugin, RamageSystems, Reveal,
        RevealFinished, RevealReachedTag, RichText, RichTextSource, TagArgs, TagClicked,
        TagHovered, TagInfo, TagUnhovered, VisitedTags,
    };
    pub use ramage_core::assets::{HexColor, SpanTag, TagDef, TagSheet, TextStyle};
}

/// The ramage plugin: asset loaders, composition of [`RichText`], tag events.
///
/// Needs Bevy's `AssetPlugin`, and `ScenePlugin` for tag behaviors (both are in
/// `DefaultPlugins`).
#[derive(Debug, Clone)]
pub struct RamagePlugin {
    tags: TagSource,
    fonts: Option<String>,
    icons: Option<String>,
}

/// Where the tag sheet comes from.
#[derive(Debug, Clone)]
enum TagSource {
    Path(String),
    Sheet(TagSheet),
    None,
}

impl Default for RamagePlugin {
    /// No tag sheet, font set or icon set: give them with [`RamagePlugin::tags`] (or
    /// [`RamagePlugin::tag_sheet`]), [`RamagePlugin::fonts`] and [`RamagePlugin::icons`].
    /// Without a tag sheet, texts show their content and every tag is unknown (logged once).
    fn default() -> Self {
        Self {
            tags: TagSource::None,
            fonts: None,
            icons: None,
        }
    }
}

impl RamagePlugin {
    /// The tag sheet, font set and icon set at their usual paths, the defaults of
    /// `ramage check`: `ui/tags.jsonc`, `ui/fonts.jsonc` and `ui/icons.jsonc`. All three must
    /// exist; otherwise give the ones the game has with [`RamagePlugin::tags`],
    /// [`RamagePlugin::fonts`] and [`RamagePlugin::icons`].
    ///
    /// ```
    /// # use ramage_bevy::RamagePlugin;
    /// let plugin = RamagePlugin::with_default_paths();
    /// ```
    #[must_use]
    pub fn with_default_paths() -> Self {
        Self::default()
            .tags("ui/tags.jsonc")
            .fonts("ui/fonts.jsonc")
            .icons("ui/icons.jsonc")
    }

    /// The tag sheet, as an asset path (`ui/tags.jsonc` by convention), reloaded when it
    /// changes.
    #[must_use]
    pub fn tags(mut self, path: impl Into<String>) -> Self {
        self.tags = TagSource::Path(path.into());
        self
    }

    /// A tag sheet written in Rust, instead of a file. Its `extends` is ignored: merge sheets
    /// with [`TagSheet::merged_over`] first.
    ///
    /// ```
    /// # use ramage_bevy::{RamagePlugin, core::assets::{TagDef, TagSheet, TextStyle}};
    /// let sheet = TagSheet::default().with(
    ///     "gold",
    ///     TagDef::Style(TextStyle {
    ///         color: Some("#d4a017".into()),
    ///         ..Default::default()
    ///     }),
    /// );
    /// let plugin = RamagePlugin::default().tag_sheet(sheet);
    /// ```
    #[must_use]
    pub fn tag_sheet(mut self, sheet: TagSheet) -> Self {
        self.tags = TagSource::Sheet(sheet);
        self
    }

    /// The font set. Without one, texts use their own [`TextFont`], and bold or italic tags
    /// set the font's weight and style.
    #[must_use]
    pub fn fonts(mut self, path: impl Into<String>) -> Self {
        self.fonts = Some(path.into());
        self
    }

    /// The icon set, needed by `Inline` tags with `"source": "icon"`.
    #[must_use]
    pub fn icons(mut self, path: impl Into<String>) -> Self {
        self.icons = Some(path.into());
        self
    }
}

/// The asset handles ramage composes with. Inserted at startup from the plugin's paths,
/// unless already present.
///
/// Replace a handle to switch assets while the game runs (another theme, for instance): every
/// text is composed again, whether the new asset is already loaded or not.
#[derive(Resource, Reflect, Debug, Clone, Default)]
#[reflect(Resource, Default, Debug, Clone)]
pub struct RamageAssets {
    /// The tag sheet.
    pub tags: Option<Handle<TagSheetAsset>>,
    /// The font set.
    pub fonts: Option<Handle<FontSetAsset>>,
    /// The icon set.
    pub icons: Option<Handle<IconSetAsset>>,
    /// Bumped every time one of these assets is loaded, modified or replaced by another
    /// handle: every text is then composed again.
    pub revision: u64,
}

/// The systems of ramage, to order a game's systems around them.
///
/// | Set | Schedule | Runs | Does |
/// | --- | --- | --- | --- |
/// | `Hover` | `PreUpdate` | after Bevy's `PickingSystems::Hover` | Updates the hovered tags, triggers [`TagHovered`] and [`TagUnhovered`], sets the cursor |
/// | `Reveal` | `PreUpdate` | | Advances every [`Reveal`], triggers [`RevealReachedTag`] and [`RevealFinished`] |
/// | `Animate` | `Update` | | Advances [`AnimatedIcon`]s |
/// | `Compose` | `PostUpdate` | before Bevy's `UiSystems::Prepare` | Follows asset changes, composes the [`RichText`]s that changed, applies [`VisitedTags`] |
/// | `RevealLayout` | `PostUpdate` | after Bevy's `UiSystems::PostLayout` | Hides what a [`Reveal`] does not show yet |
///
/// [`TagClicked`] is triggered by an observer, when Bevy's picking reports the click.
///
/// A change to a [`RichText`], [`Locale`] or [`VisitedTags`] made before `Compose` shows on
/// the same frame; made in `PostUpdate` after it, it shows on the next one:
///
/// ```
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// fn update_prices(mut texts: Query<&mut RichText>) {
///     // ...
/// }
///
/// App::new().add_systems(PostUpdate, update_prices.before(RamageSystems::Compose));
/// ```
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RamageSystems {
    /// Hovered tags, hover events and cursors (`PreUpdate`).
    Hover,
    /// Advancing reveals and their events (`PreUpdate`).
    Reveal,
    /// Animated icons (`Update`).
    Animate,
    /// Composing texts (`PostUpdate`, before the UI layout).
    Compose,
    /// Cutting the layout of revealed texts (`PostUpdate`, after the UI layout).
    RevealLayout,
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
            .init_resource::<VisitedTags>()
            .register_type::<RichText>()
            .register_type::<RichSpan>()
            .register_type::<AnimatedIcon>()
            .register_type::<Reveal>()
            .register_type::<Locale>()
            .register_type::<VisitedTags>()
            .register_type::<RamageAssets>()
            .insert_resource(RamagePaths(self.clone()))
            .configure_sets(PreUpdate, RamageSystems::Hover.after(PickingSystems::Hover))
            .configure_sets(
                PostUpdate,
                RamageSystems::Compose.before(UiSystems::Prepare),
            )
            .configure_sets(
                PostUpdate,
                RamageSystems::RevealLayout.after(UiSystems::PostLayout),
            )
            .add_systems(PreStartup, load_assets)
            .add_systems(
                PostUpdate,
                (
                    track_asset_changes,
                    report_asset_issues,
                    rich_text::compose,
                    visited::refresh_visited,
                )
                    .chain()
                    .in_set(RamageSystems::Compose),
            )
            .add_systems(PreUpdate, events::track_hover.in_set(RamageSystems::Hover))
            // Before `Update`, so that input handled there sees the reveal of the new text.
            .add_systems(PreUpdate, reveal::advance.in_set(RamageSystems::Reveal))
            .add_systems(
                PostUpdate,
                (reveal::apply, reveal::restore)
                    .chain()
                    .in_set(RamageSystems::RevealLayout),
            )
            .add_systems(
                Update,
                rich_text::animate_icons.in_set(RamageSystems::Animate),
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
    mut sheets: ResMut<Assets<TagSheetAsset>>,
) {
    if existing.is_none() {
        let paths = &paths.0;
        let tags = match &paths.tags {
            TagSource::Path(path) => Some(server.load(path.clone())),
            TagSource::Sheet(sheet) => {
                if let Some(base) = &sheet.extends {
                    warn!(
                        "ramage-bevy: `extends: \"{base}\"` is ignored in a tag sheet given in \
                         Rust; merge the sheets with TagSheet::merged_over"
                    );
                }
                Some(sheets.add(TagSheetAsset(sheet.clone())))
            }
            TagSource::None => None,
        };
        commands.insert_resource(RamageAssets {
            tags,
            fonts: paths.fonts.as_ref().map(|p| server.load(p.clone())),
            icons: paths.icons.as_ref().map(|p| server.load(p.clone())),
            revision: 0,
        });
    }
    commands.remove_resource::<RamagePaths>();
}

/// Asset ids of the handles in [`RamageAssets`], to notice when the game replaces one.
type AssetIds = (
    Option<AssetId<TagSheetAsset>>,
    Option<AssetId<FontSetAsset>>,
    Option<AssetId<IconSetAsset>>,
);

/// Bumps [`RamageAssets::revision`] when one of the assets is (re)loaded, or replaced by
/// another handle.
fn track_asset_changes(
    assets: Option<ResMut<RamageAssets>>,
    mut tags: MessageReader<AssetEvent<TagSheetAsset>>,
    mut fonts: MessageReader<AssetEvent<FontSetAsset>>,
    mut icons: MessageReader<AssetEvent<IconSetAsset>>,
    mut seen: Local<Option<AssetIds>>,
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
    let ids = (
        assets.tags.as_ref().map(Handle::id),
        assets.fonts.as_ref().map(Handle::id),
        assets.icons.as_ref().map(Handle::id),
    );
    let replaced = seen.replace(ids).is_some_and(|previous| previous != ids);
    let hit = changed(&mut tags, assets.tags.as_ref())
        | changed(&mut fonts, assets.fonts.as_ref())
        | changed(&mut icons, assets.icons.as_ref());
    if hit || replaced {
        assets.revision += 1;
    }
}

/// Logs the problems of the tag sheet and the font set (unknown font variant or alias, invalid
/// color, behavior not registered...), once per [`RamageAssets::revision`], when every
/// configured asset is loaded. The texts still render: what is wrong is ignored.
fn report_asset_issues(
    data: rich_text::AssetData,
    behaviors: Option<Res<TagBehaviors>>,
    mut reported: Local<Option<u64>>,
) {
    let Some(revision) = data.assets.as_ref().map(|a| a.revision) else {
        return;
    };
    if *reported == Some(revision) {
        return;
    }
    let empty = TagSheet::default();
    let Some(resources) = data.resources(&empty) else {
        return;
    };
    *reported = Some(revision);
    let fonts = resources.fonts.map(|f| &f.data);
    let sheet_issues = check_tag_sheet(resources.tags, fonts)
        .into_iter()
        .map(|(tag, issue)| (format!("tag sheet, [{tag}]"), issue));
    let font_issues = fonts
        .map(check_font_set)
        .unwrap_or_default()
        .into_iter()
        .map(|issue| ("font set".to_owned(), issue));
    let icon_issues = resources
        .icons
        .map(|icons| check_icon_set(&icons.data))
        .unwrap_or_default()
        .into_iter()
        .map(|(icon, issue)| (format!("icon set, `{icon}`"), issue));
    // A `behavior` means Rust code is expected: `pause` is the only one built in.
    let unregistered: Vec<(String, String)> = resources
        .tags
        .tags
        .iter()
        .filter_map(|(tag, def)| Some((tag, def.behavior()?)))
        .filter(|(_, behavior)| {
            !behavior.is_empty()
                && *behavior != PAUSE_BEHAVIOR
                && !behaviors.as_ref().is_some_and(|b| b.contains(behavior))
        })
        .map(|(tag, behavior)| (tag.clone(), behavior.to_owned()))
        .collect();
    for (tag, behavior) in unregistered {
        warn!(
            "ramage-bevy: tag sheet, [{tag}]: no behavior registered under \"{behavior}\" \
             (App::register_tag_behavior or register_tag_bundle)"
        );
    }
    for (place, issue) in sheet_issues.chain(font_issues).chain(icon_issues) {
        match issue.severity {
            Severity::Error => error!("ramage-bevy: {place}: {}", issue.message),
            Severity::Warning => warn!("ramage-bevy: {place}: {}", issue.message),
        }
    }
}
