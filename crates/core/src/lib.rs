mod schema;
pub use schema::{Attribute, Schema, Schemas};
mod resource;
pub use resource::{ResourceType, Meta, Resource};

#[cfg(any(test, feature = "test_utils"))]
pub mod test_utils;