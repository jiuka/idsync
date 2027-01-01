mod schema;
pub use schema::{Attribute, Schema, Schemas};
mod resource;
pub use resource::{ResourceType, Meta, Resource};

#[cfg(test)]
mod test_utils;