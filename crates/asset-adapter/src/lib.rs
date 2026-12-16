//! Safe, runtime-independent metadata inspection for approved public asset inputs.
#![forbid(unsafe_code)]

use serde::de::{self, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

/// glTF major version understood by this metadata-only adapter.
pub const SUPPORTED_GLTF_MAJOR_VERSION: u64 = 2;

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
    InputTooLarge {
        actual: usize,
        maximum: usize,
    },
    InvalidJson(String),
    UnsupportedFormat,
    MissingVersion,
    /// The version string is not the required numeric `<major>.<minor>` shape.
    InvalidVersion(String),
    /// The document declares a glTF major version this adapter does not support.
    UnsupportedVersion {
        version: String,
    },
    /// A known field carries a JSON type the glTF schema does not allow.
    InvalidFieldType {
        field: &'static str,
        expected: &'static str,
    },
}

/// Inspects only bounded glTF JSON metadata; it does not load paths, execute code, or extract assets.
///
/// The document is deserialized as a token stream into a small field set. Array entries are
/// counted and discarded, so peak retained memory does not grow with the number of
/// meshes, materials, images or animations.
pub fn inspect_gltf_json(bytes: &[u8]) -> Result<AssetMetadata, AssetInspectionError> {
    if bytes.len() > MAX_DOCUMENT_BYTES {
        return Err(AssetInspectionError::InputTooLarge {
            actual: bytes.len(),
            maximum: MAX_DOCUMENT_BYTES,
        });
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let document = DocumentField::deserialize(&mut deserializer)
        .map_err(|error| AssetInspectionError::InvalidJson(error.to_string()))?;
    deserializer
        .end()
        .map_err(|error| AssetInspectionError::InvalidJson(error.to_string()))?;
    let DocumentField::Document(document) = document else {
        return Err(AssetInspectionError::UnsupportedFormat);
    };
    let Some(AssetField::Header(header)) = document.asset else {
        return Err(AssetInspectionError::UnsupportedFormat);
    };
    let version = match header.version {
        VersionField::Missing => return Err(AssetInspectionError::MissingVersion),
        VersionField::WrongType => {
            return Err(AssetInspectionError::InvalidFieldType {
                field: "asset.version",
                expected: "string",
            });
        }
        VersionField::Text(version) => version,
    };
    let (major, _minor) = parse_version(&version)?;
    if major != SUPPORTED_GLTF_MAJOR_VERSION {
        return Err(AssetInspectionError::UnsupportedVersion { version });
    }
    Ok(AssetMetadata {
        format: "gltf-json".to_owned(),
        version,
        meshes: document.meshes.count("meshes")?,
        materials: document.materials.count("materials")?,
        images: document.images.count("images")?,
        animations: document.animations.count("animations")?,
    })
}

/// Parses the glTF `<major>.<minor>` version shape without accepting arbitrary text.
fn parse_version(version: &str) -> Result<(u64, u64), AssetInspectionError> {
    let (major, minor) = version
        .split_once('.')
        .ok_or_else(|| AssetInspectionError::InvalidVersion(version.to_owned()))?;
    let major = major
        .parse()
        .map_err(|_| AssetInspectionError::InvalidVersion(version.to_owned()))?;
    let minor = minor
        .parse()
        .map_err(|_| AssetInspectionError::InvalidVersion(version.to_owned()))?;
    Ok((major, minor))
}

fn consume_sequence<'de, A: SeqAccess<'de>>(mut sequence: A) -> Result<(), A::Error> {
    while sequence.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

fn consume_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<(), A::Error> {
    while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
    Ok(())
}

/// Top-level document that distinguishes a JSON object from any other JSON value.
enum DocumentField {
    Document(GltfDocument),
    WrongType,
}

impl<'de> Deserialize<'de> for DocumentField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DocumentVisitor;

        impl<'de> Visitor<'de> for DocumentVisitor {
            type Value = DocumentField;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a glTF JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                GltfDocument::deserialize(de::value::MapAccessDeserializer::new(map))
                    .map(DocumentField::Document)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, sequence: A) -> Result<Self::Value, A::Error> {
                consume_sequence(sequence)?;
                Ok(DocumentField::WrongType)
            }

            fn visit_str<E: de::Error>(self, _value: &str) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_string<E: de::Error>(self, _value: String) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_bool<E: de::Error>(self, _value: bool) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_i64<E: de::Error>(self, _value: i64) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_u64<E: de::Error>(self, _value: u64) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_f64<E: de::Error>(self, _value: f64) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(DocumentField::WrongType)
            }
        }

        deserializer.deserialize_any(DocumentVisitor)
    }
}

/// The fields this adapter reads; everything else is ignored without being retained.
#[derive(Deserialize)]
struct GltfDocument {
    asset: Option<AssetField>,
    #[serde(default)]
    meshes: CountedArray,
    #[serde(default)]
    materials: CountedArray,
    #[serde(default)]
    images: CountedArray,
    #[serde(default)]
    animations: CountedArray,
}

#[derive(Default, Deserialize)]
struct AssetHeader {
    #[serde(default)]
    version: VersionField,
}

/// The `asset` field; a non-object value is reported as an unsupported format.
enum AssetField {
    Header(AssetHeader),
    WrongType,
}

impl<'de> Deserialize<'de> for AssetField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AssetVisitor;

        impl<'de> Visitor<'de> for AssetVisitor {
            type Value = AssetField;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a glTF asset object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                AssetHeader::deserialize(de::value::MapAccessDeserializer::new(map))
                    .map(AssetField::Header)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, sequence: A) -> Result<Self::Value, A::Error> {
                consume_sequence(sequence)?;
                Ok(AssetField::WrongType)
            }

            fn visit_str<E: de::Error>(self, _value: &str) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_string<E: de::Error>(self, _value: String) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_bool<E: de::Error>(self, _value: bool) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_i64<E: de::Error>(self, _value: i64) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_u64<E: de::Error>(self, _value: u64) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_f64<E: de::Error>(self, _value: f64) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(AssetField::WrongType)
            }
        }

        deserializer.deserialize_any(AssetVisitor)
    }
}

/// `asset.version`; wrong JSON types are distinguished from a missing string.
#[derive(Default)]
enum VersionField {
    #[default]
    Missing,
    Text(String),
    WrongType,
}

impl<'de> Deserialize<'de> for VersionField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct VersionVisitor;

        impl<'de> Visitor<'de> for VersionVisitor {
            type Value = VersionField;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a glTF version string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(VersionField::Text(value.to_owned()))
            }

            fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(VersionField::Text(value))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, sequence: A) -> Result<Self::Value, A::Error> {
                consume_sequence(sequence)?;
                Ok(VersionField::WrongType)
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                consume_map(map)?;
                Ok(VersionField::WrongType)
            }

            fn visit_bool<E: de::Error>(self, _value: bool) -> Result<Self::Value, E> {
                Ok(VersionField::WrongType)
            }

            fn visit_i64<E: de::Error>(self, _value: i64) -> Result<Self::Value, E> {
                Ok(VersionField::WrongType)
            }

            fn visit_u64<E: de::Error>(self, _value: u64) -> Result<Self::Value, E> {
                Ok(VersionField::WrongType)
            }

            fn visit_f64<E: de::Error>(self, _value: f64) -> Result<Self::Value, E> {
                Ok(VersionField::WrongType)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(VersionField::WrongType)
            }
        }

        deserializer.deserialize_any(VersionVisitor)
    }
}

/// An optional top-level array whose length is counted while its entries are discarded.
#[derive(Default)]
enum CountedArray {
    #[default]
    Missing,
    Present(usize),
    WrongType,
}

impl CountedArray {
    fn count(self, field: &'static str) -> Result<usize, AssetInspectionError> {
        match self {
            Self::Missing => Ok(0),
            Self::Present(count) => Ok(count),
            Self::WrongType => Err(AssetInspectionError::InvalidFieldType {
                field,
                expected: "array",
            }),
        }
    }
}

impl<'de> Deserialize<'de> for CountedArray {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CountedArrayVisitor;

        impl<'de> Visitor<'de> for CountedArrayVisitor {
            type Value = CountedArray;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an array")
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut sequence: A,
            ) -> Result<Self::Value, A::Error> {
                let mut count = 0usize;
                while sequence.next_element::<IgnoredAny>()?.is_some() {
                    count = count.saturating_add(1);
                }
                Ok(CountedArray::Present(count))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                consume_map(map)?;
                Ok(CountedArray::WrongType)
            }

            fn visit_str<E: de::Error>(self, _value: &str) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_string<E: de::Error>(self, _value: String) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_bool<E: de::Error>(self, _value: bool) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_i64<E: de::Error>(self, _value: i64) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_u64<E: de::Error>(self, _value: u64) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_f64<E: de::Error>(self, _value: f64) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(CountedArray::WrongType)
            }
        }

        deserializer.deserialize_any(CountedArrayVisitor)
    }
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
            inspect_gltf_json(br#"[]"#),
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
    fn rejects_unsupported_or_malformed_gltf_versions() {
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "1.0"}}"#),
            Err(AssetInspectionError::UnsupportedVersion {
                version: "1.0".to_owned(),
            })
        );
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "2"}}"#),
            Err(AssetInspectionError::InvalidVersion("2".to_owned()))
        );
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "two"}}"#),
            Err(AssetInspectionError::InvalidVersion("two".to_owned()))
        );
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": 2}}"#),
            Err(AssetInspectionError::InvalidFieldType {
                field: "asset.version",
                expected: "string",
            })
        );
    }

    #[test]
    fn rejects_wrongly_typed_count_fields_instead_of_reporting_zero() {
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "2.0"}, "meshes": "x"}"#),
            Err(AssetInspectionError::InvalidFieldType {
                field: "meshes",
                expected: "array",
            })
        );
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "2.0"}, "materials": {}}"#),
            Err(AssetInspectionError::InvalidFieldType {
                field: "materials",
                expected: "array",
            })
        );
        assert_eq!(
            inspect_gltf_json(br#"{"asset": {"version": "2.0"}, "images": null}"#),
            Err(AssetInspectionError::InvalidFieldType {
                field: "images",
                expected: "array",
            })
        );
    }

    #[test]
    fn counts_large_arrays_while_streaming_them() {
        let entries = 100_000;
        let mut input = String::from(r#"{"asset":{"version":"2.0"},"meshes":["#);
        for index in 0..entries {
            if index > 0 {
                input.push(',');
            }
            input.push_str("{}");
        }
        input.push_str("]}");
        assert!(input.len() < MAX_DOCUMENT_BYTES);
        let metadata = inspect_gltf_json(input.as_bytes()).unwrap();
        assert_eq!(metadata.meshes, entries);
        assert_eq!(metadata.materials, 0);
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
