//! Localization hooks: the active language, and the resolver that turns keys into strings.
//!
//! gildtext does not translate anything itself. A localization adapter (`gildtext-fluent`, or
//! the `strings-ron` feature) installs a [`TextResolver`] in the [`Resolver`] resource, and
//! [`RichText::key`](crate::RichText::key) texts are resolved through it.

use std::sync::Arc;

use bevy::{asset::AssetEvent, prelude::*};
use gildtext_core::{NullResolver, TextResolver};

/// The active language, and the languages to fall back to, in order.
///
/// Changing it rebuilds every text: adapters load the new language, and fonts can depend on it
/// (`overrides` of the font set).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Locale {
    /// Active language (`"fr"`, `"en-US"`...).
    pub language: String,
    /// Languages tried, in order, when a key is missing in the active one.
    pub fallbacks: Vec<String>,
}

impl Default for Locale {
    fn default() -> Self {
        Self::new("en")
    }
}

impl Locale {
    /// A language without fallback.
    pub fn new(language: impl Into<String>) -> Self {
        Self {
            language: language.into(),
            fallbacks: Vec::new(),
        }
    }

    /// Adds a fallback language.
    pub fn with_fallback(mut self, language: impl Into<String>) -> Self {
        self.fallbacks.push(language.into());
        self
    }

    /// The active language, then its fallbacks, without duplicates.
    pub fn chain(&self) -> Vec<&str> {
        let mut chain: Vec<&str> = Vec::with_capacity(1 + self.fallbacks.len());
        for language in std::iter::once(&self.language).chain(&self.fallbacks) {
            if !chain.contains(&language.as_str()) {
                chain.push(language);
            }
        }
        chain
    }
}

/// The resolver used by [`RichText::key`](crate::RichText::key) texts. Without an adapter, it
/// knows no key.
#[derive(Resource, Clone)]
pub struct Resolver {
    inner: Arc<dyn TextResolver>,
    generation: u64,
}

impl Default for Resolver {
    fn default() -> Self {
        Self {
            inner: Arc::new(NullResolver),
            generation: 0,
        }
    }
}

impl std::fmt::Debug for Resolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Resolver")
            .field("generation", &self.generation)
            .field("revision", &self.inner.revision())
            .field("language", &self.inner.language())
            .finish_non_exhaustive()
    }
}

impl Resolver {
    /// Installs a new resolver: every key text is resolved again.
    pub fn set(&mut self, resolver: impl TextResolver) {
        self.inner = Arc::new(resolver);
        self.generation += 1;
    }

    /// The current resolver.
    pub fn get(&self) -> &dyn TextResolver {
        &*self.inner
    }

    /// Whether an adapter installed a resolver (with [`Resolver::set`]).
    pub fn is_installed(&self) -> bool {
        self.generation > 0
    }

    /// Changes when the resolver is replaced or reports a new revision.
    pub(crate) fn version(&self) -> (u64, u64) {
        (self.generation, self.inner.revision())
    }
}

/// Per-language files of a localization adapter (`locales/{lang}/ui.ftl`...), loaded for the
/// active language and its fallbacks, and reloaded when the locale changes.
///
/// [`LanguageFiles::update`] tells when the files changed and are all loaded (or failed to
/// load), so that the adapter can build a new resolver.
#[derive(Debug)]
pub struct LanguageFiles<A: Asset> {
    patterns: Vec<String>,
    languages: Vec<(String, Vec<Handle<A>>)>,
    dirty: bool,
}

impl<A: Asset> LanguageFiles<A> {
    /// Files given as path patterns, `{lang}` standing for the language:
    /// `locales/{lang}/ui.ftl`.
    pub fn new(patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            patterns: patterns.into_iter().map(Into::into).collect(),
            languages: Vec::new(),
            dirty: true,
        }
    }

    /// Loads the files of the locale's languages if needed, and returns `true` when they
    /// changed since the last `true` and are all done loading.
    pub fn update(
        &mut self,
        locale: &Locale,
        server: &AssetServer,
        assets: &Assets<A>,
        events: &mut MessageReader<AssetEvent<A>>,
    ) -> bool {
        let chain = locale.chain();
        let current = self.languages.iter().map(|(l, _)| l.as_str());
        if !current.eq(chain.iter().copied()) {
            self.languages = chain
                .iter()
                .map(|language| {
                    let handles = self
                        .patterns
                        .iter()
                        .map(|pattern| server.load(pattern.replace("{lang}", language)))
                        .collect();
                    (language.to_string(), handles)
                })
                .collect();
            self.dirty = true;
        }
        for event in events.read() {
            let id = match event {
                AssetEvent::LoadedWithDependencies { id }
                | AssetEvent::Modified { id }
                | AssetEvent::Removed { id } => id,
                _ => continue,
            };
            if self.handles().any(|h| h.id() == *id) {
                self.dirty = true;
            }
        }
        let done = self
            .handles()
            .all(|h| assets.contains(h) || server.load_state(h).is_failed());
        if self.dirty && done {
            self.dirty = false;
            return true;
        }
        false
    }

    /// The loaded files, by language, in the locale's order. Files that failed to load are
    /// skipped.
    pub fn files<'a>(&'a self, assets: &'a Assets<A>) -> Vec<(&'a str, Vec<&'a A>)> {
        self.languages
            .iter()
            .map(|(language, handles)| {
                let files = handles.iter().filter_map(|h| assets.get(h)).collect();
                (language.as_str(), files)
            })
            .collect()
    }

    fn handles(&self) -> impl Iterator<Item = &Handle<A>> {
        self.languages.iter().flat_map(|(_, handles)| handles)
    }
}
