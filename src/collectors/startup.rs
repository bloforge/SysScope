//! Startup entries. Placeholder until the startup collector is written.

use crate::model::{Field, StartupEntry};

pub fn collect() -> Field<Vec<StartupEntry>> {
    Field::unavailable("not collected yet")
}
