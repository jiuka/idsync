use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::Schemas;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connector {
    /// The connector name.
    pub name: String,
    /// The connector version.
    pub version: String,
    /// The type of the connector.
    pub connector_type: ConnectorType,
    pub resource_types: HashMap<String, (String, Vec<String>)>,
    pub schemas: Schemas,
}

/// ConnectorType indicating whether it can be used as a source or target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConnectorType {
    /// The connector can only be used as a source.
    SourceOnly,
    /// The connector can only be used as a source and target.
    SourceTarget,
}
