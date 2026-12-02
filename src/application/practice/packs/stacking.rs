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
    Form {
        pack: Pack::TetrisQuads,
        name: "Quads · 6-3 Clean",
        tip: "6-3 well, 2x Quad",
        goal: QUAD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "###222411#",
                "###2##4#11",
                "######4###",
                "######4###",
                "######3###",
                "######3###",
                "######3###",
                "######3###",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::TetrisQuads,
        name: "Quads · 7-2 Clean",
        tip: "7-2 well, 2x Quad",
        goal: QUAD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "####22#411",
                "####22#411",
                "#######4##",
                "#######4##",
                "#######3##",
                "#######3##",
                "#######3##",
                "#######3##",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::TetrisQuads,
        name: "Quads · Overhang",
        tip: "tuck cap, 2x Quad",
        goal: QUAD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "##222####4",
                "###211###4",
                "###11####4",
                "#########4",
                "#########3",
                "#########3",
                "#########3",
                "#########3",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::TetrisQuads,
        name: "Quads · Stepped",
        tip: "level top, 2x Quad",
        goal: QUAD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "###222###4",
                "###112###4",
                "####11###4",
                "#########4",
                "#########3",
                "#########3",
                "#########3",
                "#########3",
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
    Form {
        pack: Pack::LstStacking,
        name: "LST · High Stack",
        tip: "high L+S, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "12...#####",
                "122..#####",
                "112333####",
                "####3#####",
                "###444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::LstStacking,
        name: "LST · Flat L+S",
        tip: "flat S+L, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "222..#####",
                "211333####",
                "11##3#####",
                "###444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::LstStacking,
        name: "LST · J+Z Prep",
        tip: "stack J+Z, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                ".22...####",
                "#122333###",
                "#111#3####",
                "####444###",
                "#####4####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::LstStacking,
        name: "LST · Overhang",
        tip: "build roof, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                ".22.......",
                "1122......",
                "1##333####",
                "1###3#####",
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
    Form {
        pack: Pack::StStacking,
        name: "ST · I Wall",
        tip: "I wall + S, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "12...#####",
                "122333####",
                "1#2#3#####",
                "1##444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::StStacking,
        name: "ST · Diagonal",
        tip: "step 2x S, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                ".2...#####",
                "122333####",
                "112#3#####",
                "#1#444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::StStacking,
        name: "ST · S Roof",
        tip: "S roof, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "......22..",
                "1....22.##",
                "11#333####",
                "#1##3#####",
                "###444####",
                "####4#####",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::StStacking,
        name: "ST · Deep Step",
        tip: "tall ST, 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "2...######",
                "22..######",
                "12333#####",
                "11#3######",
                "#1444#####",
                "###4######",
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
