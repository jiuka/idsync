use idsync_core::{Resource, ResourceType};
use serde::{Deserialize, Serialize, de::DeserializeOwned};


/// idsync connector methods and parameters
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
pub(crate) enum Method<C> {
    #[serde(rename_all = "camelCase")]
    Initialize {
        protocol_version: u64,
        config: C,
    },
    #[serde(rename_all = "camelCase")]
    List {
        resource_type: ResourceType,
    },
    #[serde(rename_all = "camelCase")]
    Create {
        resource: Resource,
    },
    #[serde(rename_all = "camelCase")]
    Update {
        resource: Resource,
    },
    #[serde(rename_all = "camelCase")]
    Delete {
        resource: Resource,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use idsync_core::assert_serde_json_roundtrip;

    type TestMethod = Method<serde_json::Value>;

    #[test]
    fn test_method_initialize_serde() {
        assert_serde_json_roundtrip!(
            r#"{"method":"initialize","params":{"protocolVersion":1,"config":{}}}"#,
            TestMethod::Initialize { protocol_version: 1, config: serde_json::json!({}) }
        );
    }

    #[test]
    fn test_method_list_serde() {
        assert_serde_json_roundtrip!(
            r#"{"method":"list","params":{"resourceType":"User"}}"#,
            TestMethod::List { resource_type: ResourceType::User }
        );
    }

    #[test]
    fn test_method_create_serde() {
        assert_serde_json_roundtrip!(
            r#"{"method":"create","params":{"resource":{"schemas":[], "meta":{"resourceType": "User"}}}}"#,
            TestMethod::Create { resource: Resource::default() }
        );
    }

    #[test]
    fn test_method_update_serde() {
        assert_serde_json_roundtrip!(
            r#"{"method":"update","params":{"resource":{"schemas":[], "meta":{"resourceType": "User"}}}}"#,
            TestMethod::Update { resource: Resource::default() }
        );
    }

    #[test]
    fn test_method_delete_serde() {
        assert_serde_json_roundtrip!(
            r#"{"method":"delete","params":{"resource":{"schemas":[], "meta":{"resourceType": "User"}}}}"#,
            TestMethod::Delete { resource: Resource::default() }
        );
    }
}
