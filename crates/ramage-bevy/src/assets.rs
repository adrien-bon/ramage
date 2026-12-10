//! Bevy assets for the JSONC formats of `ramage_core::assets`, and their loaders.
//!
//! | Asset | Loader | Extension |
//! |---|---|---|
//! | [`TagSheetAsset`] | [`TagSheetLoader`] | `tags.jsonc` |
//! | [`FontSetAsset`] | [`FontSetLoader`] | `fonts.jsonc` |
//! | [`IconSetAsset`] | [`IconSetLoader`] | `icons.jsonc` |
//! | `StringTableAsset` (feature `strings-jsonc`) | `StringTableLoader` | `strings.jsonc` |
//!
//! ramage loads its assets by type (`server.load::<TagSheetAsset>(…)`, `extends` included):
//! Bevy then picks the loader from the type, so any file name works, `ui/tags.jsonc` as well
//! as `ui/theme.jsonc`. The extensions only matter to loads that do not name a type
//! (`load_untyped`, `load_folder`): name the files `*.tags.jsonc`, `*.fonts.jsonc`,
//! `*.icons.jsonc` and `*.strings.jsonc` for those. No loader claims `.jsonc` alone, so ramage
//! does not compete with another crate's `.jsonc` loader.

use bevy::{asset::AssetLoader, platform::collections::HashMap, prelude::*};
use ramage_core::assets::{self as data, from_jsonc};

/// A tag sheet, already merged with the sheets it `extends`.
#[derive(Asset, TypePath, Debug, Clone, Default)]
pub struct TagSheetAsset(pub data::TagSheet);

/// A font set, with handles to every font file it references.
#[derive(Asset, TypePath, Debug, Clone)]
pub struct FontSetAsset {
    /// The font set as written.
    pub data: data::FontSet,
    /// Font faces by alias.
    pub families: HashMap<String, FontFaces>,
    /// Fallback fonts, in order.
    pub fallback: Vec<Handle<Font>>,
}

/// The faces of a font family.
#[derive(Debug, Clone)]
pub struct FontFaces {
    /// Regular face.
    pub regular: Handle<Font>,
    /// Bold face.
    pub bold: Option<Handle<Font>>,
    /// Italic face.
    pub italic: Option<Handle<Font>>,
    /// Bold italic face.
    pub bold_italic: Option<Handle<Font>>,
}

impl FontFaces {
    /// The face closest to the requested variant: bold italic falls back to bold, then italic.
    /// The boolean tells whether the face matches exactly.
    pub fn face(&self, bold: bool, italic: bool) -> (&Handle<Font>, bool) {
        let exact = match (bold, italic) {
            (false, false) => Some(&self.regular),
            (true, false) => self.bold.as_ref(),
            (false, true) => self.italic.as_ref(),
            (true, true) => self.bold_italic.as_ref(),
        };
        match exact {
            Some(face) => (face, true),
            None => {
                let near = match (bold, italic) {
                    (true, true) => self.bold.as_ref().or(self.italic.as_ref()),
                    _ => None,
                };
                (near.unwrap_or(&self.regular), false)
            }
        }
    }
}

/// Icons by name, atlas tiles already cut into their own images.
#[derive(Asset, TypePath, Debug, Clone, Default)]
pub struct IconSetAsset {
    /// Icon images by name.
    pub icons: HashMap<String, Handle<Image>>,
}

/// Error while loading a ramage asset.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LoadError {
    /// The file could not be read.
    #[error("cannot read the file: {0}")]
    Io(#[from] std::io::Error),
    /// The file is not UTF-8.
    #[error("the file is not UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    /// The JSON is invalid, or does not match the format.
    #[error("invalid JSON: {0}")]
    Json(#[from] data::JsoncError),
    /// A referenced asset could not be loaded.
    #[error("cannot load `{path}`: {message}")]
    Dependency {
        /// Path of the referenced asset.
        path: String,
        /// Why it failed.
        message: String,
    },
    /// An atlas tile could not be cut out.
    #[error("icon `{icon}`: {message}")]
    Atlas {
        /// Icon name.
        icon: String,
        /// Why it failed.
        message: String,
    },
}

pub(crate) async fn read_jsonc<T: serde::de::DeserializeOwned>(
    reader: &mut dyn bevy::asset::io::Reader,
) -> Result<T, LoadError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await?;
    Ok(from_jsonc(std::str::from_utf8(&bytes)?)?)
}

/// Loads [`TagSheetAsset`]s. A sheet that `extends` another one depends on it: editing the
/// base sheet reloads this one.
#[derive(Debug, Default, TypePath)]
pub struct TagSheetLoader;

impl AssetLoader for TagSheetLoader {
    type Asset = TagSheetAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &(),
        load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<TagSheetAsset, LoadError> {
        let sheet: data::TagSheet = read_jsonc(reader).await?;
        let Some(base_path) = sheet.extends.clone() else {
            return Ok(TagSheetAsset(sheet));
        };
        let base = load_context
            .load_builder()
            .load_value::<TagSheetAsset>(base_path.clone())
            .await
            .map_err(|error| LoadError::Dependency {
                path: base_path,
                message: error.to_string(),
            })?;
        Ok(TagSheetAsset(sheet.merged_over(base.get().0.clone())))
    }

    fn extensions(&self) -> &[&str] {
        &["tags.jsonc"]
    }
}

/// Loads [`FontSetAsset`]s and the fonts they reference.
#[derive(Debug, Default, TypePath)]
pub struct FontSetLoader;

impl AssetLoader for FontSetLoader {
    type Asset = FontSetAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &(),
        load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<FontSetAsset, LoadError> {
        let data: data::FontSet = read_jsonc(reader).await?;
        let families = data
            .aliases
            .iter()
            .map(|(alias, family)| {
                let faces = FontFaces {
                    regular: load_context.load(family.regular.clone()),
                    bold: family.bold.clone().map(|p| load_context.load(p)),
                    italic: family.italic.clone().map(|p| load_context.load(p)),
                    bold_italic: family.bold_italic.clone().map(|p| load_context.load(p)),
                };
                (alias.clone(), faces)
            })
            .collect();
        let fallback = data
            .fallback
            .iter()
            .map(|path| load_context.load(path.clone()))
            .collect();
        Ok(FontSetAsset {
            data,
            families,
            fallback,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["fonts.jsonc"]
    }
}

/// Loads [`IconSetAsset`]s. Atlas tiles are cut out at load time into labeled images
/// (`icons.jsonc#wheat`), so that they can be shown inline.
#[derive(Debug, Default, TypePath)]
pub struct IconSetLoader;

impl AssetLoader for IconSetLoader {
    type Asset = IconSetAsset;
    type Settings = ();
    type Error = LoadError;

    async fn load(
        &self,
        reader: &mut dyn bevy::asset::io::Reader,
        _settings: &(),
        load_context: &mut bevy::asset::LoadContext<'_>,
    ) -> Result<IconSetAsset, LoadError> {
        let data: data::IconSet = read_jsonc(reader).await?;
        let mut icons = HashMap::default();
        for (name, icon) in &data.icons {
            let handle = match icon {
                data::Icon::Image(path) => load_context.load(path.clone()),
                data::Icon::Atlas { image, tile, index } => {
                    let atlas = load_context
                        .load_builder()
                        .load_value::<Image>(image.clone())
                        .await
                        .map_err(|error| LoadError::Dependency {
                            path: image.clone(),
                            message: error.to_string(),
                        })?;
                    let tile = cut_tile(atlas.get(), *tile, *index).map_err(|message| {
                        LoadError::Atlas {
                            icon: name.clone(),
                            message,
                        }
                    })?;
                    load_context.add_labeled_asset(name.clone(), tile)
                }
            };
            icons.insert(name.clone(), handle);
        }
        Ok(IconSetAsset { icons })
    }

    fn extensions(&self) -> &[&str] {
        &["icons.jsonc"]
    }
}

/// Copies tile `index` (row by row) of an uncompressed atlas into a new image.
fn cut_tile(atlas: &Image, (width, height): (u32, u32), index: u32) -> Result<Image, String> {
    let size = atlas.texture_descriptor.size;
    let format = atlas.texture_descriptor.format;
    let pixel = format
        .block_copy_size(None)
        .filter(|_| format.block_dimensions() == (1, 1))
        .ok_or_else(|| format!("unsupported atlas format {format:?}"))? as usize;
    let data = atlas
        .data
        .as_ref()
        .ok_or("the atlas image has no CPU data")?;
    if width == 0 || height == 0 {
        return Err("tile size cannot be 0".into());
    }
    let columns = size.width / width;
    let (column, row) = (index % columns.max(1), index / columns.max(1));
    let (x, y) = (column * width, row * height);
    if columns == 0 || y + height > size.height {
        return Err(format!(
            "tile {index} ({width}x{height}) is outside the {}x{} atlas",
            size.width, size.height
        ));
    }
    let stride = size.width as usize * pixel;
    let mut bytes = Vec::with_capacity((width * height) as usize * pixel);
    for line in y..y + height {
        let start = line as usize * stride + x as usize * pixel;
        bytes.extend_from_slice(&data[start..start + width as usize * pixel]);
    }
    let mut tile = atlas.clone();
    tile.texture_descriptor.size.width = width;
    tile.texture_descriptor.size.height = height;
    tile.texture_descriptor.size.depth_or_array_layers = 1;
    tile.texture_descriptor.mip_level_count = 1;
    tile.data = Some(bytes);
    Ok(tile)
}
