//! Storage inspection. Placeholder until the storage collector is written.

use crate::model::{Field, Storage};

pub fn collect() -> Storage {
    Storage {
        volumes: Field::unavailable("not collected yet"),
        drive_health: Field::unavailable("not collected yet"),
    }
}
