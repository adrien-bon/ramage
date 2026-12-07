//! Events emitted by interactive tags, and the systems that produce them.

use bevy::{
    picking::{
        events::PointerClick,
        hover::HoverMap,
        pointer::{PointerButton, PointerId, PointerLocation},
    },
    platform::collections::HashMap,
    prelude::*,
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon},
};
use ramage_core::{Properties, assets::Cursor};

use crate::{
    geometry::{BlockQuery, span_rects},
    rich_text::{RichSpan, RichTextState, Zone},
};

/// What happened to an interactive tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagEventKind {
    /// A pointer entered the tag's text.
    Hover,
    /// No pointer is over the tag's text anymore, or the tag is gone (new text, removed
    /// [`RichText`](crate::RichText), despawned entity).
    Unhover,
    /// The tag's text was clicked with the primary button.
    Click,
}

/// Emitted on the [`RichText`](crate::RichText) entity when a wrapper or custom tag with
/// `on_hover` or `on_click` is hovered, left or clicked. Observe it on the entity, or globally:
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// fn tooltips(event: On<TagEvent>) {
///     if event.kind == TagEventKind::Hover && event.name == "show_tooltip" {
///         info!("tooltip for {:?} at {:?}", event.value, event.anchor());
///     }
/// }
/// # App::new().add_observer(tooltips);
/// ```
#[derive(EntityEvent, Debug, Clone)]
#[non_exhaustive]
pub struct TagEvent {
    /// The [`RichText`](crate::RichText) entity.
    pub entity: Entity,
    /// Hover, unhover or click.
    pub kind: TagEventKind,
    /// The name given by the tag sheet: `Emit("show_tooltip")` gives `show_tooltip`.
    pub name: String,
    /// The tag: `term` for `[term=iron_price]`.
    pub tag: String,
    /// The tag's main value, as text: `iron_price` for `[term=iron_price]`.
    pub value: Option<String>,
    /// All properties of the tag, main value included.
    pub properties: Properties,
    /// Spans and inline images covered by the tag.
    pub spans: Vec<Entity>,
    /// Their rectangles on screen, in logical window coordinates, one per visual line. Empty
    /// if the text was not laid out yet.
    pub rects: Vec<Rect>,
    /// Pointer position (logical window coordinates), for hover and click.
    pub pointer: Option<Vec2>,
}

impl TagEvent {
    /// The rectangle enclosing all of [`TagEvent::rects`], to anchor a tooltip.
    pub fn anchor(&self) -> Option<Rect> {
        self.rects.iter().copied().reduce(|a, b| a.union(b))
    }
}

/// Zones of `entity`, an entity hit by a pointer: a span, or a text root (then the pointer may
/// be over one of its inline images, which picking does not report on their own).
fn zones_at<'a>(
    entity: Entity,
    position: Option<Vec2>,
    spans: &'a Query<&RichSpan>,
    roots: &Query<(), With<RichTextState>>,
    blocks: &BlockQuery,
) -> Option<(Entity, &'a [usize])> {
    let span = match spans.get(entity) {
        Ok(span) => span,
        Err(_) if roots.contains(entity) => {
            let image = blocks.inline_at(entity, position?)?;
            spans.get(image).ok()?
        }
        Err(_) => return None,
    };
    Some((span.root, &span.zones))
}

/// The cursor ramage set on the window, to restore the previous one afterwards.
#[derive(Default)]
pub(crate) struct CursorOverride {
    previous: Option<CursorIcon>,
}

/// Computes the hovered zones of every text from the hover map, and emits hover / unhover
/// events; sets the window cursor.
#[allow(clippy::too_many_arguments)]
pub(crate) fn track_hover(
    mut commands: Commands,
    hover_map: Option<Res<HoverMap>>,
    pointers: Query<(&PointerId, &PointerLocation)>,
    spans: Query<&RichSpan>,
    probe: Query<(), With<RichTextState>>,
    mut roots: Query<(Entity, &mut RichTextState)>,
    blocks: BlockQuery,
    parents: Query<&ChildOf>,
    window: Query<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    mut cursor: Local<CursorOverride>,
) {
    let positions: HashMap<PointerId, Vec2> = pointers
        .iter()
        .filter_map(|(id, location)| Some((*id, location.location()?.position)))
        .collect();
    let mut now: HashMap<Entity, (Vec<usize>, Option<Vec2>)> = HashMap::default();
    if let Some(hover_map) = &hover_map {
        for (pointer, hits) in hover_map.iter() {
            let position = positions.get(pointer).copied();
            for entity in hits.keys() {
                if let Some((root, zones)) = zones_at(*entity, position, &spans, &probe, &blocks) {
                    let entry = now.entry(root).or_default();
                    entry.0.extend_from_slice(zones);
                    entry.1 = entry.1.or(position);
                }
            }
        }
    }

    let mut wanted_cursor = None;
    for (root, mut state) in &mut roots {
        let (mut zones, pointer) = now.remove(&root).unwrap_or_default();
        zones.sort_unstable();
        zones.dedup();
        if zones == state.hovered {
            if let Some(c) = innermost_cursor(&zones, &state.zones) {
                wanted_cursor = Some(c);
            }
            continue;
        }
        let state = &mut *state;
        let left = state.hovered.iter().filter(|z| !zones.contains(z));
        let entered = zones.iter().filter(|z| !state.hovered.contains(z));
        for (kind, &zone) in left
            .map(|z| (TagEventKind::Unhover, z))
            .chain(entered.map(|z| (TagEventKind::Hover, z)))
        {
            let zone = &state.zones[zone];
            if let Some(name) = &zone.on_hover {
                let rects = zone
                    .spans
                    .iter()
                    .flat_map(|span| span_rects(*span, &parents, &blocks))
                    .collect();
                commands.trigger(TagEvent::new(root, kind, name, zone, rects, pointer));
            }
        }
        if let Some(c) = innermost_cursor(&zones, &state.zones) {
            wanted_cursor = Some(c);
        }
        state.hovered = zones;
    }

    // The cursor: set while over a zone that asks for one, restored when leaving it.
    let Ok((window, current)) = window.single() else {
        return;
    };
    match wanted_cursor {
        Some(wanted) => {
            let icon = CursorIcon::from(system_cursor(wanted));
            if current != Some(&icon) {
                if cursor.previous.is_none() {
                    cursor.previous = Some(current.cloned().unwrap_or_default());
                }
                commands.entity(window).insert(icon);
            }
        }
        None => {
            if let Some(previous) = cursor.previous.take() {
                commands.entity(window).insert(previous);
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
    spans: Query<&RichSpan>,
    probe: Query<(), With<RichTextState>>,
    roots: Query<&RichTextState>,
    blocks: BlockQuery,
    parents: Query<&ChildOf>,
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
    let Some((root, zones)) = zones_at(click.entity, Some(position), &spans, &probe, &blocks)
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
            let rects = zone
                .spans
                .iter()
                .flat_map(|span| span_rects(*span, &parents, &blocks))
                .collect();
            commands.trigger(TagEvent::new(
                root,
                TagEventKind::Click,
                name,
                zone,
                rects,
                Some(position),
            ));
        }
    }
}
