//! Tags the game has marked as visited: their `visited_style` applies.

use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
};

use crate::{TagInfo, rich_text::RichTextState};

/// The tags the game has marked as visited, by tag name and main value: `("link", "ledger")`
/// for `[link=ledger]`. Every text showing such a tag gives it the tag's `visited_style`, now
/// and in texts composed later.
///
/// What "visited" means is up to the game: a link clicked, a page actually opened, a dialogue
/// read... Marking from a tag event takes one line, since the events deref to [`TagInfo`]:
///
/// ```no_run
/// # use bevy::prelude::*;
/// # use ramage_bevy::prelude::*;
/// fn links(event: On<TagClicked>, mut visited: ResMut<VisitedTags>) {
///     if event.name == "link_click" {
///         visited.mark(&event);
///     }
/// }
/// # App::new().add_observer(links);
/// ```
///
/// The set can be saved and restored with [`VisitedTags::iter`] and `collect`.
#[derive(Resource, Reflect, Debug, Clone, Default, PartialEq, Eq)]
#[reflect(Resource, Default, Debug, Clone, PartialEq)]
pub struct VisitedTags(HashMap<String, HashSet<String>>);

impl VisitedTags {
    /// Marks the tag of an event as visited. Returns whether it was not already.
    pub fn mark(&mut self, tag: &TagInfo) -> bool {
        self.mark_key(&tag.tag, tag.value.as_deref().unwrap_or_default())
    }

    /// Unmarks the tag of an event. Returns whether it was marked.
    pub fn unmark(&mut self, tag: &TagInfo) -> bool {
        self.unmark_key(&tag.tag, tag.value.as_deref().unwrap_or_default())
    }

    /// Whether the tag of an event is marked as visited.
    #[must_use]
    pub fn is_visited(&self, tag: &TagInfo) -> bool {
        self.is_visited_key(&tag.tag, tag.value.as_deref().unwrap_or_default())
    }

    /// Marks a tag by name and main value (`""` for a tag without one): `("link", "ledger")`.
    /// Returns whether it was not already.
    pub fn mark_key(&mut self, tag: impl Into<String>, value: impl Into<String>) -> bool {
        self.0.entry(tag.into()).or_default().insert(value.into())
    }

    /// Unmarks a tag by name and main value. Returns whether it was marked.
    pub fn unmark_key(&mut self, tag: &str, value: &str) -> bool {
        let Some(values) = self.0.get_mut(tag) else {
            return false;
        };
        let removed = values.remove(value);
        if values.is_empty() {
            self.0.remove(tag);
        }
        removed
    }

    /// Whether a tag, by name and main value, is marked as visited.
    #[must_use]
    pub fn is_visited_key(&self, tag: &str, value: &str) -> bool {
        self.0.get(tag).is_some_and(|values| values.contains(value))
    }

    /// Unmarks every tag.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The marked tags: name and main value.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().flat_map(|(tag, values)| {
            values
                .iter()
                .map(move |value| (tag.as_str(), value.as_str()))
        })
    }

    /// The number of marked tags.
    pub fn len(&self) -> usize {
        self.0.values().map(HashSet::len).sum()
    }

    /// Whether no tag is marked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<T: Into<String>, V: Into<String>> Extend<(T, V)> for VisitedTags {
    fn extend<I: IntoIterator<Item = (T, V)>>(&mut self, iter: I) {
        for (tag, value) in iter {
            self.mark_key(tag, value);
        }
    }
}

impl<T: Into<String>, V: Into<String>> FromIterator<(T, V)> for VisitedTags {
    fn from_iter<I: IntoIterator<Item = (T, V)>>(iter: I) -> Self {
        let mut visited = Self::default();
        visited.extend(iter);
        visited
    }
}

/// When [`VisitedTags`] changes, restyles the zones whose visited state changed.
pub(crate) fn refresh_visited(
    mut commands: Commands,
    visited: Option<Res<VisitedTags>>,
    mut roots: Query<&mut RichTextState>,
) {
    let Some(visited) = visited.filter(|v| v.is_changed()) else {
        return;
    };
    for mut state in &mut roots {
        let changed: Vec<usize> = state
            .zones
            .iter()
            .enumerate()
            .filter(|(_, zone)| {
                zone.visited_style.is_some() && zone.is_visited(&visited) != zone.visited
            })
            .map(|(index, _)| index)
            .collect();
        if changed.is_empty() {
            continue;
        }
        for &index in &changed {
            state.zones[index].visited ^= true;
        }
        crate::rich_text::restyle(&mut commands, &state, changed);
    }
}
