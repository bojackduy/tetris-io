//! Stacking category forms (4-Wide is procedural in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{QUAD_QUAD, TSD_TSD};

pub const FORMS: &[Form] = &[
    // ======================================================== Tetris (Quads)
    Form {
        pack: Pack::TetrisQuads,
        name: "Quads · 9-0 Clean",
        tip: "fill flat, 2x Quad",
        goal: QUAD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "#####2224#",
                "#####2114#",
                "######114#",
                "########4#",
                "########3#",
                "########3#",
                "########3#",
                "########3#",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    // ========================================================== LST Stacking
    Form {
        pack: Pack::LstStacking,
        name: "LST · Loop",
        tip: "stack L+S, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "12...#####",
                "122333####",
                "112#3#####",
                "###444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    // =========================================================== ST Stacking
    Form {
        pack: Pack::StStacking,
        name: "ST · Staircase",
        tip: "prop S, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "2...######",
                "22333#####",
                "12#3######",
                "11444#####",
                "#1#4######",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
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
