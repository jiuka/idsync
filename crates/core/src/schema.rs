use std::fmt::Display;

use serde::{Deserialize, Serialize};

mod schemas;
pub use schemas::Schemas;

// A Schema is a collection of attributes.
pub type Schema =  Vec<Attribute>;

/// Attribute of a schema
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attribute {
    pub name: String,
    #[serde(default)]
    pub r#type: AttributeType,
    pub multi_valued: bool,
    pub description: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub case_exact: bool,
    #[serde(default)]
    pub mutability: AttributeMutability,
    #[serde(default)]
    pub returned: AttributeReturned,
    #[serde(default)]
    pub uniqueness: AttributeUniqueness,
    pub sub_attributes: Option<Vec<Attribute>>,
}

impl Attribute {
    /// Returns true if the attribute is changeable (i.e., can be modified).
    pub fn is_changeable(&self) -> bool {
        matches!(self.mutability, AttributeMutability::ReadWrite)
    }

    /// Returns true if the attribute is unique (i.e., has a uniqueness constraint).
    pub fn is_unique(&self) -> bool {
        !matches!(self.uniqueness, AttributeUniqueness::None)
    }
}

/// Attribute data type
/// https://www.rfc-editor.org/info/rfc7643/#section-2.3
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeType {
    #[default]
    String,
    Boolean,
    Decimal,
    Integer,
    DateTime,
    Binary,
    Reference,
    Complex,
}

impl Display for AttributeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            AttributeType::String => "string",
            AttributeType::Boolean => "boolean",
            AttributeType::Decimal => "decimal",
            AttributeType::Integer => "integer",
            AttributeType::DateTime => "datetime",
            AttributeType::Binary => "binary",
            AttributeType::Reference => "reference",
            AttributeType::Complex => "complex",
        };
        f.write_str(s)
    }
}

/// Attribute mutability
/// https://www.rfc-editor.org/info/rfc7643/#section-7
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeMutability {
    ReadOnly,
    #[default]
    ReadWrite,
    Immutable,
    WriteOnly,
}


/// Attribute returned
/// https://www.rfc-editor.org/info/rfc7643/#section-7
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeReturned {
    Always,
    Never,
    #[default]
    Default,
    Request,
}

/// Attribute uniqueness
/// https://www.rfc-editor.org/info/rfc7643/#section-7
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeUniqueness {
    #[default]
    None,
    Server,
    Global,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_attribute() -> Attribute {
        Attribute {
            name: "test".to_string(),
            r#type: AttributeType::String,
            multi_valued: false,
            description: Some("A test attribute".to_string()),
            required: true,
            case_exact: false,
            mutability: AttributeMutability::ReadWrite,
            returned: AttributeReturned::Default,
            uniqueness: AttributeUniqueness::None,
            sub_attributes: None,
        }
    }

    #[test]
    fn attribute_deserializes_scim_schema() {
        for scim_schema in scim_v2::models::scim_schema::get_schemas(vec!["user", "enterprise_user", "group"]).unwrap() {
            for attr in scim_schema.attributes {
                let json = serde_json::to_string(&attr).unwrap();
                let parsed = serde_json::from_str::<Attribute>(&json);
                assert!(parsed.is_ok(), "Parsing {:?}/{:?} failed: {:?}", scim_schema.name, attr.name, parsed);
            }
        }
    }

    #[test]
    fn attribute_mutability_is_changeable() {
        let mut attr = test_attribute();

        attr.mutability = AttributeMutability::ReadOnly;
        assert!(!attr.is_changeable());

        attr.mutability = AttributeMutability::ReadWrite;
        assert!(attr.is_changeable());

        attr.mutability = AttributeMutability::Immutable;
        assert!(!attr.is_changeable());

        attr.mutability = AttributeMutability::WriteOnly;
        assert!(!attr.is_changeable());
    }

    #[test]
    fn attribute_uniqueness_is_correct() {
        let mut attr = test_attribute();

        attr.uniqueness = AttributeUniqueness::None;
        assert!(!attr.is_unique());

        attr.uniqueness = AttributeUniqueness::Server;
        assert!(attr.is_unique());

        attr.uniqueness = AttributeUniqueness::Global;
        assert!(attr.is_unique());
    }
}