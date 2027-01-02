use std::{collections::HashMap};

use chrono::{DateTime, NaiveDateTime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Attribute, ResourceType, Schema, schema::AttributeType};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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
    #[error("No schemas declared.")]
    SchemaNotDeclared,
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
    #[error("Attribute has multiple primaries.")]
    AttributeMultiplePrimaries(String),
}

impl ValidationError {
    pub fn prefix_attr(self, prefix: &str) -> ValidationError {
        match self {
            ValidationError::ResourceTypeNotSupported(_) => self,
            ValidationError::SchemaNotSupported(_) => self,
            ValidationError::SchemaNotDeclared => self,
            ValidationError::AttributeNotSupported(attr) =>
                ValidationError::AttributeNotSupported(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeMissing(attr) =>
                ValidationError::AttributeMissing(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeTypeMismatch { attribute, expected, actual, ..} =>
                ValidationError::AttributeTypeMismatch { attribute: format!("{}.{}", prefix, attribute), expected, actual },
            ValidationError::AttributeIsMultiValued(attr) =>
                ValidationError::AttributeIsMultiValued(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeNotMultiValued(attr) =>
                ValidationError::AttributeNotMultiValued(format!("{}.{}", prefix, attr)),
            ValidationError::AttributeMultiplePrimaries(attr) =>
                ValidationError::AttributeMultiplePrimaries(format!("{}.{}", prefix, attr)),
        }
    }
}

impl Schemas {
    pub fn validate(&self, resource: &crate::Resource) -> Result<(), ValidationError> {
        let Some((core, extensions)) = self.resource_types.get(&resource.meta.resource_type) else {
            return Err(ValidationError::ResourceTypeNotSupported(resource.meta.resource_type.clone()));
        };


        if resource.schemas.is_empty() {
            return Err(ValidationError::SchemaNotDeclared);
        }

        if let Some(schema) = resource.schemas.iter().find(|s| *s != core && ! extensions.contains(s)) {
            return Err(ValidationError::SchemaNotSupported(schema.clone()));
        }

        // Validate core schema attributes
        if let Some(schema) = self.schemas.get(core) {
            validate_attribute(
                resource.attributes.iter().filter(|(name, _)| !resource.schemas.contains(name)),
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
                    validate_required(&sub_attr, schema)
                        .map_err(|e| e.prefix_attr(&format!("[{extension}]")))?;
                }
            } else if let Some(actual)= resource.attributes.get(extension) && !actual.is_null() {
                return Err(ValidationError::AttributeTypeMismatch {
                    attribute: format!("[{extension}]"),
                    expected: AttributeType::Complex,
                    actual: actual.clone()
                });
            }
        }
        Ok(())
    }

    /// Removes all schemas, attributes and sub-attributes which are not
    /// supported by the type of the resource and its schemas.
    pub fn strip(&self, resource: &mut crate::Resource) -> Result<(), ValidationError> {
        let Some((core, extensions)) = self.resource_types.get(&resource.meta.resource_type) else {
            return Err(ValidationError::ResourceTypeNotSupported(resource.meta.resource_type.clone()));
        };

        // Strip schemas
        resource.schemas.retain(|s| s == core || extensions.contains(s));

        // Strip core attributes
        if let Some(schema) = self.schemas.get(core) {
            let keep_extensions = extensions.iter().map(|e| e.as_str()).collect();

            strip_attrubite(&mut resource.attributes, schema, keep_extensions);
        }

        // Strip extension attributes
        for extension in extensions {
            if let Some(Value::Object(sub_attr)) = resource.attributes.get_mut(extension) {
                if let Some(schema) = self.schemas.get(extension) {
                    strip_attrubite(sub_attr, schema, vec![]);
                }
                if sub_attr.is_empty() {
                    resource.attributes.remove(extension);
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
        
        if value == &Value::Null { continue };

        if attr.multi_valued {
            let Value::Array(values) = value else {
                return Err(ValidationError::AttributeIsMultiValued(name.clone()));
            };

            if values.iter().filter(|a| {
                a.as_object().is_some_and(|b| b.get("primary").is_some_and(|p| p.as_bool() == Some(true)))
            }).count() > 1 {
                return Err(ValidationError::AttributeMultiplePrimaries(name.clone()));
            }

            for (idx, value) in values.iter().enumerate() {
                validate_attribute_value(&format!("{}[{}]", name, idx), attr, value)?;
                if let Value::Object(attributes) = value &&
                    let Some(schema) = &attr.sub_attributes {
                    validate_required(attributes, &schema)
                        .map_err(|e| e.prefix_attr(&format!("{}[{}]", name, idx)))?;
                }
            }

        } else {
            if let Value::Array(_) = value {
                return Err(ValidationError::AttributeNotMultiValued(name.clone()));
            }
            validate_attribute_value(name, attr, value)?;
            if let Value::Object(attributes) = value &&
                let Some(schema) = &attr.sub_attributes {
                validate_required(attributes, schema)
                        .map_err(|e| e.prefix_attr(&name))?;
            }
        }
    }

    Ok(())
}

fn validate_attribute_value(name: &String, attr: &crate::schema::Attribute, value: &Value) -> Result<(), ValidationError> {
    if value == &Value::Null {
        return Ok(())
    }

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
        AttributeType::DateTime => {
            if !value.as_str().map_or(false, |str| {
                DateTime::parse_from_rfc3339(str).is_ok() ||
                NaiveDateTime::parse_from_str(str, "%Y-%m-%dT%H:%M:%S").is_ok()
            }) {
                return Err(ValidationError::AttributeTypeMismatch { 
                        attribute: name.clone(), 
                        expected: attr.r#type.clone(),
                        actual: value.clone()
                });
            }
        },
        AttributeType::Complex => {
            let Value::Object(sub_attributes) = value else {
                return Err(ValidationError::AttributeTypeMismatch { 
                    attribute: name.clone(), 
                    expected: AttributeType::Complex, 
                    actual: value.clone()
                });
            };

            if let Some(sub_schema) = &attr.sub_attributes {
                let mut schema = sub_schema.clone();
                schema.append(&mut default_multi_valued_sub_attributes());

                validate_attribute(sub_attributes.iter(), &schema)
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

fn strip_attrubite(attributes: &mut Map<String, Value>, schema: &Schema, keep: Vec<&str>) -> bool {
    let keep: Vec<&str> = schema.iter().map(|a| a.name.as_str()).chain(keep).collect();
    attributes.retain(|a, _| keep.contains(&a.as_str()));

    for attr in schema.iter().filter(|a| a.r#type == AttributeType::Complex) {
        let Some(sub_schema) = &attr.sub_attributes else { continue; };
        let Some(sub_attr) = attributes.get_mut(&attr.name) else { continue; };

        if let Value::Object(sub_attr) = sub_attr && !attr.multi_valued {
            strip_attrubite(sub_attr, &sub_schema, vec![]);
            if sub_attr.is_empty() {
                attributes.remove(&attr.name);
            }
        } else if let Value::Array(sub_attrs) = sub_attr && attr.multi_valued {
            for sub_attr in sub_attrs.iter_mut() {
                if let Value::Object(sub_attr) = sub_attr {
                    strip_attrubite(sub_attr, &sub_schema, vec![]);
                }
            }
            sub_attrs.retain(|v| {
                v.as_object().map(|o| !o.is_empty()).unwrap_or(true)
            });
            if sub_attrs.len() == 0 {
                attributes.remove(&attr.name);
            }
        }
    }
    true
}

// Default SubAttributes for multi-valued attributes. 
// https://www.rfc-editor.org/info/rfc7643/#section-2.4
fn default_multi_valued_sub_attributes() -> Vec<Attribute> {
    vec![
        Attribute { name: "type".to_string(), r#type: AttributeType::String, ..Default::default() },
        Attribute { name: "primary".to_string(), r#type: AttributeType::Boolean, ..Default::default() },
        Attribute { name: "display".to_string(), r#type: AttributeType::String, mutability: crate::schema::AttributeMutability::Immutable ,..Default::default() },
        Attribute { name: "value".to_string(), r#type: AttributeType::String, ..Default::default() },
        Attribute { name: "$ref".to_string(), r#type: AttributeType::Reference, ..Default::default() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use scim_v2::models::scim_schema::get_schemas;
    use serde_json::json;

    const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
    const ENTERPRISE_USER: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";

    fn mock_schemas() -> Schemas {
        let mut schemas = Schemas::new();
        schemas.add_resource_type(
            ResourceType::User,
            USER.to_string(),
            vec![ENTERPRISE_USER.to_string()],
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

    /// A user resource with the core and enterprise schema and the given attributes.
    fn user(attributes: Value) -> crate::Resource {
        crate::Resource {
            schemas: vec![USER.to_string(), ENTERPRISE_USER.to_string()],
            id: None,
            external_id: None,
            meta: crate::Meta {
                resource_type: ResourceType::User,
                last_modified: None,
                version: None,
            },
            attributes: serde_json::from_value(attributes).unwrap(),
        }
    }

    #[test]
    fn fails_on_unknown_resource_type() {
        let schemas = mock_schemas();
        let mut resource = user(json!({}));
        resource.meta.resource_type = ResourceType::from("Test");

        assert_eq!(schemas.validate(&resource), Err(ValidationError::ResourceTypeNotSupported(ResourceType::from("Test"))));
    }

    #[test]
    fn fails_on_missing_schema() {
        let schemas = mock_schemas();
        let mut resource = user(json!({}));
        resource.schemas = vec![];

        assert_eq!(schemas.validate(&resource), Err(ValidationError::SchemaNotDeclared));
    }

    #[test]
    fn fails_on_undeclared_schema() {
        let schemas = mock_schemas();
        let mut resource = user(json!({
            "userName": "Alice",
            ENTERPRISE_USER: {},
        }));
        resource.schemas = vec![USER.to_string()];

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported(ENTERPRISE_USER.to_string())));
    }

    #[test]
    fn fails_on_unsuported_schema() {
        let schemas = mock_schemas();
        let mut resource = user(json!({}));
        resource.schemas.push("urn:ietf:params:scim:schemas:core:2.0:Group".to_string());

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
        let resource = user(json!({
            "userName": "Alice",
            "unknownAttribute": "value"
        }));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("unknownAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_unknown_subattribute() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "name": {
                "givenName": "Alice",
                "unknownSubAttribute": "value"
            }
        }));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("name.unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_unknown_extension_subattribute() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User": {
                "manager": {
                    "unknownSubAttribute": "value"
                }
            }
        }));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("[urn:ietf:params:scim:schemas:extension:enterprise:2.0:User].manager.unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_non_complex_extension() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            ENTERPRISE_USER: 42
        }));

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: format!("[{ENTERPRISE_USER}]"),
                expected: AttributeType::Complex,
                actual: json!(42)
            })
        );
    }

    #[test]
    fn validate_rejects_unknown_multi_valued_subattribute() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "emails": [
                {
                    "unknownSubAttribute": "value"
                }
            ]
        }));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeNotSupported("emails[0].unknownSubAttribute".to_string())));
    }

    #[test]
    fn validate_rejects_missing_required_attribute() {
        let schemas = mock_schemas();
        let resource = user(json!({}));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMissing("userName".to_string())));
    }

    #[test]
    fn validate_rejects_missing_required_subattribute() {
        let mut schemas = mock_schemas();
        schemas.add_resource_type(ResourceType::from("Test"), "com.example.Test".to_string(), vec![]);
        schemas.add_schema("com.example.Test".to_string(), serde_json::from_value(json!([{
            "name": "complex",
            "type": "complex",
            "multiValued": false,
            "subAttributes": [
                {"name": "required", "multiValued": false, "required": true},
                {"name": "value", "multiValued": false},
            ]
        }])).unwrap());


        let resource = crate::Resource {
            schemas: vec!["com.example.Test".to_string()],
            id: Some("t1".to_string()),
            external_id: None,
            meta: crate::Meta { resource_type: ResourceType::from("Test"), last_modified: None, version: None },
            attributes: serde_json::from_value(json!({
                "complex" : {"value": "value"},
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMissing("complex.required".to_string())));
    }

    #[test]
    fn validate_rejects_missing_required_multi_valued_subattribute() {
        let mut schemas = mock_schemas();
        schemas.add_resource_type(ResourceType::from("Test"), "com.example.Test".to_string(), vec![]);
        schemas.add_schema("com.example.Test".to_string(), serde_json::from_value(json!([{
            "name": "complex",
            "type": "complex",
            "multiValued": true,
            "subAttributes": [
                {"name": "required", "multiValued": false, "required": true},
                {"name": "value", "multiValued": false},
            ]
        }])).unwrap());


        let resource = crate::Resource {
            schemas: vec!["com.example.Test".to_string()],
            id: Some("t1".to_string()),
            external_id: None,
            meta: crate::Meta { resource_type: ResourceType::from("Test"), last_modified: None, version: None },
            attributes: serde_json::from_value(json!({
                "complex" : [
                    {"value": "value"}
                ],
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMissing("complex[0].required".to_string())));
    }

    #[test]
    fn validate_rejects_multivalued() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": ["Alice", "Bob"],
        }));

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeNotMultiValued("userName".to_string()))
        );
    }

    #[test]
    fn validate_rejects_non_multivalued() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "emails": {}
        }));

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeIsMultiValued("emails".to_string()))
        );
    }

    #[test]
    fn validate_rejects_multiple_primaries() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "emails": [
                {"primary": true},
                {"primary": true},
            ]
        }));

        assert_eq!(schemas.validate(&resource), Err(ValidationError::AttributeMultiplePrimaries("emails".to_string())));
    }

    #[test]
    fn validate_rejects_non_strings() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "displayName": 42,
        }));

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
        let resource = user(json!({
            "userName": "Alice",
            "x509Certificates": [
                {"value": 42}
            ],
        }));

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
        let resource = user(json!({
            "userName": "Alice",
            "groups": [
                {"$ref": 42}
            ]
        }));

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
        let resource = user(json!({
            "userName": "Alice",
            "name": 42,
        }));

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
        let resource = user(json!({
            "userName": "Alice",
            "active": 42,
        }));

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "active".to_string(),
                expected: AttributeType::Boolean,
                actual: Value::Number(42.into())
            })
        );
    }

    #[test]
    fn validate_accepts_date_time() {
        let mut schemas = mock_schemas();
        schemas.add_resource_type(ResourceType::from("Test"), "com.example.Test".to_string(), vec![]);
        schemas.add_schema("com.example.Test".to_string(), serde_json::from_value(json!([
            {"name": "dateTime", "type": "dateTime", "multiValued": false},
        ])).unwrap());


        let resource = crate::Resource {
            schemas: vec!["com.example.Test".to_string()],
            id: Some("t1".to_string()),
            external_id: None,
            meta: crate::Meta { resource_type: ResourceType::from("Test"), last_modified: None, version: None },
            attributes: serde_json::from_value(json!({
                "dateTime" : "2001-10-26T19:32:52Z",
            })).unwrap(),
        };

        assert_eq!(schemas.validate(&resource), Ok(()));
    }

    #[test]
    fn validate_rejects_non_date_time() {
        let mut schemas = mock_schemas();
        schemas.add_resource_type(ResourceType::from("Test"), "com.example.Test".to_string(), vec![]);
        schemas.add_schema("com.example.Test".to_string(), serde_json::from_value(json!([{
            "name": "dateTime",
            "type": "dateTime",
            "multiValued": false,
        }])).unwrap());


        let resource = crate::Resource {
            schemas: vec!["com.example.Test".to_string()],
            id: Some("t1".to_string()),
            external_id: None,
            meta: crate::Meta { resource_type: ResourceType::from("Test"), last_modified: None, version: None },
            attributes: serde_json::from_value(json!({
                "dateTime" : 42,
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "dateTime".to_string(),
                expected: AttributeType::DateTime,
                actual: json!(42)
            })
        );
    }

    #[test]
    fn validate_rejects_invalid_date_time() {
        let mut schemas = mock_schemas();
        schemas.add_resource_type(ResourceType::from("Test"), "com.example.Test".to_string(), vec![]);
        schemas.add_schema("com.example.Test".to_string(), serde_json::from_value(json!([{
            "name": "dateTime",
            "type": "dateTime",
            "multiValued": false,
        }])).unwrap());


        let resource = crate::Resource {
            schemas: vec!["com.example.Test".to_string()],
            id: Some("t1".to_string()),
            external_id: None,
            meta: crate::Meta { resource_type: ResourceType::from("Test"), last_modified: None, version: None },
            attributes: serde_json::from_value(json!({
                "dateTime" : "yesterday",
            })).unwrap(),
        };

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeTypeMismatch {
                attribute: "dateTime".to_string(),
                expected: AttributeType::DateTime,
                actual: json!("yesterday")
            })
        );
    }

    #[test]
    fn validate_accepts_null_as_unassigned() {
        let schemas = mock_schemas();
        let resource = user(json!({
            "userName": "Alice",
            "displayName": null,
            "emails": null,
            "name": {"givenName": null},
            ENTERPRISE_USER: null,
        }));

        assert_eq!(schemas.validate(&resource), Ok(()));
    }

    #[test]
    fn validate_rejects_null_required_attribute() {
        let schemas = mock_schemas();
        let resource = user(json!({"userName": null}));

        assert_eq!(
            schemas.validate(&resource),
            Err(ValidationError::AttributeMissing("userName".to_string()))
        );
    }

    #[test]
    fn strip_removes_unsupported_schemas() {
        let schemas = mock_schemas();
        let mut resource = user(json!({}));
        resource.schemas.push("urn:ietf:params:scim:schemas:core:2.0:Group".to_string());

        assert_eq!(schemas.strip(&mut resource), Ok(()));
        assert_eq!(resource.schemas, vec![
            USER.to_string(),
            ENTERPRISE_USER.to_string()
        ]);
    }

    #[test]
    fn strip_removes_unsupported_attributes() {
        let schemas = mock_schemas();
        let mut resource = user(json!({
            "userName": "Alice",
            "unknownAttribute": "value",
            "name" : {
                "unknownSubAttribute": "value",
            },
            "emails": [
                {
                    "unknownSubAttribute": "value",
                },
            ],
            ENTERPRISE_USER: {
                "unknownAttribute": "value",
                "manager": {
                    "unknownSubAttribute": "value",
                }
            }
        }));

        assert_eq!(schemas.strip(&mut resource), Ok(()));
        assert_eq!(resource.attributes, serde_json::from_value(json!({
            "userName": "Alice",
        })).unwrap());
    }
}