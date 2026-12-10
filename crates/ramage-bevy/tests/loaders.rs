//! Loaders are found by type for ramage's own loads, and by compound extension otherwise.

use std::time::Duration;

use bevy::{
    asset::{AssetPlugin, LoadedUntypedAsset},
    prelude::*,
    scene::ScenePlugin,
};
use ramage_bevy::{RamagePlugin, assets::TagSheetAsset};

#[test]
fn an_untyped_load_finds_the_loader_by_compound_extension() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: "tests/assets".into(),
            ..default()
        },
        ScenePlugin,
        RamagePlugin::default(),
    ));
    let handle = app
        .world()
        .resource::<AssetServer>()
        .load_builder()
        .load_untyped("ui/theme.tags.jsonc");
    let mut sheet = None;
    for _ in 0..500 {
        app.update();
        let loaded = app
            .world()
            .resource::<Assets<LoadedUntypedAsset>>()
            .get(&handle)
            .map(|untyped| untyped.handle.clone());
        if let Some(untyped) = loaded {
            sheet = app
                .world()
                .resource::<Assets<TagSheetAsset>>()
                .get(&untyped.typed::<TagSheetAsset>())
                .cloned();
            if sheet.is_some() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let sheet = sheet.expect("loaded as a tag sheet").0;
    // Merged with the sheet it extends.
    assert!(sheet.get("b").is_some());
    assert!(sheet.get("gold").is_some());
}
