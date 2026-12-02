//! Methods category forms (procedural TSD & TST live in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{TSD, TSD_3X, TSD_QUAD, TSD_TSD, TSD_TST, TSS_TSD, TST_TSD};

pub const FORMS: &[Form] = &[
    // ========================================================= Triple Double
    Form {
        pack: Pack::TripleDouble,
        name: "Triple Double",
        tip: "TST uncovers TSD",
        goal: TST_TSD,
        kind: FormKind::Grid {
            rows: &[
                "####..####",
                "###222####",
                "###1######",
                "###11#####",
                "###1######",
                "####2#####",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // ==================================================== DT Cannon (Mid-game)
    Form {
        pack: Pack::DtCannonMid,
        name: "DT Mid · Ready",
        tip: "TSD then TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..########",
                "...#######",
                "##2#######",
                "#22#######",
                "#111######",
                "##1#######",
                "##2#######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    Form {
        pack: Pack::DtCannonMid,
        name: "DT Mid · Build Cap",
        tip: "place roof, fire",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..111.....",
                "....1#####",
                "##3#######",
                "#33#######",
                "#222######",
                "##2#######",
                "##3#######",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::DtCannonMid,
        name: "DT Mid · Center",
        tip: "shifted DT stack",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "##..######",
                "##...#####",
                "####2#####",
                "###22#####",
                "###111####",
                "####1#####",
                "####2#####",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // =============================================================== Fractal
    Form {
        pack: Pack::Fractal,
        name: "Fractal · Core",
        tip: "two stacked TSDs",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "###.......",
                "##111#####",
                "###1######",
                "##222#####",
                "###2######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // ======================================================== Imperial Cross
    Form {
        pack: Pack::ImperialCross,
        name: "Imperial Cross",
        tip: "spin twice in turn",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "####..####",
                "###222####",
                "###1######",
                "##112#####",
                "###1######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // =============================================================== Parapet
    Form {
        pack: Pack::Parapet,
        name: "Parapet · Bridge",
        tip: "TSD -> Quad",
        goal: TSD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "....11..2.",
                "###113332#",
                "######322#",
                "#######4##",
                "#######4##",
                "#######4##",
                "#######4##",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::HoldSwap,
    },
    // ================================================================ Kaidan
    Form {
        pack: Pack::Kaidan,
        name: "Kaidan · Z Prop",
        tip: "prop Z, spin TSD",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &["#####..11.", "#####22211", "######2###"],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::HoldSwap,
    },
    // ============================================================= STMB Cave
    Form {
        pack: Pack::StmbCave,
        name: "STMB Cave · Core",
        tip: "float roof, TSD",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &[
                "........2.",
                "........22",
                "####113332",
                "#####113##",
                "#####...##",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::HoldSwap,
    },
    // ================================================================== STSD
    Form {
        pack: Pack::Stsd,
        name: "STSD · Core",
        tip: "two TSDs, one well",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "..########",
                "222#######",
                "##1#######",
                "#11#######",
                "#21#######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // ======================================================== Shachiku Train
    Form {
        pack: Pack::ShachikuTrain,
        name: "Shachiku Train",
        tip: "3 TSDs in a row",
        goal: TSD_3X,
        kind: FormKind::Grid {
            rows: &[
                "###.......",
                "##111#####",
                "###1######",
                "##222#####",
                "###2######",
                "##333#####",
                "###3######",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::Exact,
    },
    // ======================================================== Polymer T-Spins
    Form {
        pack: Pack::PolymerTSpins,
        name: "Polymer · Fin TSD",
        tip: "kick 2 rows down",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &[
                "#####..###",
                "#####...##",
                ".######1##",
                "######11##",
                "#######1##",
            ],
            order: "1",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // ========================================================== Yoshihiro SD
    Form {
        pack: Pack::YoshihiroSd,
        name: "Yoshihiro SD",
        tip: "TSS into TSD",
        goal: TSS_TSD,
        kind: FormKind::Grid {
            rows: &["####....##", "######111#", "###222#1##", "####2#####"],
            order: "12",
        },
        mirror: true,
        rubble: 2,
        queue: QueueOrder::Exact,
    },
    // ============================================================ Anchor Set
    Form {
        pack: Pack::AnchorSet,
        name: "Anchor Set · J",
        tip: "overhang TSD->Quad",
        goal: TSD_QUAD,
        kind: FormKind::Grid {
            rows: &[
                "1.........",
                "111..#####",
                "##222#####",
                "###2######",
                "###3######",
                "###3######",
                "###3######",
                "###3######",
            ],
            order: "123",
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
