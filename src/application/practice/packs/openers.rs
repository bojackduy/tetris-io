//! Openers category forms.

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{PC, TSD, TSD_TST, TSS_TSD, TSS_TST, TST_TSD};

pub const FORMS: &[Form] = &[
    // =================================================================== TKI
    Form {
        pack: Pack::Tki,
        name: "TKI · Standard",
        tip: "1-bag from empty",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &[".....566..", "4....5566.", "4447775233", "1111722233"],
            order: "1234567",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::BagShuffle,
    },
    Form {
        pack: Pack::Tki,
        name: "TKI · Castle Top",
        tip: "I base, Z roof",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &[".......6..", "2..55.4666", "2777554433", "2271111433"],
            order: "1234567",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::BagShuffle,
    },
    // ============================================================= DT Cannon
    Form {
        pack: Pack::DtCannonOpener,
        name: "DT · Full 2-Bag A",
        tip: "empty -> TSD->TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..cc.a....",
                "...cca....",
                "77ebba6688",
                "7eebba3668",
                "7ddd993458",
                "22d9933455",
                "22e1111445",
            ],
            order: "123456789abcde",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::BagShuffle,
    },
    Form {
        pack: Pack::DtCannonOpener,
        name: "DT · Full 2-Bag B",
        tip: "empty -> TSD->TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..bb..7...",
                "...bc.7...",
                "33ebcc7999",
                "3eeaac7459",
                "3dddaa6455",
                "22d8866445",
                "22e8861111",
            ],
            order: "123456789abcde",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::BagShuffle,
    },
    Form {
        pack: Pack::DtCannonOpener,
        name: "DT · Bag 2 Finish",
        tip: "left wall + fire",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                "..########",
                "...#######",
                "113#######",
                "133#######",
                "1222######",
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
        pack: Pack::DtCannonOpener,
        name: "DT · Cap & Fire",
        tip: "roof, TSD -> TST",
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
    // ================================================== Perfect Clear Opener
    Form {
        pack: Pack::PerfectClearOpener,
        name: "PCO · 4x4 Box A",
        tip: "pack all 4 cleanly",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["###4333###", "###4223###", "###4211###", "###4211###"],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::PerfectClearOpener,
        name: "PCO · 4x4 Box B",
        tip: "fill the 4-row box",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["###4444###", "###3322###", "###3221###", "###3111###"],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    // ============================================================= Hachispin
    Form {
        pack: Pack::Hachispin,
        name: "Hachispin · Cap",
        tip: "TSS uncovers TST",
        goal: TSS_TST,
        kind: FormKind::Grid {
            rows: &[
                ".....11...",
                "....11####",
                "##222#####",
                "..#2######",
                "...#######",
                "##3#######",
                "#33#######",
                "##3#######",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    // =================================================================== MKO
    Form {
        pack: Pack::Mko,
        name: "MKO · Overhang",
        tip: "Z roof, then TSD",
        goal: TSD,
        kind: FormKind::Grid {
            rows: &[
                ".....1....",
                "#...11#..#",
                "##..1##..#",
                "##222#####",
                "###2######",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    // ================================================================ C-Spin
    Form {
        pack: Pack::CSpin,
        name: "C-Spin · Overhang",
        tip: "cap it, TST -> TSD",
        goal: TST_TSD,
        kind: FormKind::Grid {
            rows: &[
                ".1........",
                "#111..####",
                "###333####",
                "###2######",
                "###22#####",
                "###2######",
                "####3#####",
            ],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    // ============================================================= BT Cannon
    Form {
        pack: Pack::BtCannon,
        name: "BT Cannon · Core",
        tip: "shifted TSD -> TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                ".......###",
                "........##",
                "#######2##",
                "######22##",
                "#####111##",
                "######1###",
                "#######2##",
            ],
            order: "12",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::Exact,
    },
    // ======================================================= Mr. T-Spin's STD
    Form {
        pack: Pack::MrTSpinStd,
        name: "STD · Cap & Fire",
        tip: "TSS into TSD",
        goal: TSS_TSD,
        kind: FormKind::Grid {
            rows: &["##....1111", "####222###", "#333#2####", "##3#######"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    // ============================================================= Albatross
    Form {
        pack: Pack::Albatross,
        name: "Albatross · Cap",
        tip: "Z roof, TSD -> TST",
        goal: TSD_TST,
        kind: FormKind::Grid {
            rows: &[
                ".......11#",
                "........11",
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
