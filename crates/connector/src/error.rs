/// Error returned by a connector.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConnectorError {
    #[error("The Connector does not support target mode.")]
    TargetModeNotImplemented,
}