use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::{ResourceType, Schema, schema::AttributeType};

pub struct Schemas {
    resource_types: HashMap<ResourceType, (String, Vec<String>)>,
    schemas: HashMap<String, Schema>,
}

impl Schemas {
    pub fn new() -> Self {
        Self {
            resource_types: HashMap::new(),
            schemas: HashMap::new(),
        }
    }

    pub fn add_resource_type(&mut self, name: ResourceType, core: String, extensions: Vec<String>) {
        self.resource_types.insert(name, (core, extensions));
    }

    pub fn add_schema(&mut self, id: String, schema: Schema) {
        self.schemas.insert(id, schema);
    }
}

/// Reason why a resource is invalid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    #[error("Resource type '{0}' is not supported.")]
    ResourceTypeNotSupported(ResourceType),
    #[error("Schema '{0}' is not supported.")]
    SchemaNotSupported(String),
    #[error("Attribute '{0}' is not supported.")]
    AttributeNotSupported(String),
    #[error("Required attribute '{0}' is missing.")]
    AttributeMissing(String),
    #[error("Attribute '{attribute}' has type '{actual:?}' but expected type '{expected}'.")]
    AttributeTypeMismatch { attribute: String, expected: AttributeType, actual: Value },
    #[error("Attribute is multi valued")]
    AttributeIsMultiValued(String),
    #[error("Attribute is not multi valued")]
    AttributeNotMultiValued(String),
}

impl ValidationError {
    pub fn prefix_attr(self, prefix: &str) -> ValidationError {
        match self {
            ValidationError::ResourceTypeNotSupported(_) => self,
            ValidationError::SchemaNotSupported(_) => self,
            ValidationError::AttributeNotSupported(attr) =>
                ValidationError::AttributeNotSupported(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeMissing(attr) =>
                ValidationError::AttributeMissing(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeTypeMismatch { attribute, expected, actual, ..} =>
                ValidationError::AttributeTypeMismatch { attribute: format!("{}.{}", prefix, attribute), expected, actual },
            ValidationError::AttributeIsMultiValued(attr) =>
                ValidationError::AttributeIsMultiValued(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeNotMultiValued(attr) =>
                ValidationError::AttributeIsMultiValued(format!("{}.{}", prefix, attr)),
        }
    }
}

impl Schemas {
    pub fn validate(&self, resource: &crate::Resource) -> Result<(), ValidationError> {
        let Some((core, extensions)) = self.resource_types.get(&resource.meta.resource_type) else {
            return Err(ValidationError::ResourceTypeNotSupported(resource.meta.resource_type.clone()));
        };

        if let Some(schema) = resource.schemas.iter().find(|s| *s != core && ! extensions.contains(s)) {
            return Err(ValidationError::SchemaNotSupported(schema.clone()));
        }

        // Validate core schema attributes
        if let Some(schema) = self.schemas.get(core) {
            validate_attribute(
                resource.attributes.iter().filter(|(name, _)| !extensions.contains(name)),
                schema
            )?;
            validate_required(&resource.attributes, schema)?;
        }

        // Validate extension schema attributes
        for extension in extensions {
            if let Some(Value::Object(sub_attr)) = resource.attributes.get(extension) {
                if let Some(schema) = self.schemas.get(extension) {
                    validate_attribute(
                        sub_attr.iter(),
                        schema
                    ).map_err(|e| e.prefix_attr(&format!("[{extension}]")))?;
                    validate_required(&sub_attr, schema)?;
                }
            }
        }
        Ok(())
    }
}

fn validate_attribute<'a, I>(attributes: I, schema: &Schema) -> Result<(), ValidationError>
where 
    I: Iterator<Item = (&'a String, &'a Value)>,
{
    for (name, value) in attributes {

        let Some(attr) = schema.iter().find(|a| a.name == *name) else {
            return Err(ValidationError::AttributeNotSupported(name.clone()));
        };

        if attr.multi_valued {
            let Value::Array(values) = value else {
                return Err(ValidationError::AttributeIsMultiValued(name.clone()));
            };

            for (idx, value) in values.iter().enumerate() {
                validate_attribute_value(&format!("{}[{}]", name, idx), attr, value)?;
            }
        } else {
            if let Value::Array(_) = value {
                return Err(ValidationError::AttributeNotMultiValued(name.clone()));
            }
            validate_attribute_value(name, attr, value)?;
        }
    }

    Ok(())
}

fn validate_attribute_value(name: &String, attr: &crate::schema::Attribute, value: &Value) -> Result<(), ValidationError> {
    match attr.r#type {
        AttributeType::String | AttributeType::Binary | AttributeType::Reference => {
            if !value.is_string() {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: attr.r#type.clone(),
                    actual: value.clone()
                });
            }
        },
        AttributeType::Boolean => {
            if !value.is_boolean() {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: attr.r#type.clone(),
                    actual: value.clone()
                });
            }
        },
        AttributeType::Decimal => {
            if !value.is_number() {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: attr.r#type.clone(),
                    actual: value.clone()
                });
            }
        },
        AttributeType::Integer => {
            if !(value.is_i64() || value.is_u64()) {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: attr.r#type.clone(),
                    actual: value.clone()
                });
            }
        },
        AttributeType::DateTime => (),
        AttributeType::Complex => {
            let Value::Object(sub_attributes) = value else {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: AttributeType::Complex, 
                    actual: value.clone()
                });
            };

            if let Some(sub_schema) = &attr.sub_attributes {
                validate_attribute(sub_attributes.iter(), sub_schema)
                    .map_err(|e| e.prefix_attr(name))?;
            }
        },
    }

    Ok(())
}

fn validate_required(attributes: &Map<String, Value>, schema: &Schema) -> Result<(), ValidationError> {
    for attr in schema {
        if !attr.required {
            continue;
        }

        match attributes.get(&attr.name) {
            None | Some(Value::Null) => return Err(ValidationError::AttributeMissing(attr.name.clone())),
            Some(Value::Array(values)) if values.is_empty() => {
                return Err(ValidationError::AttributeMissing(attr.name.clone()));
            }
            Some(_) => (),
        }
    }

    Ok(())
 }

#[cfg(test)]
mod tests {
    use scim_v2::models::scim_schema::get_schemas;

use super::*;

    fn mock_schemas() -> Schemas {
        let mut schemas = Schemas::new();
        schemas.add_resource_type(
            ResourceType::User,
            "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            vec!["urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string()],
        );

        let scim_schemas = get_schemas(vec!["user", "enterprise_user"])
            .unwrap();
        for scim_schema in scim_schemas {
            let attributes = serde_json::to_value(scim_schema.attributes).unwrap();
            let schema = serde_json::from_value(attributes).unwrap();
            schemas.add_schema(scim_schema.id, schema);
        }

        schemas
    }

    #[test]
    fn fails_on_unknown_resource_type() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::from("Test"),
                last_modified: None,
                version: None,
            },
            attributes: serde_json::Map::new(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::ResourceTypeNotSupported(ResourceType::from("Test"))));
    }

    #[test]
    fn fails_on_unsuported_schema() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:core:2.0:Group".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::Map::new(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::SchemaNotSupported("urn:ietf:params:scim:schemas:core:2.0:Group".to_string())));
    }

    #[test]
    fn validate_enterprise_user_extension() {
        let schemas = mock_schemas();
        let resource: crate::Resource = serde_json::from_str(include_str!("../../testdata/rfc7643/enterprise_user_extension.json")).unwrap();

        assert_eq!(schemas.validate(&resource), Ok(()));
    }

    #[test]
    fn validate_rejects_unknown_attribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "unknownAttribute": "value"
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("unknownAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_unknown_subattribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "name": {
                    "givenName": "Alice",
                    "unknownSubAttribute": "value"
                }
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("name.unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_unknown_extension_subattribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User": {
                    "manager": {
                        "unknownSubAttribute": "value"
                    }
                }
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("[urn:ietf:params:scim:schemas:extension:enterprise:2.0:User].manager.unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_unknown_multi_valued_subattribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "emails": [
                    {
                        "unknownSubAttribute": "value"
                    }
                ]
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("emails[0].unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_missing_required_attribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::Map::new(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMissing("userName".to_string())));
    }

    #[test]
    fn validate_rejects_missing_required_attribute() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
                "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::Map::new(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMissing("userName".to_string())));
    }

    #[test]
    fn validate_rejects_multivalued() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": ["Alice", "Bob"],
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeNotMultiValued("userName".to_string()))
        );
    }

    #[test]
    fn validate_rejects_non_multivalued() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "emails": {}
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeIsMultiValued("emails".to_string()))
        );
    }

    #[test]
    fn validate_rejects_non_strings() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "displayName": 42,
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "displayName".to_string(),
                expected: AttributeType::String,
                actual: Value::Number(42.into())
            })
        );
    }

    #[test]
    fn validate_rejects_non_binary() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "x509Certificates": [
                    {"value": 42}
                ],
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "x509Certificates[0].value".to_string(),
                expected: AttributeType::Binary,
                actual: Value::Number(42.into())
            })
        );
    }

    #[test]
    fn validate_rejects_non_reference() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "groups": [
                    {"$ref": 42}
                ]
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "groups[0].$ref".to_string(),
                expected: AttributeType::Reference,
                actual: Value::Number(42.into())
            })
        );
    }

    #[test]
    fn validate_rejects_non_complex() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "name": 42,
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "name".to_string(),
                expected: AttributeType::Complex,
                actual: Value::Number(42.into())
            })
        );
    }

    #[test]
    fn validate_rejects_non_boolean() {
        let schemas = mock_schemas();
        let resource = crate::Resource {
            schemas: vec![
                "urn:ietf:params:scim:schemas:core:2.0:User".to_string(),
            ],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(serde_json::json!({
                "userName": "Alice",
                "active": 42,
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "active".to_string(),
                expected: AttributeType::Boolean,
                actual: Value::Number(42.into())
            })
        );
    }
}