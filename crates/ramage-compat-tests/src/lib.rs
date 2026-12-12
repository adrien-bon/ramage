//! Equivalence between `ramage-core` and Yarn Spinner.
//!
//! Each case is a line of dialogue: it is compiled and run by Yarn Spinner (compiler, then
//! runtime with its markup parser), and parsed by [`ramage_core::parse`]. Both must produce
//! the same plain text and the same attributes, or both must fail. See `tests/equivalence.rs`.

use std::collections::BTreeMap;

use ramage_core::Value;
use yarnspinner::{prelude::*, runtime::StringTableTextProvider};

/// What a parser made of a line.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Plain text and attributes `(name, position, length, properties)`, in order.
    Parsed {
        /// Plain text.
        text: String,
        /// Attributes.
        attributes: Vec<(String, usize, usize, BTreeMap<String, Value>)>,
    },
    /// The line was rejected (compiler or markup error).
    Failed(String),
}

impl Outcome {
    /// Whether both outcomes agree: same text and attributes, or both failed.
    #[must_use]
    pub fn agrees_with(&self, other: &Outcome) -> bool {
        match (self, other) {
            (Outcome::Failed(_), Outcome::Failed(_)) => true,
            _ => self == other,
        }
    }
}

/// Runs a line through `ramage-core`.
#[must_use]
pub fn ramage(line: &str) -> Outcome {
    match ramage_core::parse(line) {
        Ok(marked) => Outcome::Parsed {
            text: marked.text().to_owned(),
            attributes: marked
                .attributes()
                .iter()
                .map(|a| (a.name.clone(), a.position, a.length, a.properties.clone()))
                .collect(),
        },
        Err(error) => Outcome::Failed(error.to_string()),
    }
}

/// Runs a line through Yarn Spinner: compiled alone in a node, then delivered by a dialogue.
///
/// The `character` attribute Yarn derives from a `Name:` prefix is dropped: ramage does not
/// produce it (it is a dialogue concern).
#[must_use]
pub fn yarn(line: &str) -> Outcome {
    let source = format!("title: Case\n---\n{line}\n===\n");
    let compilation = match YarnCompiler::new()
        .add_file(YarnFile {
            file_name: "case.yarn".into(),
            source,
        })
        .compile()
    {
        Ok(compilation) => compilation,
        Err(error) => return Outcome::Failed(format!("compiler: {error}")),
    };
    let Some(program) = compilation.program else {
        return Outcome::Failed("compiler: no program".into());
    };
    let mut text_provider = StringTableTextProvider::new();
    text_provider.extend_base_language(
        compilation
            .string_table
            .into_iter()
            .map(|(id, info)| (id, info.text)),
    );
    let mut dialogue = Dialogue::new(
        Box::new(yarnspinner::runtime::MemoryVariableStorage::new()),
        Box::new(text_provider),
    );
    dialogue.add_program(program);
    if let Err(error) = dialogue.set_node("Case") {
        return Outcome::Failed(format!("runtime: {error}"));
    }
    loop {
        let events = match dialogue.continue_() {
            Ok(events) => events,
            Err(error) => return Outcome::Failed(format!("runtime: {error}")),
        };
        for event in events {
            match event {
                DialogueEvent::Line(line) => {
                    return Outcome::Parsed {
                        text: line.text,
                        attributes: line
                            .attributes
                            .into_iter()
                            .filter(|a| a.name != yarnspinner::runtime::CHARACTER_ATTRIBUTE)
                            .map(|a| {
                                let properties = a
                                    .properties
                                    .into_iter()
                                    .map(|(k, v)| (k, convert(v)))
                                    .collect();
                                (a.name, a.position, a.length, properties)
                            })
                            .collect(),
                    };
                }
                DialogueEvent::DialogueComplete => {
                    return Outcome::Failed("runtime: no line delivered".into());
                }
                _ => {}
            }
        }
    }
}

fn convert(value: MarkupValue) -> Value {
    match value {
        MarkupValue::Integer(i) => Value::Integer(i),
        MarkupValue::Float(f) => Value::Float(f),
        MarkupValue::String(s) => Value::String(s),
        MarkupValue::Bool(b) => Value::Bool(b),
    }
}
