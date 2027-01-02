//! JSON-RPC 2.0 messages.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

const VERSION: &str = "2.0";

/// The `jsonrpc` member, inserted on serialization and checked on deserialization.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Version;

impl Serialize for Version {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(VERSION)
    }
}

impl<'de> Deserialize<'de> for Version {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let version = String::deserialize(deserializer)?;
        if version != VERSION {
            return Err(serde::de::Error::custom(format!("unsupported JSON-RPC version '{version}'")));
        }
        Ok(Version)
    }
}

/// A JSON-RPC request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Request {
    pub jsonrpc: Version,
    pub id: u64,
    pub method: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
}

impl Request {
    pub fn new(id: u64, method: impl Into<String>, params: Value) -> Self {
        Self { jsonrpc: Version, id, method: method.into(), params }
    }
}

/// A JSON-RPC response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Response {
    pub jsonrpc: Version,
    pub id: u64,
    #[serde(flatten, with = "ResultJsonRPC")]
    pub result: Result<Value, ResponseError>,
}

impl Response {
    pub fn new(id: u64, result: Result<Value, ResponseError>) -> Self {
        Self { jsonrpc: Version, id, result }
    }
}

/// Serde representation of the `result` and `error` members of a response.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Result<Value, ResponseError>")]
enum ResultJsonRPC {
    #[serde(rename = "result")]
    Ok(Value),
    #[serde(rename = "error")]
    Err(ResponseError),
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseError {
    pub code: i64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// The error codes used by idsync.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub(crate) enum ErrorCode {
    ParseError = -32700,
    InvalidRequest = -32600,
    MethodNotFound = -32601,
    InvalidParams = -32602,
    InternalError = -32603,
    TargetModeNotImplemented = -32000,
}

#[cfg(test)]
mod tests {
    use super::*;
    use idsync_core::assert_serde_json_roundtrip;

    #[test]
    fn test_request_serde() {
        assert_serde_json_roundtrip!(
            r#"{"jsonrpc":"2.0","id":1,"method":"list","params":{"resourceType":"User"}}"#,
            Request::new(1, "list", serde_json::json!({"resourceType": "User"}))
        );
    }

    #[test]
    fn test_request_rejects_wrong_version() {
        let json = r#"{"jsonrpc":"1.0","id":1,"method":"list"}"#;
        assert!(serde_json::from_str::<Request>(json).is_err());
    }

    #[test]
    fn test_response_result_serde() {
        assert_serde_json_roundtrip!(
            r#"{"jsonrpc":"2.0","id":1,"result":[]}"#,
            Response::new(1, Ok(serde_json::json!([])))
        );
        assert_serde_json_roundtrip!(
            r#"{"jsonrpc":"2.0","id":2,"result":null}"#,
            Response::new(2, Ok(Value::Null))
        );
    }

    #[test]
    fn test_response_error_serde() {
        assert_serde_json_roundtrip!(
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#,
            Response::new(1, Err(ResponseError { code: -32601, message: "Method not found".to_string(), data: None }))
        );
    }
}
