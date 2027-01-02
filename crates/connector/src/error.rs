use serde::{Deserialize, Serialize};

use crate::wire::{ErrorCode, ResponseError};

/// Error returned by a connector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
pub enum ConnectorError {
    #[error("The Connector does not support target mode.")]
    TargetModeNotImplemented,
    #[error("RPC Error{}", 0)]
    Rpc(ResponseError),
}

impl From<ConnectorError> for ResponseError {
    fn from(error: ConnectorError) -> Self {
        let message = error.to_string();
        match error {
            ConnectorError::TargetModeNotImplemented => ResponseError {
                code: ErrorCode::TargetModeNotImplemented as i64,
                message,
                data: None,
            },
            ConnectorError::Rpc(error) => error,
        }
    }
}

impl From<ResponseError> for ConnectorError {
    fn from(error: ResponseError) -> Self {
        if error.code == ErrorCode::TargetModeNotImplemented as i64 {
            ConnectorError::TargetModeNotImplemented
        } else {
            ConnectorError::Rpc(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_connector_error_deserialisation() {
        let resp: ResponseError = serde_json::from_str(
            r#"{"code":-32000,"message":"The Connector does not support target mode."}"#
        ).unwrap();

        let err: ConnectorError = resp.into();

        assert_eq!(err, ConnectorError::TargetModeNotImplemented);
    }

    #[test]
    fn test_connector_error_serialisation() {
        let resp: ResponseError = ConnectorError::TargetModeNotImplemented.into();

        let wire = serde_json::to_string(&resp).unwrap();

        assert_eq!(wire, r#"{"code":-32000,"message":"The Connector does not support target mode."}"#);
    }
}
