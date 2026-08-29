use std::fmt;

use serde::de::DeserializeOwned;

use super::ProjectSpec;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpecFormat {
    Yaml,
    Json,
}

#[derive(Debug)]
pub struct SpecParser;

impl SpecParser {
    pub fn parse(bytes: &[u8], format: SpecFormat) -> Result<ProjectSpec, SpecError> {
        let spec = match format {
            SpecFormat::Yaml => deserialize_yaml(bytes),
            SpecFormat::Json => deserialize_json(bytes),
        }?;
        validate(&spec)?;
        Ok(spec)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpecError {
    id: &'static str,
    path: String,
    message: String,
}

impl SpecError {
    pub fn id(&self) -> &'static str {
        self.id
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.id, self.path, self.message)
    }
}

impl std::error::Error for SpecError {}

fn deserialize_yaml<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SpecError> {
    let deserializer = serde_yaml_ng::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(deserializer).map_err(schema_error)
}

fn deserialize_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SpecError> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(&mut deserializer).map_err(schema_error)
}

fn schema_error(error: serde_path_to_error::Error<impl fmt::Display>) -> SpecError {
    let base_path = error.path().to_string();
    let message = error.inner().to_string();
    let unknown_field = extract_unknown_field(&message);
    let path = match unknown_field {
        Some(field) if base_path.ends_with(field) => base_path,
        Some(field) if base_path.is_empty() => field.to_owned(),
        Some(field) => format!("{base_path}.{field}"),
        None if base_path.is_empty() => "$".to_owned(),
        None => base_path,
    };
    SpecError {
        id: if unknown_field.is_some() {
            "SPEC.SCHEMA.UNKNOWN_FIELD"
        } else {
            "SPEC.SCHEMA.INVALID"
        },
        path,
        message,
    }
}

fn extract_unknown_field(message: &str) -> Option<&str> {
    let marker = "unknown field `";
    let rest = &message[message.find(marker)? + marker.len()..];
    rest.split_once('`').map(|(field, _)| field)
}

fn validate(spec: &ProjectSpec) -> Result<(), SpecError> {
    if !is_kebab_name(&spec.identity.name) {
        return Err(SpecError {
            id: "SPEC.VALUE.INVALID_PROJECT_NAME",
            path: "identity.name".to_owned(),
            message: "project name must be lowercase kebab-case".to_owned(),
        });
    }
    Ok(())
}

fn is_kebab_name(value: &str) -> bool {
    let mut segments = value.split('-');
    let Some(first) = segments.next() else {
        return false;
    };
    valid_name_segment(first, true) && segments.all(|segment| valid_name_segment(segment, false))
}

fn valid_name_segment(segment: &str, require_alpha_first: bool) -> bool {
    let mut characters = segment.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let first_valid = if require_alpha_first {
        first.is_ascii_lowercase()
    } else {
        first.is_ascii_lowercase() || first.is_ascii_digit()
    };
    first_valid && characters.all(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
}
