//! Safe, runtime-independent metadata inspection for approved public asset inputs.

use serde::{Deserialize, Serialize};

pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AssetKind {
    Mesh,
    Material,
    Texture,
    Animation,
    Audio,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AssetMetadata {
    pub format: String,
    pub version: String,
    pub meshes: usize,
    pub materials: usize,
    pub images: usize,
    pub animations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AssetInspectionError {
    InputTooLarge { actual: usize, maximum: usize },
    InvalidJson(String),
    UnsupportedFormat,
    MissingVersion,
}

/// Inspects only bounded glTF JSON metadata; it does not load paths, execute code, or extract assets.
pub fn inspect_gltf_json(bytes: &[u8]) -> Result<AssetMetadata, AssetInspectionError> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(AssetInspectionError::InputTooLarge {
            actual: bytes.len(),
            maximum: MAX_DOCUMENT_BYTES,
        });
    }
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|error| AssetInspectionError::InvalidJson(error.to_string()))?;
    let asset = value
        .get("asset")
        .and_then(serde_json::Value::as_object)
        .ok_or(AssetInspectionError::UnsupportedFormat)?;
    let version = asset
        .get("version")
        .and_then(serde_json::Value::as_str)
        .ok_or(AssetInspectionError::MissingVersion)?;
    Ok(AssetMetadata {
        format: "gltf-json".to_owned(),
        version: version.to_owned(),
        meshes: array_len(&value, "meshes"),
        materials: array_len(&value, "materials"),
        images: array_len(&value, "images"),
        animations: array_len(&value, "animations"),
    })
}

fn array_len(value: &serde_json::Value, key: &str) -> usize {
    value
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map_or(0, Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_synthetic_gltf_metadata_without_loading_assets() {
        let input = br#"{
            "asset": {"version": "2.0"},
            "meshes": [{}, {}],
            "materials": [{}],
            "images": [{}, {}, {}],
            "animations": [{}]
        }"#;
        assert_eq!(
            inspect_gltf_json(input),
            Ok(AssetMetadata {
                format: "gltf-json".to_owned(),
                version: "2.0".to_owned(),
                meshes: 2,
                materials: 1,
                images: 3,
                animations: 1,
            })
        );
    }

    #[test]
    fn rejects_malformed_and_unsupported_documents() {
        assert!(matches!(
            inspect_gltf_json(br#"{"asset": "wrong"}"#),
            Err(AssetInspectionError::UnsupportedFormat)
        ));
        assert!(matches!(
            inspect_gltf_json(br#"{"asset": {"version": "2.0"}"#),
            Err(AssetInspectionError::InvalidJson(_))
        ));
        assert!(matches!(
            inspect_gltf_json(br#"{"asset": {}}"#),
            Err(AssetInspectionError::MissingVersion)
        ));
    }

    #[test]
    fn rejects_oversized_input_before_parsing() {
        let input = vec![b' '; MAX_DOCUMENT_BYTES + 1];
        assert_eq!(
            inspect_gltf_json(&input),
            Err(AssetInspectionError::InputTooLarge {
                actual: MAX_DOCUMENT_BYTES + 1,
                maximum: MAX_DOCUMENT_BYTES,
            })
        );
    }
}
