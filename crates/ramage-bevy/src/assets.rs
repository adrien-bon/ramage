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
    #[must_use]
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
    /// The icon set as written.
    pub data: data::IconSet,
    /// Icons by name.
    pub icons: HashMap<String, IconAsset>,
}

/// An icon, ready to be shown: its frames (one for a still icon) and how to show them.
#[derive(Debug, Clone, Default)]
pub struct IconAsset {
    /// The images, in order: one for a still icon, several for an animation.
    pub frames: Vec<Handle<Image>>,
    /// Frames per second of an animation (0 for a still icon).
    pub fps: f32,
    /// Tint multiplied with the image.
    pub tint: Option<data::IconTint>,
    /// Height, instead of the `inline` tag's.
    pub height: Option<data::Size>,
    /// Width, instead of the `inline` tag's.
    pub width: Option<data::Size>,
    /// Flips the image horizontally.
    pub flip_x: bool,
    /// Flips the image vertically.
    pub flip_y: bool,
}

impl IconAsset {
    /// A still, untinted icon showing `image`.
    #[must_use]
    pub fn from_image(image: Handle<Image>) -> Self {
        Self {
            frames: vec![image],
            ..default()
        }
    }

    /// Whether the icon is animated: several frames and a positive `fps`.
    #[must_use]
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1 && self.fps > 0.0
    }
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
    #[error("cannot load `{path}`: {source}")]
    Dependency {
        /// Path of the referenced asset.
        path: String,
        /// Why it failed.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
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
                source: error.into(),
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
            // An icon without a source is reported by validation, and left out. With both
            // sources (also reported), the image wins.
            let (frames, fps) = match (&icon.image, &icon.atlas) {
                (Some(path), _) => (vec![load_context.load(path.clone())], 0.0),
                (None, Some(grid)) => {
                    let atlas = load_context
                        .load_builder()
                        .load_value::<Image>(grid.image.clone())
                        .await
                        .map_err(|error| LoadError::Dependency {
                            path: grid.image.clone(),
                            source: error.into(),
                        })?;
                    let tiles = grid.tiles();
                    let mut frames = Vec::with_capacity(tiles.len());
                    for (frame, &index) in tiles.iter().enumerate() {
                        let tile = cut_tile(atlas.get(), grid, index).map_err(|message| {
                            LoadError::Atlas {
                                icon: name.clone(),
                                message,
                            }
                        })?;
                        // Frames of an animation are labeled `coin/0`, `coin/1`... (`#` would
                        // end the asset path).
                        let label = if tiles.len() == 1 {
                            name.clone()
                        } else {
                            format!("{name}/{frame}")
                        };
                        frames.push(load_context.add_labeled_asset(label, tile));
                    }
                    let fps = grid.fps.filter(|fps| *fps > 0.0).unwrap_or(0.0);
                    (frames, fps)
                }
                (None, None) => continue,
            };
            icons.insert(
                name.clone(),
                IconAsset {
                    frames,
                    fps,
                    tint: icon.tint.clone(),
                    height: icon.height,
                    width: icon.width,
                    flip_x: icon.flip_x,
                    flip_y: icon.flip_y,
                },
            );
        }
        Ok(IconSetAsset { data, icons })
    }

    fn extensions(&self) -> &[&str] {
        &["icons.jsonc"]
    }
}

/// Copies tile `index` (row by row) of an uncompressed atlas into a new image. The grid
/// starts at `offset` and has `padding` between tiles, like `TextureAtlasLayout::from_grid`.
pub(crate) fn cut_tile(atlas: &Image, grid: &data::IconAtlas, index: u32) -> Result<Image, String> {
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
    let (width, height) = grid.tile;
    if width == 0 || height == 0 {
        return Err("tile size cannot be 0".into());
    }
    let (pad_x, pad_y) = grid.padding.unwrap_or_default();
    let (offset_x, offset_y) = grid.offset.unwrap_or_default();
    // Tiles that fit in a row: the last one needs no padding after it.
    let columns = (size.width.saturating_sub(offset_x) + pad_x) / (width + pad_x);
    let (column, row) = (index % columns.max(1), index / columns.max(1));
    let x = offset_x + column * (width + pad_x);
    let y = offset_y + row * (height + pad_y);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An RGBA atlas whose pixels hold their own `x + 10 * y` in red. (Built from the default
    /// image, which needs neither `bevy_render` nor `wgpu-types` to name its format.)
    fn atlas(width: u32, height: u32) -> Image {
        let mut image = Image::default();
        let size = &mut image.texture_descriptor.size;
        size.width = width;
        size.height = height;
        image.data = Some(
            (0..height)
                .flat_map(|y| (0..width).flat_map(move |x| [(x + 10 * y) as u8, 0, 0, 255]))
                .collect(),
        );
        image
    }

    /// The red channel of each pixel of a tile.
    fn reds(tile: Image) -> Vec<u8> {
        tile.data.unwrap().iter().step_by(4).copied().collect()
    }

    #[test]
    fn tiles_are_cut_with_padding_and_offset() {
        // Offset (1, 2), tiles 2x2, padding (1, 1): columns at x = 1 and 4, rows at y = 2
        // and 5, in a 7x7 atlas.
        let grid = data::IconAtlas {
            image: "atlas.png".into(),
            tile: (2, 2),
            padding: Some((1, 1)),
            offset: Some((1, 2)),
            ..default()
        };
        let image = atlas(7, 7);
        let tile = cut_tile(&image, &grid, 3).unwrap();
        assert_eq!(tile.texture_descriptor.size.width, 2);
        assert_eq!(reds(tile), [54, 55, 64, 65]);
        let first = cut_tile(&image, &grid, 0).unwrap();
        assert_eq!(reds(first), [21, 22, 31, 32]);
        assert!(cut_tile(&image, &grid, 4).is_err());
    }
}
