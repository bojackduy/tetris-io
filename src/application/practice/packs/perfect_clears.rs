//! Perfect Clears category forms (PC Endings is procedural in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{PC, TSD_PC};

pub const FORMS: &[Form] = &[
    Form {
        pack: Pack::GraceSystem,
        name: "Grace System · 4x4",
        tip: "pack the 4x4 box",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["######4333", "######4223", "######4221", "######4111"],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::SecondPc,
        name: "2nd PC · 4-Piece",
        tip: "empty the board",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["###4444###", "###3322###", "###1332###", "###1112###"],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::ThirdPc,
        name: "3rd PC · 2-Line",
        tip: "clean 2-line PC",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["##2222####", "####111###", "#####1####"],
            order: "12",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::FourthPc,
        name: "4th PC · Residual",
        tip: "fit all 3 pieces",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["#####333##", "#####223##", "####122###", "####111###"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::FifthPc,
        name: "5th PC · O Base",
        tip: "O base, L-J cap",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["####333###", "####223###", "####221###", "####111###"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::SixthPc,
        name: "6th PC · 4-Row",
        tip: "clear all 4 rows",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["##4444####", "##3332####", "##1322####", "##1112####"],
            order: "1234",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::SeventhPc,
        name: "7th PC · Finish",
        tip: "last bag PC finish",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["#####3333#", "#####22###", "#####221##", "#####111##"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::Dpc,
        name: "DPC · TSD -> PC",
        tip: "TSD then clear all",
        goal: TSD_PC,
        kind: FormKind::Grid {
            rows: &["####2233##", "###111####", "####1#####", "####2233##"],
            order: "123",
        },
        mirror: true,
        rubble: 0,
        queue: QueueOrder::HoldSwap,
    },
    Form {
        pack: Pack::Ilsz,
        name: "ILSZ · 4x4 Box",
        tip: "pack the 4x4 box",
        goal: PC,
        kind: FormKind::Grid {
            rows: &["###4444###", "###3322###", "###3221###", "###3111###"],
            order: "1234",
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
