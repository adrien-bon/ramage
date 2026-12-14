//! The `RichText` component and its composition into Bevy text spans.

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    text::{FontSource, RemSize},
    ui::ComputedUiRenderTargetInfo,
};
use ramage_core::{
    ArgValue, Args, Attribute, MarkedText, Segment,
    assets::{
        self as data, Cursor, FontRef, FontVariant, HexColor, IconTint, Size, TagDef, TagSheet,
    },
};

use crate::{
    RamageAssets,
    assets::{FontSetAsset, IconAsset, IconSetAsset, TagSheetAsset},
    behaviors::{TagArgs, TagBehaviors},
    events::{TagInfo, TagUnhovered},
    geometry::Geometry,
    localization::{Locale, Resolver, best_language},
    visited::VisitedTags,
};

/// Rich text: put it on a UI entity, it becomes a [`Text`] whose spans are built from the
/// markup and the tag sheet.
///
/// The entity's own [`TextFont`] and [`TextColor`] are the base style; tags apply on top.
///
/// The text is either written in the code ([`RichText::literal`], or [`RichText::plain`] for
/// text without markup), looked up by key in the active language ([`RichText::key`], through
/// the [`Resolver`]), or already parsed ([`RichText::attributed`]). Arguments are added with
/// [`RichText::with`].
///
/// Spawn it in a scene, written with `bsn!`:
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// # fn setup(mut commands: Commands) {
/// commands.spawn_scene(bsn! {
///     RichText::literal("The [term=iron_price]iron[/term] price rises[icon=iron/]")
///     TextFont { font_size: FontSize::Px(24.0) }
/// });
/// # }
/// ```
///
/// It is an ordinary component: `commands.spawn(RichText::literal("…"))` works too. The
/// default is an empty literal text.
///
/// The spans are children of the entity, kept in step with the text: give the entity no other
/// children.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component, Default, Debug, Clone, PartialEq)]
#[require(Text, RichTextState)]
pub struct RichText {
    source: RichTextSource,
}

impl Default for RichText {
    /// An empty literal text: nothing to compose.
    fn default() -> Self {
        Self::literal("")
    }
}

/// Where the content of a [`RichText`] comes from.
///
/// Reflected as an opaque value: its parts come from `ramage-core`, which does not depend on
/// Bevy.
#[derive(Reflect, Debug, Clone, PartialEq)]
#[reflect(opaque)]
#[reflect(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RichTextSource {
    /// A string with markup, parsed by ramage.
    Literal {
        /// The string, with `{name}` placeholders if it has arguments.
        text: String,
        /// Arguments; string values are escaped before insertion, so they cannot inject tags.
        args: Args,
    },
    /// A string shown as written: brackets are not markup.
    Plain(String),
    /// A localized string, resolved by the [`Resolver`] in the active language, then parsed.
    Key {
        /// Message key.
        key: String,
        /// Arguments; string values are escaped before resolution, so they cannot inject tags.
        args: Args,
    },
    /// A text already parsed elsewhere (Yarn Spinner lines).
    Attributed(MarkedText),
}

impl RichText {
    /// A string with markup. Its `{name}` placeholders are replaced by the arguments given
    /// with [`RichText::with`]; placeholders without an argument, and braces of a text without
    /// arguments, are left as written.
    pub fn literal(text: impl Into<String>) -> Self {
        Self {
            source: RichTextSource::Literal {
                text: text.into(),
                args: Args::new(),
            },
        }
    }

    /// A string shown as written, without markup: for a player name, a file path, anything
    /// that may contain brackets.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            source: RichTextSource::Plain(text.into()),
        }
    }

    /// A localized string, looked up by key in the active language. Its arguments are given
    /// with [`RichText::with`].
    pub fn key(key: impl Into<String>) -> Self {
        Self {
            source: RichTextSource::Key {
                key: key.into(),
                args: Args::new(),
            },
        }
    }

    /// A text already parsed: plain text plus attributes.
    #[must_use]
    pub fn attributed(text: MarkedText) -> Self {
        Self {
            source: RichTextSource::Attributed(text),
        }
    }

    /// Adds (or replaces) an argument of a literal or key text. String values are escaped
    /// before they reach the text or the localization engine, so that they cannot inject tags:
    ///
    /// ```
    /// # use ramage_bevy::RichText;
    /// let player = "[b]Mallory[/b]";
    /// let welcome = RichText::literal("Welcome, [b]{name}[/b]!").with("name", player);
    /// let greeting = RichText::key("greeting").with("name", "Ada").with("gold", 42);
    /// ```
    ///
    /// Plain and attributed texts have no arguments: there, the argument is ignored, with a
    /// warning.
    #[must_use]
    pub fn with(mut self, name: impl Into<String>, value: impl Into<ArgValue>) -> Self {
        match self.args_mut() {
            Some(args) => args.set(name, value),
            None => warn!(
                "ramage-bevy: argument `{}` ignored: plain and attributed texts have no arguments",
                name.into()
            ),
        }
        self
    }

    /// The source of the text.
    #[must_use]
    pub fn source(&self) -> &RichTextSource {
        &self.source
    }

    /// The arguments of a literal or key text, to change them in place; `None` for plain and
    /// attributed texts. The text is composed again only if a value actually changed:
    ///
    /// ```
    /// # use ramage_bevy::RichText;
    /// let mut text = RichText::key("stock").with("count", 3);
    /// if let Some(args) = text.args_mut() {
    ///     args.set("count", 2);
    /// }
    /// assert!(RichText::plain("x").args_mut().is_none());
    /// ```
    pub fn args_mut(&mut self) -> Option<&mut Args> {
        match &mut self.source {
            RichTextSource::Literal { args, .. } | RichTextSource::Key { args, .. } => Some(args),
            _ => None,
        }
    }
}

impl From<RichTextSource> for RichText {
    fn from(source: RichTextSource) -> Self {
        Self { source }
    }
}

/// Composition state of a [`RichText`], managed by ramage: required by [`RichText`], read it to
/// know what was composed.
///
/// ```
/// # use bevy::prelude::*;
/// # use ramage_bevy::RichTextState;
/// fn log_points(texts: Query<(Entity, &RichTextState), Changed<RichTextState>>) {
///     for (entity, state) in &texts {
///         if state.is_composed() {
///             // `[pause=0.5/]`, `[sound=bell/]`...: the self-closing span tags, in order.
///             for point in state.points() {
///                 info!("{entity}: [{}] at {}", point.name, point.position);
///             }
///         }
///     }
/// }
/// ```
#[derive(Component, Debug, Default)]
pub struct RichTextState {
    /// [`RamageAssets::revision`] this text was composed with, if composed.
    revision: Option<u64>,
    /// Language this text was composed in.
    language: Option<String>,
    /// [`Resolver::version`] a key text was resolved with.
    resolver: Option<(u64, u64)>,
    /// Spans (and inline images) spawned for the text, with what they show.
    spans: Vec<(Entity, SpanSpec)>,
    /// Interactive zones (span tags that react to the pointer), by index.
    pub(crate) zones: Vec<Zone>,
    /// Zones under a pointer.
    pub(crate) hovered: Vec<usize>,
    /// Self-closing span tags (pauses...), for the revealer.
    pub(crate) points: Vec<Attribute>,
    /// Spans whose look depends on hovered or visited zones.
    pub(crate) looks: Vec<DynamicLook>,
    /// The composed text.
    marked: MarkedText,
    /// What the revealer shows, in order.
    pub(crate) timeline: Timeline,
    /// Bumped when the content of the text changes (not on a mere recomposition after a
    /// language, style or asset change): a running reveal starts over.
    pub(crate) content: u64,
    /// Whether an inline image is sized from the viewport: composed again when it changes.
    viewport_icons: bool,
    /// The source this text was last composed from: setting the same source again (an
    /// unchanged argument, for instance) composes nothing.
    source: Option<RichTextSource>,
}

/// The reveal order of a composed text: text spans (one unit per grapheme), inline images
/// (one unit each) and pauses.
#[derive(Debug, Default, Clone)]
pub(crate) struct Timeline {
    /// Spans and images: entity, first unit, number of units.
    pub(crate) items: Vec<(Entity, usize, usize)>,
    /// Pauses: unit after which to pause, and for how long (seconds).
    pub(crate) pauses: Vec<(usize, f32)>,
    /// Self-closing span tags: unit at which they are reached, index in
    /// [`RichTextState::points`].
    pub(crate) marks: Vec<(usize, usize)>,
    /// Total number of units.
    pub(crate) units: usize,
}

/// Name of the behavior the revealer treats as a pause: `"pause": { "span": {
/// "behavior": "pause" } }` in the tag sheet, `[pause=0.5/]` in a text (seconds; 0.5 when omitted).
pub const PAUSE_BEHAVIOR: &str = "pause";

impl RichTextState {
    /// Whether the text has been composed at least once.
    #[must_use]
    pub fn is_composed(&self) -> bool {
        self.revision.is_some()
    }

    /// The text as last composed (tags removed, attributes kept).
    #[must_use]
    pub fn marked(&self) -> &MarkedText {
        &self.marked
    }

    /// Self-closing span tags, with their grapheme position.
    #[must_use]
    pub fn points(&self) -> &[Attribute] {
        &self.points
    }
}

/// An interactive zone: the spans covered by one interactive span tag.
#[derive(Debug, Clone)]
pub(crate) struct Zone {
    pub(crate) attribute: Attribute,
    /// The tag's main value as text, formatted once: events and [`VisitedTags`] use it.
    pub(crate) value: Option<String>,
    pub(crate) on_hover: Option<String>,
    pub(crate) on_click: Option<String>,
    pub(crate) cursor: Option<Cursor>,
    pub(crate) spans: Vec<Entity>,
    /// Style added while the zone is hovered.
    pub(crate) hover_style: Option<data::TextStyle>,
    /// Style added while the tag is marked in [`VisitedTags`].
    pub(crate) visited_style: Option<data::TextStyle>,
    /// Whether the tag is marked in [`VisitedTags`] (only tracked with a `visited_style`).
    pub(crate) visited: bool,
    /// Indices of its spans in [`RichTextState::looks`].
    pub(crate) looks: Vec<usize>,
}

impl Zone {
    /// Whether the zone's tag is marked in `visited`.
    pub(crate) fn is_visited(&self, visited: &VisitedTags) -> bool {
        visited.is_visited_key(
            &self.attribute.name,
            self.value.as_deref().unwrap_or_default(),
        )
    }
}

/// What a span looks like without changing the layout: what hover and visited styles can
/// change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    color: Color,
    underline: bool,
    strikethrough: bool,
    background: Option<Color>,
}

impl Look {
    fn new(color: Color) -> Self {
        Self {
            color,
            underline: false,
            strikethrough: false,
            background: None,
        }
    }

    fn apply(&mut self, style: &data::TextStyle) {
        // Invalid colors are reported when the tag sheet loads, and ignored here.
        if let Some(color) = style.color.as_ref().and_then(color) {
            self.color = color;
        }
        if let Some(underline) = style.underline {
            self.underline = underline;
        }
        if let Some(strikethrough) = style.strikethrough {
            self.strikethrough = strikethrough;
        }
        if let Some(background) = style.background.as_ref().and_then(color) {
            self.background = Some(background);
        }
    }

    /// Sets the color on an inline image tinted with the text color (`tint: "text"`),
    /// keeping the frame it shows.
    fn tint(self, image: &mut EntityCommands) {
        image.queue_silenced(move |mut entity: EntityWorldMut| {
            if let Some(mut image) = entity.get_mut::<InlineImage>() {
                image.color = self.color;
            }
        });
    }

    /// Sets the look on a span.
    fn set(self, span: &mut EntityCommands) {
        span.try_insert(TextColor(self.color));
        if self.underline {
            span.try_insert(Underline);
        } else {
            span.try_remove::<Underline>();
        }
        if self.strikethrough {
            span.try_insert(Strikethrough);
        } else {
            span.try_remove::<Strikethrough>();
        }
        match self.background {
            Some(background) => span.try_insert(TextBackgroundColor(background)),
            None => span.try_remove::<TextBackgroundColor>(),
        };
    }
}

/// A span covered by a zone with a hover or visited style: its look is computed again when
/// such a zone is hovered, left, marked or unmarked.
#[derive(Debug, Clone)]
pub(crate) struct DynamicLook {
    entity: Entity,
    /// An inline image tinted with the text color: only the color applies, as its tint.
    image: bool,
    /// The look of the root.
    base: Look,
    /// The styles of the active tags, in order, with the zone of each interactive tag.
    layers: Vec<(data::TextStyle, Option<usize>)>,
}

impl DynamicLook {
    /// The look with the hover and visited styles of `zones` applied where they are on.
    fn resolve(&self, zones: &[Zone], hovered: &[usize]) -> Look {
        let mut look = self.base;
        for (style, zone) in &self.layers {
            look.apply(style);
            let Some(index) = *zone else {
                continue;
            };
            let zone = &zones[index];
            if zone.visited
                && let Some(visited) = &zone.visited_style
            {
                look.apply(visited);
            }
            if hovered.contains(&index)
                && let Some(hover) = &zone.hover_style
            {
                look.apply(hover);
            }
        }
        look
    }
}

/// Sets the look of the spans of `zones` from their hover and visited state.
pub(crate) fn restyle(
    commands: &mut Commands,
    state: &RichTextState,
    zones: impl IntoIterator<Item = usize>,
) {
    let mut looks: Vec<usize> = zones
        .into_iter()
        .filter_map(|zone| state.zones.get(zone))
        .flat_map(|zone| zone.looks.iter().copied())
        .collect();
    looks.sort_unstable();
    looks.dedup();
    for index in looks {
        let look = &state.looks[index];
        let resolved = look.resolve(&state.zones, &state.hovered);
        if look.image {
            resolved.tint(&mut commands.entity(look.entity));
        } else {
            resolved.set(&mut commands.entity(look.entity));
        }
    }
}

/// A span (or inline image) spawned for a [`RichText`].
#[derive(Component, Reflect, Debug, Clone)]
#[reflect(Component, Debug, Clone)]
pub struct RichSpan {
    /// The [`RichText`] entity.
    pub root: Entity,
    /// Interactive zones covering the span.
    pub(crate) zones: Vec<usize>,
}

impl RichSpan {
    /// Whether the span is covered by an interactive span tag.
    #[must_use]
    pub fn is_interactive(&self) -> bool {
        !self.zones.is_empty()
    }
}

/// Style accumulated while walking the active tags.
struct StyleState<'a> {
    font: TextFont,
    look: Look,
    /// The current font size, as Bevy evaluates it: viewport and rem sizes stay symbolic, so
    /// resizing the window needs no recomposition.
    size: FontSize,
    /// Whether a tag set the size.
    sized: bool,
    rem: f32,
    /// Logical size of the viewport of the text's UI camera, for sizes in pixels (icons).
    viewport: Vec2,
    /// Whether a size in pixels was computed from the viewport.
    viewport_used: std::cell::Cell<bool>,
    alias: Option<String>,
    bold: bool,
    italic: bool,
    fonts: Option<&'a FontSetAsset>,
    /// The key of the font set's `overrides` that matches the active language.
    font_language: Option<&'a str>,
}

impl<'a> StyleState<'a> {
    fn new(
        base: &TextFont,
        color: Color,
        fonts: Option<&'a FontSetAsset>,
        font_language: Option<&'a str>,
        rem: f32,
        viewport: Vec2,
    ) -> Self {
        Self {
            font: base.clone(),
            look: Look::new(color),
            size: base.font_size,
            sized: false,
            rem,
            viewport,
            viewport_used: Default::default(),
            alias: fonts.map(|f| f.data.default.clone()),
            bold: false,
            italic: false,
            fonts,
            font_language,
        }
    }

    /// A size of the tag sheet as a Bevy font size: `em` scales the current size in its own
    /// unit, the other units replace it.
    fn font_size(&self, size: Size) -> FontSize {
        match size {
            Size::Px(px) => FontSize::Px(px),
            Size::Em(em) => match self.size {
                FontSize::Px(a) => FontSize::Px(a * em),
                FontSize::Vw(a) => FontSize::Vw(a * em),
                FontSize::Vh(a) => FontSize::Vh(a * em),
                FontSize::VMin(a) => FontSize::VMin(a * em),
                FontSize::VMax(a) => FontSize::VMax(a * em),
                FontSize::Rem(a) => FontSize::Rem(a * em),
            },
            Size::Rem(rem) => FontSize::Rem(rem),
            Size::Vw(v) => FontSize::Vw(v),
            Size::Vh(v) => FontSize::Vh(v),
            Size::Vmin(v) => FontSize::VMin(v),
            Size::Vmax(v) => FontSize::VMax(v),
        }
    }

    /// A font size in logical pixels.
    fn px_of(&self, size: FontSize) -> f32 {
        if matches!(
            size,
            FontSize::Vw(_) | FontSize::Vh(_) | FontSize::VMin(_) | FontSize::VMax(_)
        ) {
            self.viewport_used.set(true);
        }
        size.eval(self.viewport, RemSize(self.rem))
    }

    /// The current font size in logical pixels.
    fn current_px(&self) -> f32 {
        self.px_of(self.size)
    }

    /// A size of the tag sheet in logical pixels (for inline images).
    fn size(&self, size: Size) -> f32 {
        self.px_of(self.font_size(size))
    }

    fn apply(&mut self, style: &data::TextStyle) {
        match &style.font {
            Some(FontRef::Variant(variant)) => match variant {
                FontVariant::Regular => (self.bold, self.italic) = (false, false),
                FontVariant::Bold => self.bold = true,
                FontVariant::Italic => self.italic = true,
                FontVariant::BoldItalic => (self.bold, self.italic) = (true, true),
                // Reported when the tag sheet loads.
                FontVariant::Unknown(_) => {}
            },
            Some(FontRef::Alias(alias)) => self.alias = Some(alias.clone()),
            None => {}
        }
        self.look.apply(style);
        if let Some(size) = style.size {
            self.size = self.font_size(size);
            self.sized = true;
        }
    }

    /// The final font: a face of the font set when there is one, else the base font with
    /// weight and style set.
    fn text_font(&self) -> TextFont {
        let mut font = self.font.clone();
        if self.sized {
            font.font_size = self.size;
        }
        let faces = self
            .fonts
            .zip(self.alias.as_deref())
            .and_then(|(fonts, alias)| {
                fonts
                    .families
                    .get(fonts.data.resolve_alias(alias, self.font_language))
            });
        match faces {
            Some(faces) => {
                let (face, exact) = faces.face(self.bold, self.italic);
                let fallback = &self.fonts.expect("faces come from the font set").fallback;
                font.font = if fallback.is_empty() {
                    FontSource::Handle(face.clone())
                } else {
                    FontSource::List(
                        std::iter::once(face)
                            .chain(fallback)
                            .map(|h| FontSource::Handle(h.clone()))
                            .collect(),
                    )
                };
                if !exact && self.bold {
                    font.weight = FontWeight::BOLD;
                }
            }
            None => {
                if self.bold {
                    font.weight = FontWeight::BOLD;
                }
                if self.italic {
                    font.style = FontStyle::Italic;
                }
            }
        }
        font
    }
}

fn color(hex: &HexColor) -> Option<Color> {
    hex.rgba().map(|[r, g, b, a]| Color::srgba_u8(r, g, b, a))
}

/// What composition needs from the assets, once they are ready.
pub(crate) struct Resources<'a> {
    pub(crate) tags: &'a TagSheet,
    pub(crate) fonts: Option<&'a FontSetAsset>,
    pub(crate) icons: Option<&'a IconSetAsset>,
    /// The key of the font set's `overrides` that best matches the active language.
    pub(crate) font_language: Option<&'a str>,
}

/// The ramage assets and their handles, as systems read them.
#[derive(SystemParam)]
pub(crate) struct AssetData<'w> {
    pub(crate) assets: Option<Res<'w, RamageAssets>>,
    server: Res<'w, AssetServer>,
    tag_sheets: Res<'w, Assets<TagSheetAsset>>,
    font_sets: Res<'w, Assets<FontSetAsset>>,
    icon_sets: Res<'w, Assets<IconSetAsset>>,
}

impl AssetData<'_> {
    /// The assets, if every configured one is loaded (or failed to load). Without a tag
    /// sheet, `empty` is used.
    pub(crate) fn resources<'a>(&'a self, empty: &'a TagSheet) -> Option<Resources<'a>> {
        fn ready<'a, A: Asset>(
            handle: Option<&Handle<A>>,
            assets: &'a Assets<A>,
            server: &AssetServer,
        ) -> Option<Option<&'a A>> {
            let Some(handle) = handle else {
                return Some(None);
            };
            if let Some(asset) = assets.get(handle) {
                return Some(Some(asset));
            }
            server.load_state(handle).is_failed().then_some(None)
        }
        let assets = self.assets.as_deref()?;
        let server = &self.server;
        let tags = ready(assets.tags.as_ref(), &self.tag_sheets, server)?.map_or(empty, |t| &t.0);
        Some(Resources {
            tags,
            fonts: ready(assets.fonts.as_ref(), &self.font_sets, server)?,
            icons: ready(assets.icons.as_ref(), &self.icon_sets, server)?,
            font_language: None,
        })
    }
}

/// What composition reads besides the assets.
#[derive(SystemParam)]
pub(crate) struct ComposeEnv<'w> {
    behaviors: Option<Res<'w, TagBehaviors>>,
    rem: Option<Res<'w, RemSize>>,
    locale: Option<Res<'w, Locale>>,
    resolver: Option<Res<'w, Resolver>>,
    visited: Option<Res<'w, VisitedTags>>,
}

/// What [`compose`] keeps from one frame to the next.
#[derive(Debug, Default)]
pub(crate) struct ComposeMemory {
    /// The problems already logged.
    warnings: Warnings,
    /// The key of the font set's `overrides` matching the language, for the language and the
    /// [`RamageAssets::revision`] it was computed for: negotiating languages every frame would
    /// parse them every frame.
    font_language: Option<(String, u64, Option<String>)>,
}

/// What composing a text needs besides the text and its entity.
struct Composer<'a> {
    resources: Resources<'a>,
    behaviors: Option<&'a TagBehaviors>,
    visited: Option<&'a VisitedTags>,
    rem: f32,
    warnings: &'a mut Warnings,
}

/// The base style of a text: its own font and color, and the viewport of its camera.
struct Base<'a> {
    font: &'a TextFont,
    color: Color,
    viewport: Vec2,
}

/// A [`RichText`] entity, with its base style, as [`compose`] reads it.
type RootQuery = (
    Entity,
    Ref<'static, RichText>,
    Ref<'static, TextFont>,
    Ref<'static, TextColor>,
    &'static mut RichTextState,
    Option<Ref<'static, ComputedUiRenderTargetInfo>>,
);

/// Composes again every [`RichText`] that changed, or all of them when an asset changed.
/// Unchanged spans keep their entity.
pub(crate) fn compose(
    mut commands: Commands,
    data: AssetData,
    env: ComposeEnv,
    mut roots: Query<RootQuery>,
    geometry: Geometry,
    mut memory: Local<ComposeMemory>,
) {
    let empty = TagSheet::default();
    let Some(mut resources) = data.resources(&empty) else {
        return;
    };
    let revision = data.assets.as_ref().map_or(0, |a| a.revision);
    let rem_changed = env.rem.as_ref().is_some_and(|r| r.is_changed());
    let rem = env
        .rem
        .as_ref()
        .map_or(bevy::text::DEFAULT_REM_SIZE_PX, |r| r.0);
    let language = env.locale.as_ref().map_or("", |l| l.language.as_str());
    let ComposeMemory {
        warnings,
        font_language,
    } = &mut *memory;
    // `ja-JP` uses the overrides written for `ja`, as language folders do (`Locale::negotiate`).
    // Negotiated again only when the language or the font set changes.
    if !matches!(font_language, Some((l, r, _)) if l == language && *r == revision) {
        let best = resources
            .fonts
            .and_then(|f| best_language(language, f.data.overrides.keys().map(String::as_str)));
        *font_language = Some((language.to_owned(), revision, best.map(str::to_owned)));
    }
    resources.font_language = font_language
        .as_ref()
        .and_then(|(_, _, best)| best.as_deref());
    let resolver_version = env.resolver.as_ref().map(|r| r.version());
    let mut composer = Composer {
        resources,
        behaviors: env.behaviors.as_deref(),
        visited: env.visited.as_deref(),
        rem,
        warnings,
    };
    for (root, rich, font, color, mut state, target) in &mut roots {
        let is_key = matches!(rich.source(), RichTextSource::Key { .. });
        // Comparing sources is only needed when the component was written to (or never
        // composed: it may have been added while the assets were loading).
        let source_changed = (rich.is_changed() || state.source.is_none())
            && state.source.as_ref() != Some(rich.source());
        let up_to_date = !source_changed
            && !font.is_changed()
            && !color.is_changed()
            && !rem_changed
            // Icons sized from the viewport follow it; texts, measured by Bevy, need nothing.
            && !(state.viewport_icons && target.as_ref().is_some_and(|t| t.is_changed()))
            && state.revision == Some(revision)
            && state.language.as_deref() == Some(language)
            && (!is_key || state.resolver == resolver_version);
        if up_to_date {
            continue;
        }
        let old_zones = std::mem::take(&mut state.zones);
        let old_hovered = std::mem::take(&mut state.hovered);
        let warnings = &mut *composer.warnings;
        let marked = match rich.source() {
            RichTextSource::Literal { text, args } if args.is_empty() => parse(text, warnings),
            RichTextSource::Literal { text, args } => {
                parse(&ramage_core::interpolate(text, &args.escaped()), warnings)
            }
            RichTextSource::Plain(text) => MarkedText::plain(text.clone()),
            RichTextSource::Key { key, args } => {
                resolve(env.resolver.as_deref(), key, args, language, warnings)
            }
            RichTextSource::Attributed(marked) => marked.clone(),
        };
        let base = Base {
            font: &font,
            color: color.0,
            viewport: target.map_or(Vec2::ZERO, |t| t.logical_size()),
        };
        composer.compose_one(&mut commands, root, &marked, &base, &mut state);
        // A hovered zone still in the new text stays hovered, without events: a text updated
        // under the pointer (a price, a counter) does not close its tooltip. The others are
        // left.
        let mut hovered = Vec::new();
        for index in old_hovered {
            match matching_zone(&old_zones, index, &state.zones) {
                Some(zone) => hovered.push(zone),
                None => unhover(&mut commands, root, &old_zones[index], &geometry),
            }
        }
        hovered.sort_unstable();
        hovered.dedup();
        state.hovered = hovered;
        // The spans have their plain look: hovered and visited zones get theirs.
        let dynamic: Vec<usize> = (0..state.zones.len())
            .filter(|&z| state.zones[z].visited || state.hovered.contains(&z))
            .collect();
        restyle(&mut commands, &state, dynamic);
        if source_changed {
            state.content += 1;
            state.source = Some(rich.source().clone());
        }
        state.marked = marked;
        state.revision = Some(revision);
        state.language = Some(language.to_owned());
        state.resolver = resolver_version;
    }
}

/// Whether two zones come from the same tag: same name, same properties, same events.
fn same_tag(a: &Zone, b: &Zone) -> bool {
    a.attribute.name == b.attribute.name
        && a.attribute.properties == b.attribute.properties
        && a.on_hover == b.on_hover
}

/// The zone of `new` matching zone `index` of `old`: the same tag, with as many identical tags
/// before it.
fn matching_zone(old: &[Zone], index: usize, new: &[Zone]) -> Option<usize> {
    let zone = &old[index];
    let rank = old[..index].iter().filter(|z| same_tag(z, zone)).count();
    new.iter()
        .enumerate()
        .filter(|(_, z)| same_tag(z, zone))
        .nth(rank)
        .map(|(i, _)| i)
}

/// Tells listeners that the pointer left a zone, if it emits hover events.
fn unhover(commands: &mut Commands, root: Entity, zone: &Zone, geometry: &Geometry) {
    if let Some(name) = &zone.on_hover {
        commands.trigger(TagUnhovered {
            entity: root,
            info: TagInfo::new(name, root, zone, geometry),
        });
    }
}

/// When [`RichText`] is removed, or its entity despawned: hovered zones are left, and the spans
/// go away. The entity keeps its (now empty) [`Text`].
pub(crate) fn on_remove(
    remove: On<Remove<RichText>>,
    mut commands: Commands,
    mut states: Query<&mut RichTextState>,
    geometry: Geometry,
) {
    let root = remove.entity;
    let Ok(mut state) = states.get_mut(root) else {
        return;
    };
    // Keep the content counter, so that a reveal starts over if a text comes back.
    let content = state.content;
    let old = std::mem::take(&mut *state);
    state.content = content;
    for &zone in &old.hovered {
        unhover(&mut commands, root, &old.zones[zone], &geometry);
    }
    for (span, _) in old.spans {
        commands.entity(span).try_despawn();
    }
}

/// Resolves and parses a key text. A missing key shows the key itself. Until an adapter
/// installs a resolver (its files may still be loading), the text stays empty.
fn resolve(
    resolver: Option<&Resolver>,
    key: &str,
    args: &Args,
    language: &str,
    warnings: &mut Warnings,
) -> MarkedText {
    let Some(resolver) = resolver.filter(|r| r.is_installed()) else {
        debug!("ramage-bevy: no resolver yet for key `{key}`");
        return MarkedText::plain("");
    };
    match resolver.get().resolve(key, &args.escaped()) {
        Some(text) => parse(&text, warnings),
        None => {
            if warnings.first(("missing-key", key, language)) {
                warn!("ramage-bevy: no string for key `{key}` in `{language}`");
            }
            MarkedText::plain(key)
        }
    }
}

/// Parses a literal: errors are logged (once per text), and the text shown as is.
fn parse(text: &str, warnings: &mut Warnings) -> MarkedText {
    match ramage_core::parse_with_warnings(text) {
        Ok((marked, problems)) => {
            if !problems.is_empty() && warnings.first(("markup", text)) {
                for problem in problems {
                    warn!("ramage-bevy: {problem} in {text:?}");
                }
            }
            marked
        }
        Err(error) => {
            if warnings.first(("markup", text)) {
                warn!("ramage-bevy: {error} in {text:?}; shown as plain text");
            }
            ramage_core::parse_lenient(text)
        }
    }
}

/// A span as composition describes it, before it is spawned: compared with the previous
/// composition so that unchanged spans keep their entity.
#[derive(Debug, Clone)]
pub(crate) struct SpanSpec {
    kind: SpanKind,
    /// Behaviors applied to the span, in order: behavior name and the tag that applies it.
    behaviors: Vec<(String, Attribute)>,
    /// Interactive zones covering the span.
    zones: Vec<usize>,
    /// Whether its look depends on hovered or visited zones (set again on reuse, since the
    /// entity may still show a hover look).
    dynamic: bool,
}

/// What a span shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SpanKind {
    /// A text span.
    Text {
        text: String,
        font: TextFont,
        look: Look,
    },
    /// An inline image, with the frames of an animated icon.
    Image {
        image: InlineImage,
        frames: Vec<Handle<Image>>,
        fps: f32,
    },
}

impl SpanSpec {
    /// Whether an entity spawned for `self` can show `new`: same kind and same behaviors. A
    /// behavior is a scene patch that cannot be undone, so a span whose behaviors change is
    /// spawned again. Behaviors are compared by name and tag properties: a tag that only moves
    /// in the text (a counter before it grows) keeps its span.
    fn reusable_as(&self, new: &SpanSpec) -> bool {
        let same_kind = matches!(
            (&self.kind, &new.kind),
            (SpanKind::Text { .. }, SpanKind::Text { .. })
                | (SpanKind::Image { .. }, SpanKind::Image { .. })
        );
        same_kind
            && self.behaviors.len() == new.behaviors.len()
            && self.behaviors.iter().zip(&new.behaviors).all(|(a, b)| {
                a.0 == b.0 && a.1.name == b.1.name && a.1.properties == b.1.properties
            })
    }

    /// Spawns the span (not parented yet).
    fn spawn(
        &self,
        commands: &mut Commands,
        root: Entity,
        behaviors: Option<&TagBehaviors>,
        warnings: &mut Warnings,
    ) -> Entity {
        let rich_span = RichSpan {
            root,
            zones: self.zones.clone(),
        };
        let mut span = match &self.kind {
            SpanKind::Text { text, font, look } => {
                let mut span =
                    commands.spawn((TextSpan::new(text.clone()), font.clone(), rich_span));
                look.set(&mut span);
                span
            }
            SpanKind::Image { image, frames, fps } => {
                let mut span = commands.spawn((image.clone(), rich_span));
                if let Some(animated) = AnimatedIcon::new(frames, *fps) {
                    span.insert(animated);
                }
                span
            }
        };
        for (behavior, attribute) in &self.behaviors {
            apply_behavior(&mut span, behaviors, behavior, attribute, warnings);
        }
        span.id()
    }

    /// Updates an entity spawned for `old` to show `self`, writing only what changed.
    fn update(&self, old: &SpanSpec, span: &mut EntityCommands, root: Entity) {
        span.try_insert(RichSpan {
            root,
            zones: self.zones.clone(),
        });
        match (&old.kind, &self.kind) {
            (
                SpanKind::Text {
                    text: old_text,
                    font: old_font,
                    look: old_look,
                },
                SpanKind::Text { text, font, look },
            ) => {
                if text != old_text {
                    span.try_insert(TextSpan::new(text.clone()));
                }
                if font != old_font {
                    span.try_insert(font.clone());
                }
                if look != old_look || old.dynamic {
                    look.set(span);
                }
            }
            (
                SpanKind::Image {
                    image: old_image,
                    frames: old_frames,
                    fps: old_fps,
                },
                SpanKind::Image { image, frames, fps },
            ) => {
                let same_animation = frames == old_frames && fps == old_fps;
                // A tint that follows the text may show a hover color: set it again.
                if image != old_image || old.dynamic {
                    let image = image.clone();
                    let keep_frame = same_animation && frames.len() > 1;
                    span.queue_silenced(move |mut entity: EntityWorldMut| {
                        if let Some(mut current) = entity.get_mut::<InlineImage>() {
                            let shown = current.image.clone();
                            *current = image;
                            // A running animation keeps its frame.
                            if keep_frame {
                                current.image = shown;
                            }
                        }
                    });
                }
                if !same_animation {
                    match AnimatedIcon::new(frames, *fps) {
                        Some(animated) => span.try_insert(animated),
                        None => span.try_remove::<AnimatedIcon>(),
                    };
                }
            }
            _ => unreachable!("reusable spans have the same kind"),
        }
    }
}

/// Brings the spans of `root` from `old` to `new`, aligned by index: a span that can be reused
/// keeps its entity, others are spawned again at the same place among the children.
fn apply_specs(
    commands: &mut Commands,
    root: Entity,
    old: Vec<(Entity, SpanSpec)>,
    new: Vec<SpanSpec>,
    behaviors: Option<&TagBehaviors>,
    warnings: &mut Warnings,
) -> Vec<(Entity, SpanSpec)> {
    let mut old = old.into_iter();
    let mut spans = Vec::with_capacity(new.len());
    for (index, spec) in new.into_iter().enumerate() {
        let entity = match old.next() {
            Some((entity, previous)) if previous.reusable_as(&spec) => {
                spec.update(&previous, &mut commands.entity(entity), root);
                entity
            }
            Some((entity, _)) => {
                commands.entity(entity).despawn();
                let span = spec.spawn(commands, root, behaviors, warnings);
                // The order of the children is the order of the text sections.
                commands.entity(root).insert_children(index, &[span]);
                span
            }
            None => {
                let span = spec.spawn(commands, root, behaviors, warnings);
                commands.entity(span).insert(ChildOf(root));
                span
            }
        };
        spans.push((entity, spec));
    }
    for (entity, _) in old {
        commands.entity(entity).despawn();
    }
    spans
}

impl Composer<'_> {
    /// Composes `marked` into the spans of `root`, and fills its state: zones, looks, points and
    /// the reveal timeline.
    fn compose_one(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        marked: &MarkedText,
        base: &Base,
        state: &mut RichTextState,
    ) {
        let resources = &self.resources;
        let visited = self.visited;
        let (base_font, base_color, viewport, rem) =
            (base.font, base.color, base.viewport, self.rem);
        let attributes = marked.attributes();
        let defs: Vec<Option<&TagDef>> = attributes
            .iter()
            .map(|attribute| {
                let def = resources.tags.get(&attribute.name);
                if def.is_none()
                    && !ramage_core::validate::BUILTIN_TAGS.contains(&attribute.name.as_str())
                    && self.warnings.first(("unknown-tag", &attribute.name))
                {
                    warn!("ramage-bevy: unknown tag [{}]", attribute.name);
                }
                def
            })
            .collect();

        state.zones.clear();
        state.points.clear();
        state.looks.clear();
        state.timeline = Timeline::default();
        state.viewport_icons = false;
        let mut zone_of = vec![None; attributes.len()];
        for (index, (attribute, def)) in attributes.iter().zip(&defs).enumerate() {
            // Span tags that react to the pointer make interactive zones.
            if let Some(def) = def
                && def.is_interactive()
            {
                zone_of[index] = Some(state.zones.len());
                let emit = |b: Option<&data::Behavior>| match b {
                    Some(data::Behavior::Emit(name)) => Some(name.clone()),
                    _ => None,
                };
                let mut zone = Zone {
                    attribute: attribute.clone(),
                    value: attribute.value().map(ToString::to_string),
                    on_hover: emit(def.on_hover()),
                    on_click: emit(def.on_click()),
                    cursor: def.cursor(),
                    spans: Vec::new(),
                    hover_style: def.hover_style().cloned(),
                    visited_style: def.visited_style().cloned(),
                    visited: false,
                    looks: Vec::new(),
                };
                zone.visited =
                    zone.visited_style.is_some() && visited.is_some_and(|v| zone.is_visited(v));
                state.zones.push(zone);
            }
        }

        let style_for = |active: &[usize]| {
            let mut style = StyleState::new(
                base_font,
                base_color,
                resources.fonts,
                resources.font_language,
                rem,
                viewport,
            );
            for &index in active {
                if let Some(s) = defs[index].and_then(TagDef::style) {
                    style.apply(s);
                }
            }
            style
        };

        // First describe the spans; entities come once they are applied. Until then, zones, looks
        // and the timeline refer to spans by index.
        let mut specs: Vec<SpanSpec> = Vec::new();
        let mut zone_spans: Vec<Vec<usize>> = vec![Vec::new(); state.zones.len()];
        let mut look_spans: Vec<usize> = Vec::new();
        let mut items: Vec<(usize, usize, usize)> = Vec::new();
        for segment in marked.segments() {
            match segment {
                Segment::Text {
                    text,
                    active,
                    graphemes,
                    ..
                } => {
                    let style = style_for(&active);
                    let zones: Vec<usize> = active.iter().filter_map(|&i| zone_of[i]).collect();
                    let dynamic = zones.iter().any(|&z| {
                        let zone = &state.zones[z];
                        zone.hover_style.is_some() || zone.visited_style.is_some()
                    });
                    let index = specs.len();
                    if dynamic {
                        let look = state.looks.len();
                        state.looks.push(DynamicLook {
                            entity: Entity::PLACEHOLDER,
                            image: false,
                            base: Look::new(base_color),
                            layers: active
                                .iter()
                                .map(|&i| {
                                    let style = defs[i].and_then(TagDef::style).cloned();
                                    (style.unwrap_or_default(), zone_of[i])
                                })
                                .collect(),
                        });
                        look_spans.push(index);
                        for &zone in &zones {
                            state.zones[zone].looks.push(look);
                        }
                    }
                    for &zone in &zones {
                        zone_spans[zone].push(index);
                    }
                    let behaviors = active
                        .iter()
                        .filter_map(|&i| {
                            let behavior = defs[i].and_then(TagDef::behavior)?;
                            (behavior != PAUSE_BEHAVIOR)
                                .then(|| (behavior.to_owned(), attributes[i].clone()))
                        })
                        .collect();
                    specs.push(SpanSpec {
                        kind: SpanKind::Text {
                            text: text.to_owned(),
                            font: style.text_font(),
                            look: style.look,
                        },
                        behaviors,
                        zones,
                        dynamic,
                    });
                    let timeline = &mut state.timeline;
                    items.push((index, timeline.units, graphemes.len()));
                    timeline.units += graphemes.len();
                }
                Segment::Point {
                    attribute: index,
                    active: around,
                    ..
                } => {
                    let attribute = &attributes[index];
                    match defs[index] {
                        Some(TagDef::Inline(inline)) => {
                            // The style and zones of the tags around the point.
                            let style = style_for(&around);
                            let Some((image, icon)) = inline_image(
                                inline,
                                attribute,
                                resources.icons,
                                &style,
                                self.warnings,
                            ) else {
                                continue;
                            };
                            state.viewport_icons |= style.viewport_used.get();
                            let zones: Vec<usize> =
                                around.iter().filter_map(|&i| zone_of[i]).collect();
                            let index = specs.len();
                            for &zone in &zones {
                                zone_spans[zone].push(index);
                            }
                            // Tinted with the text color: follows hover and visited styles too.
                            let dynamic = icon.tint == Some(IconTint::Text)
                                && zones.iter().any(|&z| {
                                    let zone = &state.zones[z];
                                    zone.hover_style.is_some() || zone.visited_style.is_some()
                                });
                            if dynamic {
                                let look = state.looks.len();
                                state.looks.push(DynamicLook {
                                    entity: Entity::PLACEHOLDER,
                                    image: true,
                                    base: Look::new(base_color),
                                    layers: around
                                        .iter()
                                        .map(|&i| {
                                            let style = defs[i].and_then(TagDef::style).cloned();
                                            (style.unwrap_or_default(), zone_of[i])
                                        })
                                        .collect(),
                                });
                                look_spans.push(index);
                                for &zone in &zones {
                                    state.zones[zone].looks.push(look);
                                }
                            }
                            specs.push(SpanSpec {
                                kind: SpanKind::Image {
                                    image,
                                    frames: icon.frames.clone(),
                                    fps: icon.fps,
                                },
                                behaviors: Vec::new(),
                                zones,
                                dynamic,
                            });
                            let timeline = &mut state.timeline;
                            items.push((index, timeline.units, 1));
                            timeline.units += 1;
                        }
                        Some(TagDef::Span(span)) => {
                            if span.behavior.as_deref() == Some(PAUSE_BEHAVIOR) {
                                let seconds =
                                    attribute.value().and_then(|v| v.as_f32()).unwrap_or(0.5);
                                let timeline = &mut state.timeline;
                                timeline.pauses.push((timeline.units, seconds.max(0.0)));
                            }
                            let timeline = &mut state.timeline;
                            timeline.marks.push((timeline.units, state.points.len()));
                            state.points.push(attribute.clone());
                        }
                        _ => {}
                    }
                }
            }
        }

        let old = std::mem::take(&mut state.spans);
        state.spans = apply_specs(commands, root, old, specs, self.behaviors, self.warnings);
        let entity = |index: usize| state.spans[index].0;
        for (zone, spans) in state.zones.iter_mut().zip(zone_spans) {
            zone.spans = spans.into_iter().map(entity).collect();
        }
        for (look, index) in state.looks.iter_mut().zip(look_spans) {
            look.entity = entity(index);
        }
        state.timeline.items = items
            .into_iter()
            .map(|(index, start, len)| (entity(index), start, len))
            .collect();
    }
}

fn apply_behavior(
    span: &mut EntityCommands,
    behaviors: Option<&TagBehaviors>,
    name: &str,
    attribute: &Attribute,
    warnings: &mut Warnings,
) {
    let applied = behaviors.is_some_and(|b| b.apply(name, &TagArgs::new(attribute), span));
    if !applied && warnings.first(("no-behavior", name)) {
        warn!("ramage-bevy: no behavior registered under \"{name}\" (register_tag_behavior)");
    }
}

/// The image of an inline tag, with the icon it shows.
fn inline_image<'a>(
    inline: &data::Inline,
    attribute: &Attribute,
    icons: Option<&'a IconSetAsset>,
    style: &StyleState,
    warnings: &mut Warnings,
) -> Option<(InlineImage, &'a IconAsset)> {
    match inline.source {
        data::InlineSource::Icon => {
            let name = attribute
                .value()
                .map(ToString::to_string)
                .unwrap_or_default();
            let Some(icon) = icons
                .and_then(|icons| icons.icons.get(&name))
                .filter(|icon| !icon.frames.is_empty())
            else {
                if warnings.first(("unknown-icon", &attribute.name, &name)) {
                    warn!("ramage-bevy: unknown icon [{}={name}/]", attribute.name);
                }
                return None;
            };
            // The icon's own size, if it has one, replaces the tag's.
            let (height, width) = if icon.height.is_some() || icon.width.is_some() {
                (icon.height, icon.width)
            } else {
                (inline.height, inline.width)
            };
            let height = height.map(|h| style.size(h));
            let width = width.map(|w| style.size(w));
            let color = match &icon.tint {
                None => Color::WHITE,
                // Invalid colors are reported when the icon set loads.
                Some(IconTint::Color(hex)) => color(hex).unwrap_or(Color::WHITE),
                Some(IconTint::Text) => style.look.color,
            };
            let image = InlineImage {
                image: icon.frames[0].clone(),
                height: height.or(width.is_none().then(|| style.current_px())),
                width,
                color,
                flip_x: icon.flip_x,
                flip_y: icon.flip_y,
            };
            Some((image, icon))
        }
        _ => None,
    }
}

/// An animated icon: changes the image of its [`InlineImage`] at `fps` frames per second.
/// Put on the inline images of icons with `frames`; the reveal still counts the image as one
/// unit.
///
/// ramage adds it for the icons of the icon set, from `"frames"` and `"fps"`. Change `fps` to
/// speed an animation up, or query it to pause or synchronize animations:
///
/// ```
/// # use bevy::prelude::*;
/// # use ramage_bevy::AnimatedIcon;
/// fn pause_animations(mut icons: Query<&mut AnimatedIcon>) {
///     for mut icon in &mut icons {
///         icon.fps = 0.0;
///     }
/// }
/// ```
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component, Debug, Clone, PartialEq)]
pub struct AnimatedIcon {
    /// The images, in order.
    pub frames: Vec<Handle<Image>>,
    /// Frames per second.
    pub fps: f32,
    /// Seconds since the first frame, within one loop.
    pub elapsed: f32,
}

impl AnimatedIcon {
    /// An animation of `frames`, if there are several and `fps` is positive.
    #[must_use]
    pub fn new(frames: &[Handle<Image>], fps: f32) -> Option<Self> {
        (frames.len() > 1 && fps > 0.0).then(|| Self {
            frames: frames.to_vec(),
            fps,
            elapsed: 0.0,
        })
    }

    /// The frame shown after `elapsed` seconds.
    #[must_use]
    pub fn frame(&self) -> usize {
        (self.elapsed * self.fps) as usize % self.frames.len().max(1)
    }
}

/// Advances animated icons. Only a change of frame writes the [`InlineImage`].
pub(crate) fn animate_icons(
    time: Res<Time>,
    mut icons: Query<(&mut AnimatedIcon, &mut InlineImage)>,
) {
    let delta = time.delta_secs();
    for (mut animated, mut image) in &mut icons {
        if animated.frames.is_empty() || animated.fps <= 0.0 {
            continue;
        }
        let period = animated.frames.len() as f32 / animated.fps;
        animated.elapsed = (animated.elapsed + delta) % period;
        let frame = &animated.frames[animated.frame()];
        if image.image != *frame {
            image.image = frame.clone();
        }
    }
}

/// The problems composition already logged, so that each is logged once: an unknown tag used
/// by every text of a shop, or a text recomposed every frame, logs one warning.
///
/// Kept per `App` (a `Local` of [`compose`]). Problems are remembered by a hash of what
/// identifies them, so that looking one up allocates nothing.
#[derive(Debug, Default)]
pub(crate) struct Warnings(bevy::platform::collections::HashSet<u64>);

impl Warnings {
    /// Forgotten past this many distinct problems, so that a text whose content changes every
    /// frame cannot grow the set forever: each one may then be logged once more.
    const CAPACITY: usize = 4096;

    /// Whether the problem identified by `key` is new: log it only then.
    fn first(&mut self, key: impl std::hash::Hash) -> bool {
        use std::hash::BuildHasher;
        let hash = bevy::platform::hash::FixedHasher.hash_one(key);
        if self.0.len() >= Self::CAPACITY {
            self.0.clear();
        }
        self.0.insert(hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_problem_is_logged_once() {
        let mut warnings = Warnings::default();
        assert!(warnings.first(("unknown-tag", "danger")));
        assert!(!warnings.first(("unknown-tag", "danger")));
        assert!(warnings.first(("unknown-tag", "gold")));
        assert!(warnings.first(("unknown-icon", "icon", "danger")));
        // Past its capacity, the set starts over instead of growing.
        for index in 0..Warnings::CAPACITY {
            warnings.first(("markup", index));
        }
        assert!(warnings.0.len() <= Warnings::CAPACITY);
        assert!(warnings.first(("unknown-tag", "danger")));
    }
}
