//! Events emitted by interactive tags, and the systems that produce them.

use bevy::{
    camera::NormalizedRenderTarget,
    ecs::{entity::ContainsEntity, system::SystemParam},
    picking::{
        events::PointerClick,
        hover::HoverMap,
        pointer::{PointerButton, PointerId, PointerLocation},
    },
    platform::collections::HashMap,
    prelude::*,
    window::{CursorIcon, SystemCursorIcon},
};
use ramage_core::{Properties, assets::Cursor};

use crate::{
    geometry::{BlockQuery, Geometry},
    rich_text::{RichSpan, RichTextState, Zone, restyle},
};

/// What a tag event says about the tag. The events deref to it: `event.name`, `event.value`.
///
/// Plain data: build one in a test to trigger an event or call
/// [`VisitedTags::mark`](crate::VisitedTags::mark).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TagInfo {
    /// The name given by the tag sheet: `{ "emit": "show_tooltip" }` gives `show_tooltip`.
    pub name: String,
    /// The tag: `term` for `[term=iron_price]`.
    pub tag: String,
    /// The tag's main value, as text: `iron_price` for `[term=iron_price]`.
    pub value: Option<String>,
    /// All properties of the tag, main value included.
    pub properties: Properties,
    /// Spans and inline images covered by the tag.
    pub spans: Vec<Entity>,
    /// Their rectangles on screen, one per visual line, in logical coordinates of the render
    /// target of the text's UI camera (the window, for the usual primary camera). Empty if the
    /// text was not laid out yet.
    pub rects: Vec<Rect>,
    /// The UI camera the text is rendered by, when known: put `UiTargetCamera(camera)` on a
    /// tooltip so that it shows on the same camera as the text.
    pub camera: Option<Entity>,
}

impl TagInfo {
    /// The rectangle enclosing all of [`TagInfo::rects`], to anchor a tooltip. In the same
    /// coordinates: those of the render target of [`TagInfo::camera`].
    #[must_use]
    pub fn anchor(&self) -> Option<Rect> {
        self.rects.iter().copied().reduce(|a, b| a.union(b))
    }

    /// The information of a zone, under the event name `name`.
    pub(crate) fn new(name: &str, root: Entity, zone: &Zone, geometry: &Geometry) -> Self {
        let attribute = &zone.attribute;
        Self {
            name: name.to_owned(),
            tag: attribute.name.clone(),
            value: zone.value.clone(),
            properties: attribute.properties.clone(),
            spans: zone.spans.clone(),
            rects: zone
                .spans
                .iter()
                .flat_map(|span| geometry.span_rects(*span))
                .collect(),
            camera: geometry.blocks.camera(root),
        }
    }
}

macro_rules! deref_to_info {
    ($($event:ty),*) => {$(
        impl std::ops::Deref for $event {
            type Target = TagInfo;

            fn deref(&self) -> &TagInfo {
                &self.info
            }
        }
    )*};
}

/// A pointer entered the text of a tag with `onHover`. Triggered on the
/// [`RichText`](crate::RichText) entity: observe it there, or globally.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// fn show_tooltip(event: On<TagHovered>) {
///     if event.name == "term_hover" {
///         info!("tooltip for {:?} at {:?}", event.value, event.anchor());
///     }
/// }
///
/// fn hide_tooltip(event: On<TagUnhovered>) {
///     if event.name == "term_hover" {
///         info!("hide the tooltip");
///     }
/// }
/// # App::new().add_observer(show_tooltip).add_observer(hide_tooltip);
/// ```
#[derive(EntityEvent, Debug, Clone)]
pub struct TagHovered {
    /// The [`RichText`](crate::RichText) entity.
    pub entity: Entity,
    /// The tag.
    pub info: TagInfo,
    /// Pointer position, in logical coordinates of the pointer's render target (the window,
    /// usually).
    pub pointer: Vec2,
}

/// No pointer is over the text of a tag with `onHover` anymore, or the tag is gone (new
/// text, [`RichText`](crate::RichText) removed, entity despawned). Carries the `onHover`
/// name, like [`TagHovered`].
#[derive(EntityEvent, Debug, Clone)]
pub struct TagUnhovered {
    /// The [`RichText`](crate::RichText) entity.
    pub entity: Entity,
    /// The tag.
    pub info: TagInfo,
}

/// The text of a tag with `onClick` was clicked with the primary button. The other buttons
/// are left to the game (a middle click that locks a tooltip, a context menu...).
///
/// Nested interactive tags each get their click: `[link=a]see [link=b]this[/link][/link]`
/// clicked on `this` triggers one `TagClicked` for `a`, then one for `b` (in the order of
/// their opening tags, outermost first). Nothing stops the others: an observer that only
/// wants the innermost tag keeps the last event of the frame.
#[derive(EntityEvent, Debug, Clone)]
pub struct TagClicked {
    /// The [`RichText`](crate::RichText) entity.
    pub entity: Entity,
    /// The tag.
    pub info: TagInfo,
    /// Pointer position, in logical coordinates of the pointer's render target (the window,
    /// usually).
    pub pointer: Vec2,
}

deref_to_info!(TagHovered, TagUnhovered, TagClicked);

/// Finds the zones under a pointer from what picking hit.
#[derive(SystemParam)]
pub(crate) struct ZoneLookup<'w, 's> {
    spans: Query<'w, 's, &'static RichSpan>,
    roots: Query<'w, 's, (), With<RichTextState>>,
}

impl ZoneLookup<'_, '_> {
    /// Zones of `entity`, an entity hit by a pointer: a span, or a text root (then the pointer
    /// may be over one of its inline images, which picking does not report on their own).
    fn zones_at(
        &self,
        entity: Entity,
        position: Option<Vec2>,
        blocks: &BlockQuery,
    ) -> Option<(Entity, &[usize])> {
        let span = match self.spans.get(entity) {
            Ok(span) => span,
            Err(_) if self.roots.contains(entity) => {
                let image = blocks.inline_at(entity, position?)?;
                self.spans.get(image).ok()?
            }
            Err(_) => return None,
        };
        Some((span.root, &span.zones))
    }
}

/// What picking says about the pointers.
#[derive(SystemParam)]
pub(crate) struct Pointers<'w, 's> {
    hover_map: Option<Res<'w, HoverMap>>,
    locations: Query<'w, 's, (&'static PointerId, &'static PointerLocation)>,
}

/// The cursor each window had before ramage set one, to restore it afterwards.
#[derive(Default)]
pub(crate) struct CursorOverride {
    previous: HashMap<Entity, CursorIcon>,
}

/// Computes the hovered zones of every text from the hover map, and emits hover / unhover
/// events; sets the window cursor.
pub(crate) fn track_hover(
    mut commands: Commands,
    pointers: Pointers,
    lookup: ZoneLookup,
    mut roots: Query<(Entity, &mut RichTextState)>,
    geometry: Geometry,
    windows: Query<(Entity, Option<&CursorIcon>), With<Window>>,
    mut cursor: Local<CursorOverride>,
) {
    // Where each pointer is, and the window it is over (none for a pointer on an image or a
    // texture: it sets no cursor).
    let locations: HashMap<PointerId, (Vec2, Option<Entity>)> = pointers
        .locations
        .iter()
        .filter_map(|(id, location)| {
            let location = location.location()?;
            let window = match &location.target {
                NormalizedRenderTarget::Window(window) => Some(window.entity()),
                _ => None,
            };
            Some((*id, (location.position, window)))
        })
        .collect();
    let mut now: HashMap<Entity, (Vec<usize>, Option<Vec2>)> = HashMap::default();
    // Per window, the zones its pointers are over, by text.
    let mut over: HashMap<Entity, Vec<(Entity, &[usize])>> = HashMap::default();
    if let Some(hover_map) = &pointers.hover_map {
        for (pointer, hits) in hover_map.iter() {
            let (position, window) = match locations.get(pointer) {
                Some(&(position, window)) => (Some(position), window),
                None => (None, None),
            };
            for entity in hits.keys() {
                if let Some((root, zones)) = lookup.zones_at(*entity, position, &geometry.blocks) {
                    let entry = now.entry(root).or_default();
                    entry.0.extend_from_slice(zones);
                    entry.1 = entry.1.or(position);
                    if let Some(window) = window {
                        over.entry(window).or_default().push((root, zones));
                    }
                }
            }
        }
    }

    for (root, mut state) in &mut roots {
        let (mut zones, pointer) = now.remove(&root).unwrap_or_default();
        zones.sort_unstable();
        zones.dedup();
        if zones == state.hovered {
            continue;
        }
        let state = &mut *state;
        let left = state.hovered.iter().filter(|z| !zones.contains(z));
        let entered = zones.iter().filter(|z| !state.hovered.contains(z));
        for &zone in left {
            let zone = &state.zones[zone];
            if let Some(name) = &zone.on_hover {
                commands.trigger(TagUnhovered {
                    entity: root,
                    info: TagInfo::new(name, root, zone, &geometry),
                });
            }
        }
        for &zone in entered {
            let zone = &state.zones[zone];
            // Picking needs the pointer's position: it is known for any hovered zone.
            if let (Some(name), Some(pointer)) = (&zone.on_hover, pointer) {
                commands.trigger(TagHovered {
                    entity: root,
                    info: TagInfo::new(name, root, zone, &geometry),
                    pointer,
                });
            }
        }
        let changed: Vec<usize> = state
            .hovered
            .iter()
            .chain(&zones)
            .copied()
            .filter(|z| !(state.hovered.contains(z) && zones.contains(z)))
            .collect();
        state.hovered = zones;
        restyle(&mut commands, state, changed);
    }

    // The cursor of each window: set while one of its pointers is over a zone that asks for
    // one, restored when leaving it.
    let mut wanted: HashMap<Entity, Cursor> = HashMap::default();
    for (window, hits) in over {
        for (root, zones) in hits {
            let Ok((_, state)) = roots.get(root) else {
                continue;
            };
            let mut zones = zones.to_vec();
            zones.sort_unstable();
            if let Some(c) = innermost_cursor(&zones, &state.zones) {
                wanted.insert(window, c);
            }
        }
    }
    // A closed window is forgotten.
    cursor
        .previous
        .retain(|window, _| windows.contains(*window));
    for (window, current) in &windows {
        match wanted.get(&window) {
            Some(&wanted) => {
                let icon = CursorIcon::from(system_cursor(wanted));
                if current != Some(&icon) {
                    cursor
                        .previous
                        .entry(window)
                        .or_insert_with(|| current.cloned().unwrap_or_default());
                    commands.entity(window).insert(icon);
                }
            }
            None => {
                if let Some(previous) = cursor.previous.remove(&window) {
                    commands.entity(window).insert(previous);
                }
            }
        }
    }
}

/// The cursor of the innermost hovered zone that asks for one. Zones are in the order of their
/// opening tags, so a nested tag comes after the tags around it.
fn innermost_cursor(hovered: &[usize], zones: &[Zone]) -> Option<Cursor> {
    hovered.iter().rev().find_map(|&z| zones[z].cursor)
}

fn system_cursor(cursor: Cursor) -> SystemCursorIcon {
    match cursor {
        Cursor::Default => SystemCursorIcon::Default,
        Cursor::Pointer => SystemCursorIcon::Pointer,
        Cursor::Text => SystemCursorIcon::Text,
        Cursor::Help => SystemCursorIcon::Help,
        Cursor::NotAllowed => SystemCursorIcon::NotAllowed,
        _ => SystemCursorIcon::Default,
    }
}

/// Turns primary-button clicks on spans (or on inline images) into click events.
pub(crate) fn on_click(
    click: On<PointerClick>,
    mut commands: Commands,
    lookup: ZoneLookup,
    roots: Query<&RichTextState>,
    geometry: Geometry,
) {
    // Clicks bubble up from spans to the root: handle each click once, where it started.
    // Only the primary button clicks a tag: the others are free for the game (a middle click
    // that locks a tooltip, a context menu...).
    if click.event_target() != click.original_event_target()
        || click.button != PointerButton::Primary
    {
        return;
    }
    let position = click.pointer.position;
    let Some((root, zones)) = lookup.zones_at(click.entity, Some(position), &geometry.blocks)
    else {
        return;
    };
    let Ok(state) = roots.get(root) else {
        return;
    };
    for &zone in zones {
        let Some(zone) = state.zones.get(zone) else {
            continue;
        };
        if let Some(name) = &zone.on_click {
            commands.trigger(TagClicked {
                entity: root,
                info: TagInfo::new(name, root, zone, &geometry),
                pointer: position,
            });
        }
    }
}
