//! Where spans and inline images are on screen.

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    text::{ComputedTextBlock, TextLayoutInfo},
    ui::{ComputedUiTargetCamera, UiGlobalTransform},
};

/// Layout data of text blocks.
#[derive(SystemParam)]
pub(crate) struct BlockQuery<'w, 's> {
    blocks: Query<
        'w,
        's,
        (
            &'static ComputedTextBlock,
            &'static TextLayoutInfo,
            &'static ComputedNode,
            &'static UiGlobalTransform,
        ),
    >,
    cameras: Query<'w, 's, &'static ComputedUiTargetCamera>,
    // Absent without `UiPlugin` (headless tests).
    ui_scale: Option<Res<'w, UiScale>>,
}

impl BlockQuery<'_, '_> {
    /// The UI camera of a text, once the UI has computed it.
    pub(crate) fn camera(&self, root: Entity) -> Option<Entity> {
        self.cameras.get(root).ok()?.get()
    }

    /// [`to_window`] with the current [`UiScale`].
    fn to_window(&self, node: &ComputedNode, transform: &UiGlobalTransform, rect: Rect) -> Rect {
        let ui_scale = self.ui_scale.as_ref().map_or(1., |scale| scale.0);
        to_window(node, transform, rect, ui_scale)
    }

    /// Inline images of a block whose rectangle contains `point` (logical coordinates of the
    /// render target).
    pub(crate) fn inline_at(&self, root: Entity, point: Vec2) -> Option<Entity> {
        let (_, info, node, transform) = self.blocks.get(root).ok()?;
        info.inline_boxes
            .iter()
            .find(|(_, _, rect)| self.to_window(node, transform, *rect).contains(point))
            .map(|(entity, _, _)| *entity)
    }
}

/// Layout data of text blocks, and the hierarchy to find the block of a span.
#[derive(SystemParam)]
pub(crate) struct Geometry<'w, 's> {
    pub(crate) blocks: BlockQuery<'w, 's>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Geometry<'_, '_> {
    /// Rectangles of a span (one per visual line) or of an inline image, in logical coordinates
    /// of the render target of the text's UI camera. Empty until the text has been laid out.
    pub(crate) fn span_rects(&self, entity: Entity) -> Vec<Rect> {
        span_rects(entity, &self.parents, &self.blocks)
    }
}

fn span_rects(entity: Entity, parents: &Query<&ChildOf>, blocks: &BlockQuery) -> Vec<Rect> {
    let mut root = entity;
    while !blocks.blocks.contains(root) {
        let Ok(child_of) = parents.get(root) else {
            return Vec::new();
        };
        root = child_of.parent();
    }
    let Ok((block, info, node, transform)) = blocks.blocks.get(root) else {
        return Vec::new();
    };
    let local: Vec<Rect> = match info.inline_boxes.iter().find(|(e, _, _)| *e == entity) {
        Some((_, _, rect)) => vec![*rect],
        None => {
            let Some(index) = block.entities().iter().position(|t| t.entity == entity) else {
                return Vec::new();
            };
            info.run_geometry
                .iter()
                .filter(|run| run.section_index == index as u32)
                .map(|run| run.bounds)
                .collect()
        }
    };
    local
        .into_iter()
        .map(|rect| blocks.to_window(node, transform, rect))
        .collect()
}

/// Converts a rectangle local to a text block's content box into logical coordinates of the
/// render target of the text's UI camera (the window, usually), where pointers are.
///
/// The UI is laid out in physical pixels; `inverse_scale_factor` divides by the target's scale
/// factor *and* `UiScale`, which would give UI coordinates: multiplying back by `ui_scale`
/// keeps only the target's scale factor.
fn to_window(
    node: &ComputedNode,
    transform: &UiGlobalTransform,
    rect: Rect,
    ui_scale: f32,
) -> Rect {
    let offset = node.content_box().min;
    let scale = node.inverse_scale_factor * ui_scale;
    let a = transform.transform_point2(rect.min + offset) * scale;
    let b = transform.transform_point2(rect.max + offset) * scale;
    Rect::from_corners(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node laid out for a target of scale factor `target` and a `UiScale` of `ui`, at
    /// (100, 60) physical pixels.
    fn node(target: f32, ui: f32) -> (ComputedNode, UiGlobalTransform) {
        let node = ComputedNode {
            inverse_scale_factor: 1. / (target * ui),
            ..default()
        };
        (node, UiGlobalTransform::from_xy(100., 60.))
    }

    #[test]
    fn rects_are_in_logical_pixels_of_the_target() {
        let rect = Rect::new(0., 0., 20., 10.);
        let (n, t) = node(2., 1.);
        assert_eq!(to_window(&n, &t, rect, 1.), Rect::new(50., 30., 60., 35.));
    }

    #[test]
    fn rects_ignore_the_ui_scale() {
        let rect = Rect::new(0., 0., 20., 10.);
        let (n, t) = node(2., 1.5);
        let got = to_window(&n, &t, rect, 1.5);
        let want = Rect::new(50., 30., 60., 35.);
        assert!(
            (got.min - want.min).length() < 1e-4 && (got.max - want.max).length() < 1e-4,
            "{got:?}"
        );
    }
}
