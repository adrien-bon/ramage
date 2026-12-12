//! Tag behaviors: written in Rust, declared once, then used from data.

use bevy::{
    platform::collections::HashMap,
    prelude::*,
    scene::{EntityCommandsSceneExt, Scene},
};
use ramage_core::{Attribute, Value};

/// The arguments of a tag with a behavior, as written in the text: `[shake amp=3]`.
#[derive(Debug, Clone, Copy)]
pub struct TagArgs<'a> {
    attribute: &'a Attribute,
}

impl<'a> TagArgs<'a> {
    pub(crate) fn new(attribute: &'a Attribute) -> Self {
        Self { attribute }
    }

    /// The tag's attribute (name, range, properties).
    #[must_use]
    pub fn attribute(&self) -> &'a Attribute {
        self.attribute
    }

    /// The main value: `3` for `[shake=3]`.
    #[must_use]
    pub fn value(&self) -> Option<&'a Value> {
        self.attribute.value()
    }

    /// A property.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&'a Value> {
        self.attribute.property(name)
    }

    /// A numeric property, or `default`.
    ///
    /// The markup has no negative numbers, like Yarn Spinner's: `[shake amp=-3]` does not
    /// parse. Write the value quoted (`amp="-3"`) and read it with [`TagArgs::str`] and
    /// `parse`, or use a property whose meaning carries the sign (`[shift left=3]`).
    pub fn num(&self, name: &str, default: f32) -> f32 {
        self.get(name).and_then(Value::as_f32).unwrap_or(default)
    }

    /// An integer property, or `default`: `[repeat times=3]`. A float (`3.5`) is not an
    /// integer, and gives `default`.
    #[must_use]
    pub fn int(&self, name: &str, default: u32) -> u32 {
        self.get(name).and_then(Value::as_u32).unwrap_or(default)
    }

    /// A string property, or `default`.
    pub fn str(&self, name: &str, default: &'a str) -> &'a str {
        self.get(name).and_then(Value::as_str).unwrap_or(default)
    }

    /// A boolean property, or `default`.
    pub fn bool(&self, name: &str, default: bool) -> bool {
        self.get(name).and_then(Value::as_bool).unwrap_or(default)
    }
}

/// A behavior: what it does to a span covered by its tag.
type BehaviorFn = Box<dyn Fn(&TagArgs, &mut EntityCommands) + Send + Sync>;

/// Registry of tag behaviors, by behavior name (the string of
/// `{ "span": { "behavior": "…" } }` in the tag sheet).
#[derive(Resource, Default)]
pub struct TagBehaviors(HashMap<String, BehaviorFn>);

impl std::fmt::Debug for TagBehaviors {
    /// The names of the registered behaviors.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut names: Vec<&str> = self.0.keys().map(String::as_str).collect();
        names.sort_unstable();
        f.debug_tuple("TagBehaviors").field(&names).finish()
    }
}

impl TagBehaviors {
    /// Registers a behavior as a scene patch, written with `bsn!`: see
    /// [`RamageAppExt::register_tag_behavior`].
    pub fn register(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> Box<dyn Scene> + Send + Sync + 'static,
    ) {
        self.0.insert(
            name.into(),
            Box::new(move |args, span| {
                span.apply_scene(behavior(args));
            }),
        );
    }

    /// Registers a behavior as a bundle inserted on the span: see
    /// [`RamageAppExt::register_tag_bundle`].
    pub fn register_bundle<B: Bundle>(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> B + Send + Sync + 'static,
    ) {
        self.0.insert(
            name.into(),
            Box::new(move |args, span| {
                span.insert(behavior(args));
            }),
        );
    }

    /// Whether a behavior is registered under this name.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// Applies a behavior to a span. Returns `false` when no behavior has this name.
    pub fn apply(&self, name: &str, args: &TagArgs, span: &mut EntityCommands) -> bool {
        match self.0.get(name) {
            Some(behavior) => {
                behavior(args, span);
                true
            }
            None => false,
        }
    }
}

/// Registration of tag behaviors on the [`App`].
///
/// A behavior is what a `span` tag with `"behavior": "name"` does to every text span it covers.
/// It is written in Rust, in one of two forms:
/// - a scene patch written with `bsn!` ([`register_tag_behavior`](Self::register_tag_behavior)),
///   the reference form, which can set fields of existing components, add children, and
///   everything scenes can do;
/// - a bundle inserted on the span ([`register_tag_bundle`](Self::register_tag_bundle)), for a
///   behavior that only adds components.
pub trait RamageAppExt {
    /// Registers a behavior as a scene patch: the returned scene is applied to every text span
    /// the tag covers. The tag's style and events, if any, come from the tag sheet.
    ///
    /// ```no_run
    /// # use bevy::{prelude::*, scene::bsn};
    /// # use ramage_bevy::prelude::*;
    /// #[derive(Component, Default, Clone)]
    /// struct Shake { amplitude: f32 }
    ///
    /// App::new().register_tag_behavior("shake", |args| {
    ///     let amplitude = args.num("amp", 2.0);
    ///     Box::new(bsn! { Shake { amplitude: {amplitude} } })
    /// });
    /// ```
    fn register_tag_behavior(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> Box<dyn Scene> + Send + Sync + 'static,
    ) -> &mut Self;

    /// Registers a behavior as a bundle, inserted on every text span the tag covers: the
    /// simplest form, for a behavior that only adds components.
    ///
    /// ```no_run
    /// # use bevy::prelude::*;
    /// # use ramage_bevy::prelude::*;
    /// #[derive(Component)]
    /// struct Pulse { speed: f32 }
    ///
    /// App::new().register_tag_bundle("pulse", |args| Pulse { speed: args.num("speed", 2.0) });
    /// ```
    fn register_tag_bundle<B: Bundle>(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> B + Send + Sync + 'static,
    ) -> &mut Self;
}

impl RamageAppExt for App {
    fn register_tag_behavior(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> Box<dyn Scene> + Send + Sync + 'static,
    ) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<TagBehaviors>()
            .register(name, behavior);
        self
    }

    fn register_tag_bundle<B: Bundle>(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> B + Send + Sync + 'static,
    ) -> &mut Self {
        self.world_mut()
            .get_resource_or_init::<TagBehaviors>()
            .register_bundle(name, behavior);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_args_read_typed_properties() {
        let marked =
            ramage_core::parse(r#"[shake=2 amp=1.5 times=3 axis="x" loop=true]a[/shake]"#).unwrap();
        let args = TagArgs::new(&marked.attributes()[0]);
        assert_eq!(args.value(), Some(&Value::Integer(2)));
        assert_eq!(args.num("amp", 0.0), 1.5);
        assert_eq!(args.num("times", 0.0), 3.0);
        assert_eq!(args.int("times", 0), 3);
        // A float is not an integer.
        assert_eq!(args.int("amp", 7), 7);
        assert_eq!(args.str("axis", "y"), "x");
        assert!(args.bool("loop", false));
        assert_eq!(args.int("missing", 4), 4);
    }
}
