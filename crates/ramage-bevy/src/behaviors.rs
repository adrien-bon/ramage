//! Custom tags: behaviors written in Rust, declared once, then used from data.

use bevy::{platform::collections::HashMap, prelude::*, scene::Scene};
use ramage_core::{Attribute, Value};

/// The arguments of a custom tag, as written in the text: `[shake amp=3]`.
#[derive(Debug, Clone, Copy)]
pub struct TagArgs<'a> {
    attribute: &'a Attribute,
}

impl<'a> TagArgs<'a> {
    pub(crate) fn new(attribute: &'a Attribute) -> Self {
        Self { attribute }
    }

    /// The tag's attribute (name, range, properties).
    pub fn attribute(&self) -> &'a Attribute {
        self.attribute
    }

    /// The main value: `3` for `[shake=3]`.
    pub fn value(&self) -> Option<&'a Value> {
        self.attribute.value()
    }

    /// A property.
    pub fn get(&self, name: &str) -> Option<&'a Value> {
        self.attribute.property(name)
    }

    /// A numeric property, or `default`.
    pub fn num(&self, name: &str, default: f32) -> f32 {
        self.get(name).and_then(Value::as_f32).unwrap_or(default)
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

type BehaviorFn = Box<dyn Fn(&TagArgs) -> Box<dyn Scene> + Send + Sync>;

/// Registry of custom tag behaviors, by behavior name (the string of
/// `{ "Custom": { "behavior": "…" } }` in the tag sheet).
#[derive(Resource, Default)]
pub struct TagBehaviors(HashMap<String, BehaviorFn>);

impl TagBehaviors {
    /// Registers a behavior.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        behavior: impl Fn(&TagArgs) -> Box<dyn Scene> + Send + Sync + 'static,
    ) {
        self.0.insert(name.into(), Box::new(behavior));
    }

    /// Whether a behavior is registered under this name.
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// Builds the patch of a behavior for a tag.
    pub fn build(&self, name: &str, args: &TagArgs) -> Option<Box<dyn Scene>> {
        self.0.get(name).map(|behavior| behavior(args))
    }
}

/// Registration of custom tag behaviors on the [`App`].
pub trait RamageAppExt {
    /// Registers a behavior for `{ "Custom": { "behavior": "name" } }` tags: the returned scene
    /// patch is applied to every text span the tag covers. The tag's style and events, if any,
    /// come from the tag sheet.
    ///
    /// ```no_run
    /// # use bevy::prelude::*;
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
}
