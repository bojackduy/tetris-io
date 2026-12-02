//! Isolated per-category form registries.
//!
//! Each of the 7 four.lol categories lives in its own file so contributors and
//! subagents can add or expand forms for one category without touching any
//! other file.

pub mod methods;
pub mod mid_game;
pub mod misc;
pub mod openers;
pub mod perfect_clears;
pub mod srs;
pub mod stacking;

use rand::rngs::StdRng;

use super::blueprint::{Form, pick};
use super::{Drill, Goal, Milestone, Pack};

// Shared goal constants used across category files.
pub const TSD: Goal = Goal::TSpin { lines: 2 };
pub const TST: Goal = Goal::TSpin { lines: 3 };
pub const PC: Goal = Goal::PerfectClear;
pub const TSD_TST: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::TSpin(3)]);
pub const TST_TSD: Goal = Goal::Chain(&[Milestone::TSpin(3), Milestone::TSpin(2)]);
pub const TSS_TST: Goal = Goal::Chain(&[Milestone::TSpin(1), Milestone::TSpin(3)]);
pub const TSS_TSD: Goal = Goal::Chain(&[Milestone::TSpin(1), Milestone::TSpin(2)]);
pub const TSD_TSD: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::TSpin(2)]);
pub const TSD_3X: Goal = Goal::Chain(&[
    Milestone::TSpin(2),
    Milestone::TSpin(2),
    Milestone::TSpin(2),
]);
pub const TST_TST: Goal = Goal::Chain(&[Milestone::TSpin(3), Milestone::TSpin(3)]);
pub const TSD_QUAD: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::Quad]);
pub const QUAD_QUAD: Goal = Goal::Chain(&[Milestone::Quad, Milestone::Quad]);
pub const SKIM_TSD: Goal = Goal::Chain(&[Milestone::Clear(1), Milestone::TSpin(2)]);
pub const TSD_PC: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::PerfectClear]);
pub const TSS_TSD_PC: Goal = Goal::Chain(&[
    Milestone::TSpin(1),
    Milestone::TSpin(2),
    Milestone::PerfectClear,
]);

const ALL_TABLES: [&[Form]; 7] = [
    openers::FORMS,
    methods::FORMS,
    mid_game::FORMS,
    stacking::FORMS,
    perfect_clears::FORMS,
    srs::FORMS,
    misc::FORMS,
];

/// Every registered form for `pack`.
pub fn forms_for(pack: Pack) -> Vec<&'static Form> {
    ALL_TABLES
        .iter()
        .flat_map(|table| table.iter())
        .filter(|form| form.pack == pack)
        .collect()
}

/// Number of authored forms registered for `pack` (`0` for procedural/mixed packs).
pub fn form_count(pack: Pack) -> usize {
    ALL_TABLES
        .iter()
        .flat_map(|table| table.iter())
        .filter(|form| form.pack == pack)
        .count()
}

/// Picks and instantiates a form for `pack`.
pub fn for_pack(pack: Pack, rng: &mut StdRng) -> Option<Drill> {
    let forms = forms_for(pack);
    pick(&forms, rng)
}
