//! Installed drivers. Placeholder until the driver collector is written.

use crate::model::{Driver, Field};

pub fn collect() -> Field<Vec<Driver>> {
    Field::unavailable("not collected yet")
}
