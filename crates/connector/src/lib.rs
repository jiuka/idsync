use async_trait::async_trait;
pub use idsync_core::{Resource, ResourceType, Schemas};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub use crate::error::ConnectorError;

mod error;
mod wire;
mod protocol;

/// Information a connector reports about itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorInfo {
    /// The connector name.
    pub name: String,
    /// The connector version.
    pub version: String,
    /// The type of the connector.
    pub connector_type: ConnectorType,
    /// The supported resource types and their schemas.
    pub schemas: Schemas,
}

/// ConnectorType indicating whether it can be used as a source or target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectorType {
    /// The connector can only be used as a source.
    SourceOnly,
    /// The connector can be used as a source and target.
    SourceTarget,
}

/// Interface implemented by every connector.
#[async_trait]
pub trait Connector: Send {
    type Config: DeserializeOwned;

    /// Returns the information about the connector.
    async fn initialize(&mut self, config: Self::Config) -> Result<ConnectorInfo, ConnectorError>;

    /// List all resources of the given type.
    async fn list(&mut self, resource_type: ResourceType) -> Result<Vec<Resource>, ConnectorError>;

    /// Creates a resource and returns the new ressource with its id.
    async fn create(&mut self, _resource: Resource) -> Result<Resource, ConnectorError> {
        return Err(ConnectorError::TargetModeNotImplemented);
    }

    /// Updates a resource and returns the updated ressource.
    async fn update(&mut self, _resource: Resource) -> Result<Resource, ConnectorError> {
        return Err(ConnectorError::TargetModeNotImplemented);
    }

    /// UpdDeletesates a resource.
    async fn delete(&mut self, _resource: Resource) -> Result<(), ConnectorError> {
        return Err(ConnectorError::TargetModeNotImplemented);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idsync_core::assert_serde_json_roundtrip;

    #[test]
    fn test_connector_info_serde() {
        assert_serde_json_roundtrip!(
            r#"{
                "name": "test",
                "version": "1.0.0",
                "connectorType": "sourceOnly",
                "schemas": {"resourceTypes": {}, "schemas": {}}
            }"#,
            ConnectorInfo {
                name: "test".to_string(),
                version: "1.0.0".to_string(),
                connector_type: ConnectorType::SourceOnly,
                schemas: Schemas::new()
            }
        );
    }
}