use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    /// The schemas of the resource.
    pub schemas: Vec<String>,
    /// Assigned by the service provider, `None` before creation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Identifier assigned by the provisioning client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
    /// All attributes without a field of their own.
    #[serde(flatten)]
    pub attributes: Map<String, Value>,
}

/// The metadata of a resource which is relevant for the sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub resource_type: ResourceType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_modified: Option<DateTime<Utc>>,
    /// Opaque value which changes with every modification of the resource.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Resource type
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ResourceType {
    User,
    Group,
    #[serde(untagged)]
    Custom(String),
}

impl From<&str> for ResourceType {
    fn from(s: &str) -> Self {
        match s {
            "User" => ResourceType::User,
            "Group" => ResourceType::Group,
            _ => ResourceType::Custom(s.to_string()),
        }
    }
}

impl  std::fmt::Display for ResourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResourceType::User => write!(f, "User"),
            ResourceType::Group => write!(f, "Group"),
            ResourceType::Custom(s) => s.fmt(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;
    use serde_json::json;
    use crate::assert_serde_json_roundtrip;
    
    #[test]
    fn test_resource_user() {
        assert_serde_json_roundtrip!(
            r#"{
                "schemas": ["urn:ietf:params:scim:schemas:core:2.0:User"],
                "id": "1",
                "externalId": "alice@example.com",
                "meta": {
                    "resourceType": "User",
                    "lastModified": "2026-12-28T10:00:00Z",
                    "version": "2"
                },
                "userName": "alice",
                "active": true
            }"#,
            Resource {
                schemas: vec!["urn:ietf:params:scim:schemas:core:2.0:User".to_string()],
                id: Some("1".to_string()),
                external_id: Some("alice@example.com".to_string()),
                meta: Some(Meta {
                    resource_type: ResourceType::User,
                    last_modified: Some(Utc.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap()),
                    version: Some("2".to_string()),
                }),
                attributes: serde_json::from_value(json!({
                    "active": true,
                    "userName": "alice",
                })).unwrap(),
            }
        );
    }

    #[test]
    fn test_resource_group() {
        assert_serde_json_roundtrip!(
            r#"{
                "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
                "id": "2",
                "meta": {
                    "resourceType": "Group",
                    "lastModified": "2026-12-28T10:00:00Z",
                    "version": "2"
                },
                "displayName": "admins",
                "members": [{"value": "1"}]
            }"#,
            Resource {
                schemas: vec!["urn:ietf:params:scim:schemas:core:2.0:Group".to_string()],
                id: Some("2".to_string()),
                external_id: None,
                meta: Some(Meta {
                    resource_type: ResourceType::Group,
                    last_modified: Some(Utc.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap()),
                    version: Some("2".to_string()),
                }),
                attributes: serde_json::from_value(json!({
                    "displayName": "admins",
                    "members": [{"value": "1"}],
                })).unwrap(),
            }
        );
    }

    #[test]
    fn test_resource_custom() {
        assert_serde_json_roundtrip!(
            r#"{
                "schemas": ["urn:test:Test"],
                "id": "3",
                "meta": {
                    "resourceType": "Test",
                    "lastModified": "2026-12-28T10:00:00Z",
                    "version": "3"
                },
                "type": "UnitTest"
            }"#,
            Resource {
                schemas: vec!["urn:test:Test".to_string()],
                id: Some("3".to_string()),
                external_id: None,
                meta: Some(Meta {
                    resource_type: ResourceType::Custom("Test".to_string()),
                    last_modified: Some(Utc.with_ymd_and_hms(2026, 12, 28, 10, 0, 0).unwrap()),
                    version: Some("3".to_string()),
                }),
                attributes: serde_json::from_value(json!({
                    "type": "UnitTest",
                })).unwrap(),
            }
        );
    }

    #[test]
    fn test_resource_deserialize_rfc7643() {
        // Example from RFC 7643, section 8
        serde_json::from_str::<Resource>(include_str!("../testdata/rfc7643/minimal_user.json")).unwrap();
        serde_json::from_str::<Resource>(include_str!("../testdata/rfc7643/full_user.json")).unwrap();
        serde_json::from_str::<Resource>(include_str!("../testdata/rfc7643/enterprise_user_extension.json")).unwrap();
        serde_json::from_str::<Resource>(include_str!("../testdata/rfc7643/group.json")).unwrap();
    }

    #[test]
    fn test_meta_serde() {
        assert_serde_json_roundtrip!(
            r#"{"resourceType":"User","lastModified":"2027-01-01T16:29:00Z","version":"Test1"}"#,
            Meta {
                resource_type: ResourceType::User,
                last_modified: Some(Utc.with_ymd_and_hms(2027, 1, 1, 16, 29, 0).unwrap()),
                version: Some(String::from("Test1")),
            }
        );
    }

    #[test]
    fn test_resource_type_serde() {
        assert_serde_json_roundtrip!(r#""User""#, ResourceType::User);
        assert_serde_json_roundtrip!(r#""Group""#, ResourceType::Group);
        assert_serde_json_roundtrip!(r#""Test""#, ResourceType::from("Test"));
    }

    #[test]
    fn test_resource_type_from_str() {
        assert_eq!(ResourceType::from("User"), ResourceType::User);
        assert_eq!(ResourceType::from("Group"), ResourceType::Group);
        assert_eq!(ResourceType::from("Test"), ResourceType::Custom("Test".into()));
    }

    #[test]
    fn test_resource_type_display() {
        assert_eq!(format!("{}", ResourceType::User), "User");
        assert_eq!(format!("{}", ResourceType::Group), "Group");
        assert_eq!(format!("{}", ResourceType::Custom("Test".into())), "Test");
    }   
}
