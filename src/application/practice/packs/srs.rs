//! SRS category forms (Kicks Overview, T-Spin Basics, and J/L/S/Z/I Kicks are procedural in `drills.rs`).

use super::super::Pack;
use super::super::blueprint::{Form, FormKind, QueueOrder};
use super::{TSD, TST};

pub const FORMS: &[Form] = &[
    Form {
        pack: Pack::TKicks,
        name: "T Kicks · Fin TSD",
        tip: "kick T 2 rows down",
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
    Form {
        pack: Pack::TKicks,
        name: "T Kicks · TST Kick",
        tip: "rotate at mouth",
        goal: TST,
        kind: FormKind::Grid {
            rows: &[
                "#####..###",
                "#####...##",
                "#######1##",
                "######11##",
                "#######1##",
                "#######.##",
            ],
            order: "1",
        },
        mirror: true,
        rubble: 1,
        queue: QueueOrder::Exact,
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
