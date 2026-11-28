//! Hardware inspection. Placeholder until the hardware collector is written.

use crate::model::{Field, Hardware};

pub fn collect() -> Hardware {
    Hardware {
        cpu: Field::unavailable("not collected yet"),
        motherboard: Field::unavailable("not collected yet"),
        memory_modules: Field::unavailable("not collected yet"),
        gpus: Field::unavailable("not collected yet"),
        drives: Field::unavailable("not collected yet"),
    }
}
