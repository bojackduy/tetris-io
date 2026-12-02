//! Mid-Game category forms (Finesse & Situational Finesse are procedural in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{SKIM_TSD, TSD_QUAD};

pub const FORMS: &[Form] = &[
    // ============================================================== Donation
    Form {
        pack: Pack::Donation,
        name: "Donation · S Roof",
        tip: "TSD uncovers Quad",
        goal: TSD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "......11..",
                ".....11.##",
                "###222####",
                "####2#####",
                "####3#####",
                "####3#####",
                "####3#####",
                "####3#####",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    // ============================================================== Skimming
    Form {
        pack: Pack::Skimming,
        name: "Skim · I Clean",
        tip: "skim top, open TSD",
        goal: SKIM_TSD,
        kind: FormKind::Grid {
            rows: &["####......", "####1111##", "###222####", "####2#####"],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::HoldSwap,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::practice::blueprint::verify_forms;

    #[test]
    fn verify() {
        verify_forms(FORMS);
    }
}
