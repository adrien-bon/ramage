//! The `RichText` component and its composition into Bevy text spans.

use bevy::{
    prelude::*,
    scene::EntityCommandsSceneExt,
    text::{FontSource, RemSize},
};
use gildtext_core::{
    Attribute, MarkedText, Segment,
    assets::{self as data, Cursor, FontRef, Size, TagDef, TagSheet, parse_color},
};

use crate::{
    GildTextAssets,
    assets::{FontSetAsset, IconSetAsset, TagSheetAsset},
    behaviors::{TagArgs, TagBehaviors},
    events::{TagEvent, TagEventKind},
    geometry::{BlockQuery, span_rects},
};

/// Rich text: put it on a UI entity, it becomes a [`Text`] whose spans are built from the
/// markup and the tag sheet.
///
/// The entity's own [`TextFont`] and [`TextColor`] are the base style; tags apply on top.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use gildtext::prelude::*;
/// # fn setup(mut commands: Commands) {
/// commands.spawn((
///     RichText::literal("The [term=iron_price]iron[/term] price rises[icon=iron/]"),
///     TextFont::from_font_size(px(24)),
/// ));
/// # }
/// ```
#[derive(Component, Debug, Clone, PartialEq)]
#[require(Text, RichTextState)]
pub struct RichText {
    source: RichTextSource,
}

/// Where the content of a [`RichText`] comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum RichTextSource {
    /// A string with markup, parsed by gildtext.
    Literal(String),
    /// A text already parsed elsewhere (Yarn Spinner lines).
    Attributed(MarkedText),
}

impl RichText {
    /// A string with markup.
    pub fn literal(text: impl Into<String>) -> Self {
        Self {
            source: RichTextSource::Literal(text.into()),
        }
    }

    /// A text already parsed: plain text plus attributes.
    pub fn attributed(text: MarkedText) -> Self {
        Self {
            source: RichTextSource::Attributed(text),
        }
    }

    /// The source of the text.
    pub fn source(&self) -> &RichTextSource {
        &self.source
    }
}

/// Composition state of a [`RichText`], managed by gildtext.
#[derive(Component, Debug, Default)]
pub struct RichTextState {
    /// [`GildTextAssets::revision`] this text was composed with, if composed.
    revision: Option<u64>,
    /// Spans (and inline images) spawned for the text.
    spans: Vec<Entity>,
    /// Interactive zones (wrapper tags), by index.
    pub(crate) zones: Vec<Zone>,
    /// Zones under a pointer.
    pub(crate) hovered: Vec<usize>,
    /// Self-closing custom tags (pauses...), for the revealer.
    points: Vec<Attribute>,
    /// The composed text.
    marked: MarkedText,
}

impl RichTextState {
    /// The text as last composed (tags removed, attributes kept).
    pub fn marked(&self) -> &MarkedText {
        &self.marked
    }

    /// Self-closing custom tags, with their grapheme position.
    pub fn points(&self) -> &[Attribute] {
        &self.points
    }
}

/// An interactive zone: the spans covered by one wrapper tag.
#[derive(Debug, Clone)]
pub(crate) struct Zone {
    pub(crate) attribute: Attribute,
    pub(crate) on_hover: Option<String>,
    pub(crate) on_click: Option<String>,
    pub(crate) cursor: Option<Cursor>,
    pub(crate) spans: Vec<Entity>,
}

/// A span (or inline image) spawned for a [`RichText`].
#[derive(Component, Debug, Clone)]
pub struct RichSpan {
    /// The [`RichText`] entity.
    pub root: Entity,
    /// Interactive zones covering the span.
    pub(crate) zones: Vec<usize>,
}

/// Style accumulated while walking the active tags.
struct StyleState<'a> {
    font: TextFont,
    color: Color,
    size_px: Option<f32>,
    base_px: f32,
    rem_px: f32,
    alias: Option<String>,
    bold: bool,
    italic: bool,
    underline: bool,
    strikethrough: bool,
    background: Option<Color>,
    fonts: Option<&'a FontSetAsset>,
}

impl<'a> StyleState<'a> {
    fn new(base: &TextFont, color: Color, fonts: Option<&'a FontSetAsset>, rem: f32) -> Self {
        let base_px = match base.font_size {
            FontSize::Px(px) => px,
            FontSize::Rem(r) => r * rem,
            _ => rem,
        };
        Self {
            font: base.clone(),
            color,
            size_px: None,
            base_px,
            rem_px: rem,
            alias: fonts.map(|f| f.data.default.clone()),
            bold: false,
            italic: false,
            underline: false,
            strikethrough: false,
            background: None,
            fonts,
        }
    }

    fn current_px(&self) -> f32 {
        self.size_px.unwrap_or(self.base_px)
    }

    fn size(&self, size: Size) -> f32 {
        match size {
            Size::Px(px) => px,
            Size::Em(em) => em * self.current_px(),
            Size::Rem(rem) => rem * self.rem_px,
        }
    }

    fn apply(&mut self, style: &data::TextStyle) {
        match &style.font {
            Some(FontRef::Variant(variant)) => match variant.as_str() {
                "regular" => (self.bold, self.italic) = (false, false),
                "bold" => self.bold = true,
                "italic" => self.italic = true,
                "bold_italic" => (self.bold, self.italic) = (true, true),
                _ => {}
            },
            Some(FontRef::Alias(alias)) => self.alias = Some(alias.clone()),
            None => {}
        }
        if let Some(color) = style.color.as_deref().and_then(color) {
            self.color = color;
        }
        if let Some(size) = style.size {
            self.size_px = Some(self.size(size));
        }
        if let Some(underline) = style.underline {
            self.underline = underline;
        }
        if let Some(strikethrough) = style.strikethrough {
            self.strikethrough = strikethrough;
        }
        if let Some(background) = style.background.as_deref().and_then(color) {
            self.background = Some(background);
        }
    }

    /// The final font: a face of the font set when there is one, else the base font with
    /// weight and style set.
    fn text_font(&self) -> TextFont {
        let mut font = self.font.clone();
        if let Some(px) = self.size_px {
            font.font_size = FontSize::Px(px);
        }
        let faces = self
            .fonts
            .zip(self.alias.as_deref())
            .and_then(|(fonts, alias)| fonts.families.get(fonts.data.resolve_alias(alias, None)));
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

fn color(hex: &str) -> Option<Color> {
    parse_color(hex).map(|[r, g, b, a]| Color::srgba_u8(r, g, b, a))
}

/// What composition needs from the assets, once they are ready.
pub(crate) struct Resources<'a> {
    pub(crate) tags: &'a TagSheet,
    pub(crate) fonts: Option<&'a FontSetAsset>,
    pub(crate) icons: Option<&'a IconSetAsset>,
}

/// The assets, if every configured one is loaded (or failed to load).
pub(crate) fn resources<'a>(
    assets: &GildTextAssets,
    server: &AssetServer,
    tags: &'a Assets<TagSheetAsset>,
    fonts: &'a Assets<FontSetAsset>,
    icons: &'a Assets<IconSetAsset>,
    empty: &'a TagSheet,
) -> Option<Resources<'a>> {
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
    let tags = ready(assets.tags.as_ref(), tags, server)?.map_or(empty, |t| &t.0);
    Some(Resources {
        tags,
        fonts: ready(assets.fonts.as_ref(), fonts, server)?,
        icons: ready(assets.icons.as_ref(), icons, server)?,
    })
}

/// Rebuilds the spans of every [`RichText`] that changed, or of all of them when an asset
/// changed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compose(
    mut commands: Commands,
    assets: Option<Res<GildTextAssets>>,
    server: Res<AssetServer>,
    tag_sheets: Res<Assets<TagSheetAsset>>,
    font_sets: Res<Assets<FontSetAsset>>,
    icon_sets: Res<Assets<IconSetAsset>>,
    behaviors: Option<Res<TagBehaviors>>,
    rem: Option<Res<RemSize>>,
    mut roots: Query<(
        Entity,
        Ref<RichText>,
        &TextFont,
        &TextColor,
        &mut RichTextState,
    )>,
    blocks: BlockQuery,
    parents: Query<&ChildOf>,
) {
    let Some(assets) = assets else {
        return;
    };
    let empty = TagSheet::default();
    let Some(resources) = resources(
        &assets,
        &server,
        &tag_sheets,
        &font_sets,
        &icon_sets,
        &empty,
    ) else {
        return;
    };
    let rem = rem.map_or(bevy::text::DEFAULT_REM_SIZE_PX, |r| r.0);
    for (root, rich, font, color, mut state) in &mut roots {
        if !rich.is_changed() && state.revision == Some(assets.revision) {
            continue;
        }
        // Hovered zones disappear with the old spans: tell listeners.
        for zone in std::mem::take(&mut state.hovered) {
            let zone = &state.zones[zone];
            if let Some(name) = &zone.on_hover {
                let rects = zone
                    .spans
                    .iter()
                    .flat_map(|span| span_rects(*span, &parents, &blocks))
                    .collect();
                commands.trigger(TagEvent::new(
                    root,
                    TagEventKind::Unhover,
                    name,
                    zone,
                    rects,
                    None,
                ));
            }
        }
        for span in state.spans.drain(..) {
            commands.entity(span).despawn();
        }
        let marked = match rich.source() {
            RichTextSource::Literal(text) => parse(text),
            RichTextSource::Attributed(marked) => marked.clone(),
        };
        compose_one(
            &mut commands,
            root,
            &marked,
            font,
            color.0,
            &resources,
            behaviors.as_deref(),
            rem,
            &mut state,
        );
        state.marked = marked;
        state.revision = Some(assets.revision);
    }
}

/// Parses a literal: errors are logged, and the text shown as is.
fn parse(text: &str) -> MarkedText {
    match gildtext_core::parse_with_warnings(text) {
        Ok((marked, warnings)) => {
            for warning in warnings {
                warn!("gildtext: {warning} in {text:?}");
            }
            marked
        }
        Err(error) => {
            warn!("gildtext: {error} in {text:?}; shown as plain text");
            gildtext_core::parse_lenient(text)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compose_one(
    commands: &mut Commands,
    root: Entity,
    marked: &MarkedText,
    base_font: &TextFont,
    base_color: Color,
    resources: &Resources,
    behaviors: Option<&TagBehaviors>,
    rem: f32,
    state: &mut RichTextState,
) {
    let attributes = marked.attributes();
    let defs: Vec<Option<&TagDef>> = attributes
        .iter()
        .map(|attribute| {
            let def = resources.tags.get(&attribute.name);
            if def.is_none()
                && !gildtext_core::validate::BUILTIN_TAGS.contains(&attribute.name.as_str())
            {
                warn_once(&format!("gildtext: unknown tag [{}]", attribute.name));
            }
            def
        })
        .collect();

    state.zones.clear();
    state.points.clear();
    let mut zone_of = vec![None; attributes.len()];
    for (index, (attribute, def)) in attributes.iter().zip(&defs).enumerate() {
        if let Some(TagDef::Wrapper(wrapper)) = def {
            zone_of[index] = Some(state.zones.len());
            let emit =
                |b: &Option<data::Behavior>| b.as_ref().map(|data::Behavior::Emit(n)| n.clone());
            state.zones.push(Zone {
                attribute: attribute.clone(),
                on_hover: emit(&wrapper.on_hover),
                on_click: emit(&wrapper.on_click),
                cursor: wrapper.cursor,
                spans: Vec::new(),
            });
        }
    }

    let style_for = |active: &[usize]| {
        let mut style = StyleState::new(base_font, base_color, resources.fonts, rem);
        for &index in active {
            if let Some(s) = defs[index].and_then(TagDef::style) {
                style.apply(s);
            }
        }
        style
    };

    for segment in marked.segments() {
        match segment {
            Segment::Text { text, active, .. } => {
                let style = style_for(&active);
                let zones: Vec<usize> = active.iter().filter_map(|&i| zone_of[i]).collect();
                let mut span = commands.spawn((
                    TextSpan::new(text),
                    style.text_font(),
                    TextColor(style.color),
                    RichSpan {
                        root,
                        zones: zones.clone(),
                    },
                    ChildOf(root),
                ));
                if style.underline {
                    span.insert(Underline);
                }
                if style.strikethrough {
                    span.insert(Strikethrough);
                }
                if let Some(background) = style.background {
                    span.insert(TextBackgroundColor(background));
                }
                for &index in &active {
                    if let Some(TagDef::Custom(name)) = defs[index] {
                        apply_behavior(&mut span, behaviors, name, &attributes[index]);
                    }
                }
                let entity = span.id();
                state.spans.push(entity);
                for zone in zones {
                    state.zones[zone].spans.push(entity);
                }
            }
            Segment::Point {
                position,
                attribute: index,
            } => {
                let attribute = &attributes[index];
                match defs[index] {
                    Some(TagDef::Inline(inline)) => {
                        // The style and zones of the text around the point.
                        let around: Vec<usize> = attributes
                            .iter()
                            .enumerate()
                            .filter(|(_, a)| {
                                !a.is_point() && a.position <= position && position < a.end()
                            })
                            .map(|(i, _)| i)
                            .collect();
                        let style = style_for(&around);
                        let Some(image) = inline_image(inline, attribute, resources.icons, &style)
                        else {
                            continue;
                        };
                        let zones: Vec<usize> = around.iter().filter_map(|&i| zone_of[i]).collect();
                        let entity = commands
                            .spawn((
                                image,
                                RichSpan {
                                    root,
                                    zones: zones.clone(),
                                },
                                ChildOf(root),
                            ))
                            .id();
                        state.spans.push(entity);
                        for zone in zones {
                            state.zones[zone].spans.push(entity);
                        }
                    }
                    Some(TagDef::Custom(_)) => state.points.push(attribute.clone()),
                    _ => {}
                }
            }
        }
    }
}

fn apply_behavior(
    span: &mut EntityCommands,
    behaviors: Option<&TagBehaviors>,
    name: &str,
    attribute: &Attribute,
) {
    match behaviors.and_then(|b| b.build(name, &TagArgs::new(attribute))) {
        Some(scene) => {
            span.apply_scene(scene);
        }
        None => warn_once(&format!(
            "gildtext: no behavior registered for Custom(\"{name}\")"
        )),
    }
}

fn inline_image(
    inline: &data::Inline,
    attribute: &Attribute,
    icons: Option<&IconSetAsset>,
    style: &StyleState,
) -> Option<InlineImage> {
    match inline.source {
        data::InlineSource::Icon => {
            let name = attribute
                .value()
                .map(ToString::to_string)
                .unwrap_or_default();
            let Some(image) = icons.and_then(|icons| icons.icons.get(&name)) else {
                warn_once(&format!(
                    "gildtext: unknown icon [{}={name}/]",
                    attribute.name
                ));
                return None;
            };
            let height = inline.height.map(|h| style.size(h));
            let width = inline.width.map(|w| style.size(w));
            Some(InlineImage {
                image: image.clone(),
                height: height.or(width.is_none().then(|| style.current_px())),
                width,
                ..default()
            })
        }
    }
}

/// Logs a warning once per distinct message.
fn warn_once(message: &str) {
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<bevy::platform::collections::HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    if seen
        .lock()
        .map(|mut s| s.insert(message.to_owned()))
        .unwrap_or(false)
    {
        warn!("{message}");
    }
}

impl TagEvent {
    pub(crate) fn new(
        root: Entity,
        kind: TagEventKind,
        name: &str,
        zone: &Zone,
        rects: Vec<Rect>,
        pointer: Option<Vec2>,
    ) -> Self {
        let attribute = &zone.attribute;
        TagEvent {
            entity: root,
            kind,
            name: name.to_owned(),
            tag: attribute.name.clone(),
            value: attribute.value().map(ToString::to_string),
            properties: attribute.properties.clone(),
            spans: zone.spans.clone(),
            rects,
            pointer,
        }
    }
}
