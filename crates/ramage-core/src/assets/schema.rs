//! JSON Schemas of the asset formats (feature `schema`), for completion, documentation on
//! hover and checks in editors.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema, transform::Transform};
use serde_json::{Map, Value, json};

use super::{FontSet, FontVariant, HexColor, IconSet, IconTint, TagSheet};
use crate::strings::StringTable;

impl JsonSchema for HexColor {
    fn schema_name() -> Cow<'static, str> {
        "HexColor".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A color, written `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.",
            "type": "string",
            // Not standard: the JSON language service of VS Code (also used by other editors)
            // shows a color picker for it.
            "format": "color",
            "pattern": "^#([0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$",
            // Not standard: shown by the same service instead of the raw pattern.
            "patternErrorMessage": "Expected a color: #rgb, #rgba, #rrggbb or #rrggbbaa."
        })
    }
}

impl JsonSchema for FontVariant {
    fn schema_name() -> Cow<'static, str> {
        "FontVariant".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // Any name is accepted (validation reports an unknown one); the known ones are offered
        // for completion.
        let known: Vec<&str> = FontVariant::ALL.iter().map(FontVariant::name).collect();
        json_schema!({
            "description": "A face of a font family.",
            "anyOf": [{ "enum": known }, { "type": "string" }]
        })
    }
}

impl JsonSchema for IconTint {
    fn schema_name() -> Cow<'static, str> {
        "IconTint".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "`\"text\"` for the color of the text around the icon, or a color.",
            "anyOf": [
                { "const": "text", "description": "The color of the text around the icon." },
                generator.subschema_for::<HexColor>()
            ]
        })
    }
}

/// The JSON Schemas of the asset files, as `(file name, pretty-printed schema)`:
/// `tags.schema.json`, `fonts.schema.json`, `icons.schema.json` and `strings.schema.json`.
///
/// They follow JSON Schema draft-07, the version editors support best. Point an editor at
/// them for completion, documentation on hover and checks while writing assets.
#[must_use]
pub fn json_schemas() -> [(&'static str, String); 4] {
    [
        ("tags.schema.json", schema::<TagSheet>()),
        ("fonts.schema.json", schema::<FontSet>()),
        ("icons.schema.json", schema::<IconSet>()),
        ("strings.schema.json", schema::<StringTable>()),
    ]
}

fn schema<T: JsonSchema>() -> String {
    let generator = schemars::generate::SchemaSettings::draft07().into_generator();
    let mut schema = generator.into_root_schema_for::<T>();
    let definitions = match schema.get("definitions") {
        Some(Value::Object(definitions)) => definitions.clone(),
        _ => Map::new(),
    };
    ForEditors { definitions }.transform(&mut schema);
    let mut text = serde_json::to_string_pretty(&schema).expect("schemas serialize");
    text.push('\n');
    text
}

/// Adapts the generated schemas to what editors show:
/// - no `null` for optional fields: an unset field is left out, so it should not be offered;
/// - a documented field that refers to a type gets the type inlined, without the type's own
///   description: the JSON language service would show that one on hover instead of the
///   field's;
/// - rustdoc links in descriptions become plain code spans.
struct ForEditors {
    definitions: Map<String, Value>,
}

impl Transform for ForEditors {
    fn transform(&mut self, schema: &mut Schema) {
        match schema.get_mut("default") {
            Some(Value::Null) => {
                schema.remove("default");
            }
            Some(default) => drop_null_members(default),
            None => {}
        }
        if let Some(Value::Array(types)) = schema.get_mut("type") {
            types.retain(|t| t != "null");
            if let [only] = types.as_slice() {
                let only = only.clone();
                schema.insert("type".into(), only);
            }
        }
        if let Some(Value::Array(variants)) = schema.get_mut("anyOf") {
            variants.retain(|v| v != &json!({ "type": "null" }));
            if let [Value::Object(only)] = variants.as_slice() {
                let only = only.clone();
                schema.remove("anyOf");
                for (key, value) in only {
                    schema.insert(key, value);
                }
            }
        }
        if schema.get("description").is_some()
            && let Some(Value::String(reference)) = schema.get("$ref")
            && let Some(Value::Object(target)) = reference
                .strip_prefix("#/definitions/")
                .and_then(|name| self.definitions.get(name))
        {
            let target = target.clone();
            schema.remove("$ref");
            for (key, value) in target {
                if key != "description" && key != "title" {
                    schema.insert(key, value);
                }
            }
        }
        if let Some(Value::String(description)) = schema.get_mut("description") {
            *description = plain_links(description);
        }
        schemars::transform::transform_subschemas(self, schema);
    }
}

/// Removes `null` members from a default value (`TextStyle::default()` has only unset fields):
/// editors insert defaults as they are.
fn drop_null_members(value: &mut Value) {
    match value {
        Value::Object(members) => {
            members.retain(|_, member| !member.is_null());
            members.values_mut().for_each(drop_null_members);
        }
        Value::Array(items) => items.iter_mut().for_each(drop_null_members),
        _ => {}
    }
}

/// `` [`SpanTag`] `` and `` [`SpanTag`](path) `` become `` `SpanTag` ``.
fn plain_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[`") {
        let Some(end) = rest[start..].find("`]").map(|end| start + end) else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&rest[start + 1..end + 1]);
        rest = &rest[end + 2..];
        if rest.starts_with('(')
            && let Some(close) = rest.find(')')
        {
            rest = &rest[close + 1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags() -> Value {
        serde_json::from_str(&json_schemas()[0].1).unwrap()
    }

    #[test]
    fn optional_fields_are_not_nullable() {
        let text = json_schemas().map(|(_, text)| text).concat();
        assert!(!text.contains("null"), "{text}");
    }

    #[test]
    fn documented_fields_keep_their_description() {
        let color = &tags()["definitions"]["TextStyle"]["properties"]["color"];
        assert_eq!(color["description"], "Text color.");
        assert_eq!(color["type"], "string");
        assert!(color["pattern"].is_string());
        assert_eq!(color["format"], "color");
    }

    #[test]
    fn rustdoc_links_become_code() {
        assert_eq!(
            plain_links("a [`SpanTag`] and [`B`](crate::B)."),
            "a `SpanTag` and `B`."
        );
        assert_eq!(plain_links("[not a link] [`open"), "[not a link] [`open");
    }
}
