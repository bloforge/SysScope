//! Stubs for systems other than Windows. Every query reports that it's unsupported, so the
//! program still builds and its portable code can be tested on Linux and macOS.

use super::{QueryError, RegistryRoot};
use std::time::Duration;

pub fn query_rows(_script: &str, _timeout: Duration) -> Result<Vec<serde_json::Value>, QueryError> {
    Err(QueryError::Unsupported)
}

pub fn read_registry_values(
    _root: RegistryRoot,
    _key: &str,
) -> Result<Vec<(String, String)>, QueryError> {
    Err(QueryError::Unsupported)
}
