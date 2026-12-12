//! The pointer driven by the timeline: where it goes, its clicks, and the cursor drawn in its
//! place (a screenshot does not show the system cursor).

use bevy::{
    asset::RenderAssetUsages,
    camera::NormalizedRenderTarget,
    ecs::system::SystemParam,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput},
    prelude::*,
    text::{ComputedTextBlock, TextLayoutInfo},
    ui::UiGlobalTransform,
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon, WindowRef},
};

use crate::Overlay;

/// What a `move` goes to.
#[derive(Clone, Debug)]
pub(crate) enum Target {
    /// The `nth` text span (top to bottom, then left to right) whose text is `text`.
    Span { text: String, nth: usize },
    /// The `nth` inline image (icon) on screen, top to bottom, then left to right.
    Icon(usize),
    /// A point, in logical pixels of the window (the size requested by `window`).
    Point(Vec2),
}

impl Target {
    /// Parses `span <text…>`, `nth_span <n> <text…>`, `icon <n>` or `point <x> <y>`.
    pub(crate) fn parse(args: &[&str]) -> Option<Self> {
        let num = |i: usize| args.get(i).and_then(|s| s.parse::<f32>().ok());
        let index = |i: usize| args.get(i).and_then(|s| s.parse::<usize>().ok());
        Some(match *args.first()? {
            "span" if args.len() > 1 => Self::Span {
                text: args[1..].join(" "),
                nth: 0,
            },
            "nth_span" if args.len() > 2 => Self::Span {
                text: args[2..].join(" "),
                nth: index(1)?,
            },
            "icon" => Self::Icon(index(1)?),
            "point" => Self::Point(Vec2::new(num(1)?, num(2)?)),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Button {
    Primary,
    Middle,
}

impl From<Button> for PointerButton {
    fn from(button: Button) -> Self {
        match button {
            Button::Primary => PointerButton::Primary,
            Button::Middle => PointerButton::Middle,
        }
    }
}

struct Motion {
    from: Option<Vec2>,
    target: Target,
    start: u32,
    frames: u32,
}

/// State of the pointer driven by the timeline.
#[derive(Resource, Default)]
pub(crate) struct Pointer {
    /// Current frame of the timeline.
    pub(crate) frame: u32,
    /// Where the pointer is, in logical pixels of the window: `None` until the first `move`.
    position: Option<Vec2>,
    motion: Option<Motion>,
    press: Option<Button>,
    release: Option<Button>,
}

impl Pointer {
    pub(crate) fn start_move(&mut self, target: Target, frame: u32, frames: u32) {
        self.motion = Some(Motion {
            from: self.position,
            target,
            start: frame,
            frames: frames.max(1),
        });
    }

    pub(crate) fn click(&mut self, button: Button) {
        self.press = Some(button);
    }
}

/// Moves the pointer along the current motion and sends its clicks, as `PointerInput`
/// messages: picking, hover and clicks then work as with a real mouse.
pub(crate) fn drive_pointer(
    mut pointer: ResMut<Pointer>,
    window: Single<(Entity, &mut Window), With<PrimaryWindow>>,
    geometry: Geometry,
    mut input: MessageWriter<PointerInput>,
) {
    let (window_entity, mut window) = window.into_inner();
    let Some(target) = WindowRef::Primary.normalize(Some(window_entity)) else {
        return;
    };
    let location = |position: Vec2| Location {
        target: NormalizedRenderTarget::Window(target),
        position,
    };

    if let Some(motion) = &pointer.motion {
        match geometry.resolve(&motion.target, window.scale_factor()) {
            Some(goal) => {
                // The first move enters from below the window.
                let from = motion
                    .from
                    .unwrap_or(Vec2::new(window.width() * 0.6, window.height() + 30.));
                let x = (pointer.frame.saturating_sub(motion.start) as f32 / motion.frames as f32)
                    .min(1.);
                let x = x * x * (3. - 2. * x); // smoothstep
                let position = from.lerp(goal, x);
                let delta = position - pointer.position.unwrap_or(position);
                if pointer.position != Some(position) {
                    input.write(PointerInput::new(
                        PointerId::Mouse,
                        location(position),
                        PointerAction::Move { delta },
                    ));
                    pointer.position = Some(position);
                    // For code that reads the system cursor rather than the picking pointer
                    // (`bevy_nested_tooltips` places its tooltips with it). Winit moves the
                    // system cursor there too.
                    window.set_cursor_position(Some(position));
                }
                if x >= 1. {
                    pointer.motion = None;
                }
            }
            None => {
                warn!("Showcase: no target {:?} on screen", motion.target);
                pointer.motion = None;
            }
        }
    }

    let Some(position) = pointer.position else {
        return;
    };
    if let Some(button) = pointer.release.take() {
        input.write(PointerInput::new(
            PointerId::Mouse,
            location(position),
            PointerAction::Release(button.into()),
        ));
    }
    if let Some(button) = pointer.press.take() {
        input.write(PointerInput::new(
            PointerId::Mouse,
            location(position),
            PointerAction::Press(button.into()),
        ));
        pointer.release = Some(button);
    }
}

/// Layout data of the texts on screen, to find where a span or an icon is.
#[derive(SystemParam)]
pub(crate) struct Geometry<'w, 's> {
    blocks: Query<
        'w,
        's,
        (
            &'static ComputedTextBlock,
            &'static TextLayoutInfo,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static InheritedVisibility,
        ),
        Without<Overlay>,
    >,
    texts: Query<'w, 's, &'static Text>,
    spans: Query<'w, 's, &'static TextSpan>,
}

impl Geometry<'_, '_> {
    /// The center of the target, in logical pixels of the window.
    fn resolve(&self, target: &Target, window_scale: f32) -> Option<Vec2> {
        let scale = 1. / window_scale;
        let (rects, nth) = match target {
            Target::Point(point) => return Some(*point),
            Target::Span { text, nth } => (self.span_rects(text, scale), *nth),
            Target::Icon(nth) => (self.icon_rects(scale), *nth),
        };
        let mut rects = rects;
        // Reading order: top to bottom, then left to right.
        rects.sort_by(|a, b| {
            (a.min.y.round(), a.min.x)
                .partial_cmp(&(b.min.y.round(), b.min.x))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        rects.get(nth).map(Rect::center)
    }

    /// The first rectangle of each visible span whose text is `wanted`.
    fn span_rects(&self, wanted: &str, scale: f32) -> Vec<Rect> {
        let mut rects = Vec::new();
        for (block, info, node, transform, visibility) in &self.blocks {
            if !visibility.get() {
                continue;
            }
            for (index, entity) in block.entities().iter().enumerate() {
                let text = self
                    .spans
                    .get(entity.entity)
                    .map(|s| s.0.as_str())
                    .or_else(|_| self.texts.get(entity.entity).map(|t| t.0.as_str()));
                if text.map(str::trim) != Ok(wanted) {
                    continue;
                }
                let first = info
                    .run_geometry
                    .iter()
                    .find(|run| run.section_index as usize == index)
                    .map(|run| run.bounds);
                rects.extend(first.map(|rect| to_window(node, transform, rect, scale)));
            }
        }
        rects
    }

    /// The rectangles of the visible inline images.
    fn icon_rects(&self, scale: f32) -> Vec<Rect> {
        self.blocks
            .iter()
            .filter(|(.., visibility)| visibility.get())
            .flat_map(|(_, info, node, transform, _)| {
                info.inline_boxes
                    .iter()
                    .map(move |(_, _, rect)| to_window(node, transform, *rect, scale))
            })
            .collect()
    }
}

/// Converts a rectangle local to a text block's content box into logical coordinates of the
/// window: `scale` is the inverse of the window's scale factor.
fn to_window(node: &ComputedNode, transform: &UiGlobalTransform, rect: Rect, scale: f32) -> Rect {
    let offset = node.content_box().min;
    let a = transform.transform_point2(rect.min + offset) * scale;
    let b = transform.transform_point2(rect.max + offset) * scale;
    Rect::from_corners(a, b)
}

/// Images of the drawn cursor, and the point of each image that is the pointer's position.
#[derive(Resource)]
pub(crate) struct CursorImages {
    arrow: Handle<Image>,
    pointer: Handle<Image>,
    help: Handle<Image>,
}

const CURSOR_SIZE: f32 = 28.;

#[derive(Component)]
pub(crate) struct DrawnCursor;

pub(crate) fn spawn_cursor(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut load = |bytes: &[u8]| {
        images.add(
            Image::from_buffer(
                bytes,
                ImageType::Extension("png"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::linear(),
                RenderAssetUsages::RENDER_WORLD,
            )
            .expect("valid cursor image"),
        )
    };
    let cursors = CursorImages {
        arrow: load(include_bytes!("../assets/cursors/arrow.png")),
        pointer: load(include_bytes!("../assets/cursors/pointer.png")),
        help: load(include_bytes!("../assets/cursors/help.png")),
    };
    commands.spawn((
        Name::new("Showcase cursor"),
        Overlay,
        DrawnCursor,
        ImageNode::new(cursors.arrow.clone()),
        Node {
            position_type: PositionType::Absolute,
            width: px(CURSOR_SIZE),
            height: px(CURSOR_SIZE),
            ..default()
        },
        Visibility::Hidden,
        GlobalZIndex(i32::MAX),
        Pickable::IGNORE,
    ));
    commands.insert_resource(cursors);
}

/// Draws the cursor at the pointer's position, with the image of the window's cursor icon
/// (which ramage sets over terms and links).
pub(crate) fn show_cursor(
    pointer: Res<Pointer>,
    images: Res<CursorImages>,
    icon: Single<Option<&CursorIcon>, With<PrimaryWindow>>,
    mut cursor: Single<(&mut Node, &mut ImageNode, &mut Visibility), With<DrawnCursor>>,
) {
    let Some(position) = pointer.position else {
        return;
    };
    let (node, image, visibility) = &mut *cursor;
    let system = icon.and_then(CursorIcon::as_system).copied();
    let (handle, hotspot) = match system {
        Some(SystemCursorIcon::Pointer) => (&images.pointer, Vec2::new(10., 1.)),
        Some(SystemCursorIcon::Help) => (&images.help, Vec2::new(1., 1.)),
        _ => (&images.arrow, Vec2::new(1., 1.)),
    };
    if image.image != *handle {
        image.image = handle.clone();
    }
    node.left = px(position.x - hotspot.x);
    node.top = px(position.y - hotspot.y);
    visibility.set_if_neq(Visibility::Inherited);
}
