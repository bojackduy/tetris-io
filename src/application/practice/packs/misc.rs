//! Misc category forms (4-Wide 6-Residuals & Mixed are procedural in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{TSD_PC, TSD_TSD, TSD_TST, TSS_TSD_PC, TST_TST};

pub const FORMS: &[Form] = &[
    Form {
        pack: Pack::Gamushiro,
        name: "Gamushiro · Cap",
        tip: "Z roof, TSD -> TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..11######",
                "...11#####",
                "##3#######",
                "#33#######",
                "#222######",
                "##2#######",
                "##3#######",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::NewDtCannon,
        name: "New DT · Cap",
        tip: "TSD into TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..111#####",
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
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::Sailboat,
        name: "Sailboat · Double",
        tip: "stacked 2x TSD",
        goal: TSD_TSD,
        kind: FormKind::Grid {
            rows: &[
                "........11",
                ".......11#",
                "#####222##",
                "######2###",
                "33........",
                ".33..#####",
                "##444#####",
                "###4######",
            ],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::SdPc,
        name: "SD PC · Full",
        tip: "TSS -> TSD -> PC",
        goal: TSS_TSD_PC,
        kind: FormKind::Grid {
            rows: &["###3333###", "##111#####", "###1#222##", "######2###"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::TtPc,
        name: "TT PC · 2x TST",
        tip: "back-to-back TSTs",
        goal: TST_TST,
        kind: FormKind::Grid {
            rows: &[
                "..########",
                "...#######",
                "##1#######",
                "#11#######",
                "##1#######",
                "##2#######",
                "#22#######",
                "##2#######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::Exact,
    },
    Form {
        pack: Pack::BlackTeaCannon,
        name: "Black Tea · Cap",
        tip: "TSD into TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                ".......111",
                "........#1",
                "#######3##",
                "######33##",
                "#####222##",
                "######2###",
                "#######3##",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::SakanaTsdPc,
        name: "Sakana · TSD -> PC",
        tip: "TSD then clear all",
        goal: TSD_PC,
        kind: FormKind::Grid {
            rows: &["####3333##", "###111####", "####1#####", "####2222##"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::Viper,
        name: "Viper · TSD -> PC",
        tip: "TSD into PC",
        goal: TSD_PC,
        kind: FormKind::Grid {
            rows: &["####2333##", "###111####", "####1#####", "####2223##"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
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
