use std::path::{Component, Path};

use super::PlanError;

pub(super) fn normalize(raw: &str) -> Result<String, PlanError> {
    if raw.is_empty() {
        return Err(PlanError::new("PATH.EMPTY", raw, "path is empty"));
    }
    let normalized = raw.replace('\\', "/");
    let path = Path::new(&normalized);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(PlanError::new(
            "PATH.TRAVERSAL",
            raw,
            "path must remain relative to the project root",
        ));
    }

    let mut clean = Vec::new();
    for component in normalized.split('/') {
        if component.is_empty() || component == "." || component == ".." {
            return Err(PlanError::new(
                "PATH.TRAVERSAL",
                raw,
                "path contains an empty or relative component",
            ));
        }
        if component.contains(':') {
            return Err(PlanError::new(
                "PATH.ALTERNATE_DATA_STREAM",
                raw,
                "path contains a colon",
            ));
        }
        let portable = component.trim_end_matches(['.', ' ']);
        if portable.len() != component.len() {
            return Err(PlanError::new(
                "PATH.NON_PORTABLE_COMPONENT",
                raw,
                "path component ends with a dot or space",
            ));
        }
        if is_windows_device_name(portable) {
            return Err(PlanError::new(
                "PATH.WINDOWS_DEVICE_NAME",
                raw,
                "path uses a reserved Windows device name",
            ));
        }
        clean.push(component);
    }
    Ok(clean.join("/"))
}

pub(super) fn validate_destination(root: &Path, normalized: &str) -> Result<(), PlanError> {
    if has_reparse_attribute(
        &std::fs::symlink_metadata(root).map_err(|error| {
            PlanError::new(
                "PATH.DESTINATION_INSPECTION_FAILED",
                ".",
                error.to_string(),
            )
        })?,
    ) {
        return Err(PlanError::new(
            "PATH.REPARSE_POINT",
            ".",
            "project root is a filesystem reparse point",
        ));
    }

    let mut cursor = root.to_path_buf();
    let components: Vec<_> = normalized.split('/').collect();
    for (index, component) in components.iter().enumerate() {
        cursor.push(component);
        let metadata = match std::fs::symlink_metadata(&cursor) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => {
                return Err(PlanError::new(
                    "PATH.DESTINATION_INSPECTION_FAILED",
                    normalized,
                    error.to_string(),
                ));
            }
        };
        if has_reparse_attribute(&metadata) {
            return Err(PlanError::new(
                "PATH.REPARSE_POINT",
                normalized,
                format!("managed path crosses reparse component {component:?}"),
            ));
        }
        if index + 1 < components.len() && !metadata.is_dir() {
            return Err(PlanError::new(
                "COLLISION.NON_DIRECTORY_ANCESTOR",
                normalized,
                format!("managed ancestor {component:?} is not a directory"),
            ));
        }
    }
    Ok(())
}

fn has_reparse_attribute(metadata: &std::fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn is_windows_device_name(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or(component)
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || stem.strip_prefix("COM").is_some_and(|number| {
            matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
        || stem.strip_prefix("LPT").is_some_and(|number| {
            matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
        })
}
