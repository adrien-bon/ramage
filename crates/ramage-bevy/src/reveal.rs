//! Typewriter effect: [`Reveal`] shows a [`RichText`](crate::RichText) progressively.
//!
//! The text is laid out once, in full; after each layout, the glyphs, underlines, backgrounds
//! and inline images not revealed yet are removed from [`TextLayoutInfo`]. Revealing more
//! text never lays the text out again, so it stays cheap on long texts, and the words do not
//! jump from one line to the next as they appear.

use bevy::{
    ecs::change_detection::Tick,
    platform::collections::HashMap,
    prelude::*,
    text::{ComputedTextBlock, PositionedGlyph, RunGeometry, TextLayoutInfo},
};

use ramage_core::Properties;

use crate::rich_text::RichTextState;

/// Reveals a [`RichText`](crate::RichText) progressively, at a given speed. A unit is a
/// grapheme (a visible character) or an inline image. `[pause=0.5/]` stops the reveal for half
/// a second (see [`PAUSE_BEHAVIOR`](crate::rich_text::PAUSE_BEHAVIOR)).
///
/// When the text's content changes, the reveal starts over. [`RevealFinished`] is emitted
/// on the entity once everything is shown.
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// # fn setup(mut commands: Commands) {
/// commands.spawn((
///     RichText::literal("Well…[pause=0.8/] the [b]iron[/b] price rises."),
///     Reveal::per_second(30.0),
/// ));
/// # }
/// ```
#[derive(Component, Debug, Clone)]
#[require(RevealLayout)]
pub struct Reveal {
    /// Units revealed per second.
    pub speed: f32,
    shown: f32,
    pause: f32,
    /// Index, in the timeline, of the next pause to wait for.
    next_pause: usize,
    /// Index, in the timeline, of the next self-closing span tag to announce.
    next_mark: usize,
    content: Option<u64>,
    finished: bool,
}

impl Reveal {
    /// Reveals `speed` units per second.
    #[must_use]
    pub fn per_second(speed: f32) -> Self {
        Self {
            speed,
            shown: 0.0,
            pause: 0.0,
            next_pause: 0,
            next_mark: 0,
            content: None,
            finished: false,
        }
    }

    /// Shows everything at once (the player skipped).
    pub fn skip(&mut self) {
        self.shown = f32::INFINITY;
        self.pause = 0.0;
    }

    /// Starts the reveal over, from the first unit: the text is shown again at `speed`, its
    /// pauses waited for and its self-closing tags announced again.
    pub fn restart(&mut self) {
        let (speed, content) = (self.speed, self.content);
        *self = Self::per_second(speed);
        self.content = content;
    }

    /// Whether the whole text is shown.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Units shown so far.
    #[must_use]
    pub fn shown(&self) -> usize {
        if self.shown.is_finite() {
            self.shown as usize
        } else {
            usize::MAX
        }
    }
}

/// Emitted on a [`Reveal`] entity when the reveal reaches a self-closing `span` tag
/// (`[sound=bell/]`, `[pause=0.5/]`...), to play a sound or a gesture in step with the text.
/// Each tag is announced once, in order; after [`Reveal::skip`], the remaining ones are
/// announced at once, before [`RevealFinished`].
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// fn sounds(event: On<RevealReachedTag>) {
///     if event.tag == "sound" {
///         info!("play {:?}", event.value);
///     }
/// }
/// # App::new().add_observer(sounds);
/// ```
///
/// Its fields are named like those of [`TagInfo`](crate::TagInfo).
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct RevealReachedTag {
    /// The text entity.
    pub entity: Entity,
    /// The tag: `sound` for `[sound=bell/]`.
    pub tag: String,
    /// The tag's main value, as text: `bell` for `[sound=bell/]`.
    pub value: Option<String>,
    /// All properties of the tag, main value included.
    pub properties: Properties,
    /// Grapheme position of the tag in the text.
    pub position: usize,
}

/// Emitted on a [`Reveal`] entity when the whole text is shown.
#[derive(EntityEvent, Debug, Clone, Copy)]
pub struct RevealFinished {
    /// The text entity.
    pub entity: Entity,
}

/// The full layout of a revealed text, kept to cut it down as the reveal progresses.
#[derive(Component, Debug, Default)]
pub struct RevealLayout {
    glyphs: Vec<PositionedGlyph>,
    runs: Vec<RunGeometry>,
    boxes: Vec<(Entity, bevy::text::InlineBoxKind, Rect)>,
    /// Tick of our last write, to tell it apart from a new layout.
    written: Option<Tick>,
    /// Units shown by the last write.
    applied: Option<usize>,
}

/// Advances every running reveal.
pub(crate) fn advance(
    mut commands: Commands,
    time: Res<Time>,
    mut reveals: Query<(Entity, &mut Reveal, &RichTextState)>,
) {
    let delta = time.delta_secs();
    for (entity, mut reveal, state) in &mut reveals {
        if !state.is_composed() {
            continue;
        }
        if reveal.content != Some(state.content) {
            // New content: start over.
            let speed = reveal.speed;
            *reveal = Reveal::per_second(speed);
            reveal.content = Some(state.content);
        }
        if reveal.finished {
            continue;
        }
        let timeline = &state.timeline;
        let total = timeline.units as f32;
        if reveal.shown.is_finite() {
            let mut budget = delta;
            if reveal.pause > 0.0 {
                let used = budget.min(reveal.pause);
                reveal.pause -= used;
                budget -= used;
            }
            if reveal.pause <= 0.0 && budget > 0.0 {
                let mut target = reveal.shown + budget * reveal.speed.max(0.0);
                // Stop at the next pause not waited for yet. Pauses are in timeline order, so
                // two pauses at the same unit both wait.
                if let Some(&(unit, seconds)) = timeline.pauses.get(reveal.next_pause)
                    && (unit as f32) <= target
                {
                    target = unit as f32;
                    reveal.pause = seconds;
                    reveal.next_pause += 1;
                }
                reveal.shown = target;
            }
        }
        // Announce the self-closing span tags reached (all of them after a skip).
        let reached = reveal.shown;
        while let Some(&(unit, point)) = timeline.marks.get(reveal.next_mark)
            && unit as f32 <= reached
        {
            reveal.next_mark += 1;
            if let Some(attribute) = state.points.get(point) {
                commands.trigger(RevealReachedTag {
                    entity,
                    tag: attribute.name.clone(),
                    value: attribute.value().map(ToString::to_string),
                    properties: attribute.properties.clone(),
                    position: attribute.position,
                });
            }
        }
        // Finished once everything is shown and a final pause, if any, is over.
        if reveal.shown >= total && (reveal.pause <= 0.0 || !reveal.shown.is_finite()) {
            reveal.shown = f32::INFINITY;
            reveal.finished = true;
            commands.trigger(RevealFinished { entity });
        }
    }
}

/// Cuts the layout of revealed texts down to what is shown. Runs after the UI layout.
pub(crate) fn apply(
    mut texts: Query<(
        &Reveal,
        &RichTextState,
        &ComputedTextBlock,
        &mut TextLayoutInfo,
        &mut RevealLayout,
    )>,
) {
    for (reveal, state, block, mut info, mut full) in &mut texts {
        let relaid = info.is_changed() && Some(info.last_changed()) != full.written;
        if relaid {
            full.glyphs = info.glyphs.clone();
            full.runs = info.run_geometry.clone();
            full.boxes = info.inline_boxes.clone();
            full.applied = None;
        }
        let shown = reveal.shown();
        if full.applied == Some(shown) {
            continue;
        }
        let layout = cut(&full, block, state, shown);
        info.glyphs = layout.0;
        info.run_geometry = layout.1;
        info.inline_boxes = layout.2;
        full.written = Some(info.last_changed());
        full.applied = Some(shown);
    }
}

/// Puts the full layout back when [`Reveal`] is removed.
pub(crate) fn restore(
    mut removed: RemovedComponents<Reveal>,
    mut texts: Query<(&mut TextLayoutInfo, &mut RevealLayout)>,
) {
    for entity in removed.read() {
        if let Ok((mut info, mut full)) = texts.get_mut(entity)
            && full.applied.is_some()
        {
            info.glyphs = std::mem::take(&mut full.glyphs);
            info.run_geometry = std::mem::take(&mut full.runs);
            info.inline_boxes = std::mem::take(&mut full.boxes);
            *full = RevealLayout::default();
        }
    }
}

type Layout = (
    Vec<PositionedGlyph>,
    Vec<RunGeometry>,
    Vec<(Entity, bevy::text::InlineBoxKind, Rect)>,
);

/// The part of the layout covering the first `shown` units.
fn cut(
    full: &RevealLayout,
    block: &ComputedTextBlock,
    state: &RichTextState,
    shown: usize,
) -> Layout {
    let items: HashMap<Entity, (usize, usize)> = state
        .timeline
        .items
        .iter()
        .map(|&(entity, start, len)| (entity, (start, len)))
        .collect();
    // Units shown, out of the units, of each section (text span or image).
    let sections: Vec<(usize, usize)> = block
        .entities()
        .iter()
        .map(|section| match items.get(&section.entity) {
            Some(&(start, len)) => (shown.saturating_sub(start).min(len), len),
            // Not ours (the root's own empty text): always shown.
            None => (usize::MAX, usize::MAX),
        })
        .collect();
    let section = |index: u32| sections.get(index as usize).copied().unwrap_or((0, 0));

    // Glyphs: in each section, the first glyphs in proportion to the units shown (glyphs and
    // graphemes match one to one in most scripts, and always at section boundaries).
    let mut glyph_counts: HashMap<u32, usize> = HashMap::default();
    for glyph in &full.glyphs {
        *glyph_counts.entry(glyph.section_index).or_default() += 1;
    }
    let mut seen: HashMap<u32, usize> = HashMap::default();
    let glyphs: Vec<PositionedGlyph> = full
        .glyphs
        .iter()
        .filter(|glyph| {
            let (shown, len) = section(glyph.section_index);
            let count = glyph_counts[&glyph.section_index];
            let index = seen.entry(glyph.section_index).or_default();
            *index += 1;
            if shown >= len {
                return true;
            }
            let visible = (shown * count).div_ceil(len.max(1));
            *index <= visible
        })
        .cloned()
        .collect();

    // Underlines and backgrounds: whole runs of fully shown sections, cut at the last shown
    // glyph otherwise.
    let runs = full
        .runs
        .iter()
        .filter_map(|run| {
            let (shown, len) = section(run.section_index);
            if shown >= len {
                return Some(run.clone());
            }
            if shown == 0 {
                return None;
            }
            let right = glyphs
                .iter()
                .filter(|g| g.section_index == run.section_index)
                .filter(|g| run.bounds.min.y <= g.position.y && g.position.y <= run.bounds.max.y)
                .map(|g| g.position.x + g.atlas_info.rect.width() / 2.0)
                .reduce(f32::max)?;
            let mut run = run.clone();
            run.bounds.max.x = right.min(run.bounds.max.x);
            Some(run)
        })
        .collect();

    let boxes = full
        .boxes
        .iter()
        .filter(|(entity, _, _)| {
            items
                .get(entity)
                .is_none_or(|&(start, len)| shown >= start + len)
        })
        .cloned()
        .collect();
    (glyphs, runs, boxes)
}
