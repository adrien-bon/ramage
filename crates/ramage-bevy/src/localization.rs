//! Localization hooks: the active language, and the resolver that turns keys into strings.
//!
//! ramage does not translate anything itself. A localization adapter (`ramage-fluent`, or
//! the `strings-jsonc` feature) installs a [`TextResolver`] in the [`Resolver`] resource, and
//! [`RichText::key`](crate::RichText::key) texts are resolved through it.

use std::sync::Arc;

use bevy::{asset::AssetEvent, prelude::*};
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use ramage_core::{NullResolver, TextResolver};
use unic_langid::LanguageIdentifier;

/// The active language, and the languages to fall back to, in order.
///
/// Changing it rebuilds every text: adapters load the new language, and fonts can depend on it
/// (`overrides` of the font set).
///
/// Languages are matched exactly, as folder names. To start from the player's languages
/// (`fr-CA`, `en-GB`...), build it with [`Locale::negotiate`], which picks among the
/// languages the game ships.
#[derive(Resource, Reflect, Debug, Clone, PartialEq, Eq)]
#[reflect(Resource, Default, Debug, Clone, PartialEq)]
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
    #[must_use]
    pub fn with_fallback(mut self, language: impl Into<String>) -> Self {
        self.fallbacks.push(language.into());
        self
    }

    /// The available languages that match the requested ones, best first, then `default`.
    ///
    /// Matching follows Fluent's language negotiation (`fluent-langneg`, filtering
    /// strategy): `fr-CA` finds `fr`, `en-GB` finds `en-US`, `fr` finds `fr-FR`. Tags that
    /// do not parse are ignored. The result is spelled as in `available`, so it names the
    /// language folders. When nothing matches, it is `Locale::new(default)`.
    ///
    /// ```
    /// # use ramage_bevy::Locale;
    /// let locale = Locale::negotiate(["fr-CA"], ["en", "fr"], "en");
    /// assert_eq!(locale, Locale::new("fr").with_fallback("en"));
    /// ```
    pub fn negotiate(
        requested: impl IntoIterator<Item = impl AsRef<str>>,
        available: impl IntoIterator<Item = impl AsRef<str>>,
        default: &str,
    ) -> Self {
        let requested: Vec<LanguageIdentifier> = requested
            .into_iter()
            .filter_map(|tag| tag.as_ref().parse().ok())
            .collect();
        let available: Vec<Named> = available
            .into_iter()
            .filter_map(|name| Named::new(name.as_ref()))
            .collect();
        let default_named = Named::new(default);
        let negotiated = negotiate_languages(
            &requested,
            &available,
            default_named.as_ref(),
            NegotiationStrategy::Filtering,
        );
        let mut names: Vec<&str> = negotiated.iter().map(|n| n.name.as_str()).collect();
        names.push(default);
        let mut chain = names.into_iter();
        let mut locale = Self::new(chain.next().unwrap_or(default));
        for name in chain {
            if !locale.chain().contains(&name) {
                locale.fallbacks.push(name.to_owned());
            }
        }
        locale
    }

    /// The active language, then its fallbacks, without duplicates.
    #[must_use]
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

/// The candidate that best matches `language`, with the matching of [`Locale::negotiate`]:
/// `ja-JP` finds `ja`, `fr` finds `fr-FR`, an exact match wins. `None` when nothing matches or
/// `language` does not parse.
///
/// ramage uses it to pick the font set's `overrides` and the Yarn Spinner localization of the
/// active language.
///
/// ```
/// # use ramage_bevy::best_language;
/// assert_eq!(best_language("ja-JP", ["en", "ja"]), Some("ja"));
/// assert_eq!(best_language("de", ["en", "ja"]), None);
/// ```
pub fn best_language<'a>(
    language: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let requested: LanguageIdentifier = language.parse().ok()?;
    let candidates: Vec<&'a str> = candidates.into_iter().collect();
    let available: Vec<Named> = candidates.iter().filter_map(|c| Named::new(c)).collect();
    let negotiated = negotiate_languages(
        &[requested],
        &available,
        None,
        NegotiationStrategy::Filtering,
    );
    let best = negotiated.first()?;
    candidates.into_iter().find(|c| *c == best.name)
}

/// A language as written by the user, with its parsed identifier, for negotiation.
#[derive(Debug, PartialEq)]
struct Named {
    name: String,
    id: LanguageIdentifier,
}

impl Named {
    fn new(name: &str) -> Option<Self> {
        Some(Self {
            name: name.to_owned(),
            id: name.parse().ok()?,
        })
    }
}

impl AsRef<LanguageIdentifier> for Named {
    fn as_ref(&self) -> &LanguageIdentifier {
        &self.id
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
    #[must_use]
    pub fn get(&self) -> &dyn TextResolver {
        &*self.inner
    }

    /// Whether an adapter installed a resolver (with [`Resolver::set`]).
    #[must_use]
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
    #[must_use]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn negotiate(requested: &[&str], available: &[&str]) -> Vec<String> {
        let locale = Locale::negotiate(requested, available, "en");
        locale.chain().into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn a_regional_request_finds_the_language() {
        assert_eq!(negotiate(&["fr-CA"], &["en", "fr"]), ["fr", "en"]);
    }

    #[test]
    fn another_region_of_the_same_language_matches() {
        assert_eq!(negotiate(&["en-GB"], &["en-US", "fr"]), ["en-US", "en"]);
    }

    #[test]
    fn a_bare_language_finds_a_regional_folder() {
        assert_eq!(negotiate(&["fr"], &["fr-FR", "en"]), ["fr-FR", "en"]);
    }

    #[test]
    fn requested_order_is_kept() {
        assert_eq!(negotiate(&["de", "fr"], &["en", "fr"]), ["fr", "en"]);
        assert_eq!(negotiate(&["fr", "en"], &["en", "fr"]), ["fr", "en"]);
    }

    #[test]
    fn nothing_matches_gives_the_default() {
        assert_eq!(
            Locale::negotiate(["ja"], ["en", "fr"], "en"),
            Locale::new("en")
        );
        assert_eq!(
            Locale::negotiate(Vec::<&str>::new(), ["en", "fr"], "en"),
            Locale::new("en")
        );
    }

    #[test]
    fn invalid_tags_are_ignored() {
        assert_eq!(
            negotiate(&["not a tag", "fr"], &["en", "??", "fr"]),
            ["fr", "en"]
        );
    }

    #[test]
    fn best_language_matches_like_negotiate() {
        assert_eq!(best_language("ja-JP", ["en", "ja"]), Some("ja"));
        assert_eq!(best_language("fr", ["fr-FR", "en"]), Some("fr-FR"));
        assert_eq!(best_language("en-GB", ["en-US", "en"]), Some("en"));
        assert_eq!(best_language("fr-CA", ["fr-CA", "fr"]), Some("fr-CA"));
        assert_eq!(best_language("de", ["en", "ja"]), None);
        assert_eq!(best_language("not a tag", ["en"]), None);
        assert_eq!(best_language("en", []), None);
    }

    #[test]
    fn the_spelling_of_available_is_kept() {
        assert_eq!(negotiate(&["en-US"], &["en-us", "fr"]), ["en-us", "en"]);
    }
}
