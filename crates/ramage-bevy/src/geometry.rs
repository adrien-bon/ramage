//! Where spans and inline images are on screen.

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    text::{ComputedTextBlock, TextLayoutInfo},
    ui::UiGlobalTransform,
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
}

impl BlockQuery<'_, '_> {
    /// Converts a rectangle local to a text block's content box into logical window
    /// coordinates.
    fn to_window(node: &ComputedNode, transform: &UiGlobalTransform, rect: Rect) -> Rect {
        let offset = node.content_box().min;
        let scale = node.inverse_scale_factor;
        let a = transform.transform_point2(rect.min + offset) * scale;
        let b = transform.transform_point2(rect.max + offset) * scale;
        Rect::from_corners(a, b)
    }

    /// Inline images of a block whose rectangle contains `point` (logical window coordinates).
    pub(crate) fn inline_at(&self, root: Entity, point: Vec2) -> Option<Entity> {
        let (_, info, node, transform) = self.blocks.get(root).ok()?;
        info.inline_boxes
            .iter()
            .find(|(_, _, rect)| Self::to_window(node, transform, *rect).contains(point))
            .map(|(entity, _, _)| *entity)
    }
}

/// Rectangles, in logical window coordinates, of a span (one per visual line) or of an inline
/// image. Empty until the text has been laid out.
pub(crate) fn span_rects(
    entity: Entity,
    parents: &Query<&ChildOf>,
    blocks: &BlockQuery,
) -> Vec<Rect> {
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
        .map(|rect| BlockQuery::to_window(node, transform, rect))
        .collect()
}
