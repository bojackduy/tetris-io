//! Blueprints for named modern Tetris openers, methods, stacking patterns,
//! perfect clear shapes and deep T-kicks.
//!
//! Each blueprint is verified by `tests/practice.rs` through the real SRS
//! rules (both unmirrored and mirrored). At runtime, eligible blueprints are
//! randomly mirrored, shifted onto rubble rows, or given a hold swap so the
//! same technique stays fresh.

use rand::RngExt;
use rand::rngs::StdRng;

use crate::domain::board::{BOARD_HEIGHT, BOARD_WIDTH, Board};
use crate::domain::piece::{Piece, PieceType, Rotation};
use crate::domain::reach::{play, routes};
use crate::domain::state::GameState;

use super::{Drill, Goal, Milestone, Pack, same_cells};

const WIDTH: i32 = BOARD_WIDTH as i32;
const FLOOR: i32 = BOARD_HEIGHT as i32 - 1;

/// One blueprint step: `(kind, rotation, left_x, bottom_row_above_floor)` in
/// the board as it stands when that piece is placed.
pub type Step = (PieceType, u8, i32, i32);

#[derive(Debug, Clone, Copy)]
pub struct Blueprint {
    pub pack: Pack,
    /// Starting stack from top to bottom (`'#'` filled, `'.'` empty).
    pub rows: &'static [&'static str],
    pub steps: &'static [Step],
    pub goal: Goal,
    pub note: [&'static str; 2],
    /// Safe to mirror horizontally (S↔Z, J↔L).
    pub mirror: bool,
    /// Max random rubble rows to add underneath (0 for PCs and empty-board openers).
    pub rubble: u8,
    /// Safe to swap two adjacent pieces in the queue so Hold is needed.
    pub swap_hold: bool,
}

const TSD: Goal = Goal::TSpin { lines: 2 };
const TST: Goal = Goal::TSpin { lines: 3 };
const PC: Goal = Goal::PerfectClear;
const TSD_TST: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::TSpin(3)]);
const TST_TSD: Goal = Goal::Chain(&[Milestone::TSpin(3), Milestone::TSpin(2)]);
const TSS_TST: Goal = Goal::Chain(&[Milestone::TSpin(1), Milestone::TSpin(3)]);
const TSS_TSD: Goal = Goal::Chain(&[Milestone::TSpin(1), Milestone::TSpin(2)]);
const TSD_TSD: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::TSpin(2)]);
const TSD_3X: Goal = Goal::Chain(&[
    Milestone::TSpin(2),
    Milestone::TSpin(2),
    Milestone::TSpin(2),
]);
const TST_TST: Goal = Goal::Chain(&[Milestone::TSpin(3), Milestone::TSpin(3)]);
const TSD_QUAD: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::Quad]);
const QUAD_QUAD: Goal = Goal::Chain(&[Milestone::Quad, Milestone::Quad]);
const SKIM_TSD: Goal = Goal::Chain(&[Milestone::Clear(1), Milestone::TSpin(2)]);
const TSD_PC: Goal = Goal::Chain(&[Milestone::TSpin(2), Milestone::PerfectClear]);
const TSS_TSD_PC: Goal = Goal::Chain(&[
    Milestone::TSpin(1),
    Milestone::TSpin(2),
    Milestone::PerfectClear,
]);

use PieceType::{I, J, L, O, S, T, Z};

pub const BLUEPRINTS: &[Blueprint] = &[
    Blueprint {
        pack: Pack::Tki,
        rows: &[],
        steps: &[
            (I, 0, 0, 0),
            (L, 0, 5, 0),
            (O, 0, 8, 0),
            (J, 0, 0, 1),
            (S, 1, 5, 1),
            (Z, 0, 6, 2),
            (T, 2, 3, 0),
        ],
        goal: TSD,
        note: ["TKI 1-bag opener:", "build then spin"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Tki,
        rows: &[],
        steps: &[
            (I, 0, 3, 0),
            (L, 1, 0, 0),
            (O, 0, 8, 0),
            (S, 1, 6, 0),
            (Z, 0, 3, 1),
            (J, 0, 7, 2),
            (T, 2, 1, 0),
        ],
        goal: TSD,
        note: ["TKI flat-top:", "I base, Z roof"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::DtCannonOpener,
        rows: &[
            "..########",
            "...#######",
            "...#######",
            "...#######",
            "....######",
            "##.#######",
            "##.#######",
        ],
        steps: &[(J, 1, 0, 2), (T, 2, 1, 1), (T, 3, 1, 0)],
        goal: TSD_TST,
        note: ["DT Cannon opener:", "cap it, TSD -> TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::PerfectClearOpener,
        rows: &["###....###", "###....###", "###....###", "###....###"],
        steps: &[(O, 0, 5, 0), (J, 1, 4, 0), (J, 2, 4, 2), (I, 1, 3, 0)],
        goal: PC,
        note: ["PC Opener 4x4:", "pack all 4 cleanly"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::PerfectClearOpener,
        rows: &["###....###", "###....###", "###....###", "###....###"],
        steps: &[(L, 0, 4, 0), (S, 0, 4, 1), (J, 1, 3, 0), (I, 0, 3, 0)],
        goal: PC,
        note: ["PC Opener box:", "fill the 4-row box"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Hachispin,
        rows: &[
            "......####",
            "##...#####",
            "..#.######",
            "...#######",
            "##.#######",
            "#..#######",
            "##.#######",
        ],
        steps: &[(S, 0, 4, 6), (T, 2, 2, 4), (T, 3, 1, 0)],
        goal: TSS_TST,
        note: ["Hachispin:", "TSS uncovers TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Mko,
        rows: &["#.....#..#", "##...##..#", "##...#####", "###.######"],
        steps: &[(Z, 1, 4, 2), (T, 2, 2, 0)],
        goal: TSD,
        note: ["MKO 1-bag opener:", "J-L floor, spin T"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::CSpin,
        rows: &[
            "#.....####",
            "###...####",
            "###.######",
            "###..#####",
            "###.######",
            "####.#####",
        ],
        steps: &[(J, 0, 1, 5), (T, 1, 3, 1), (T, 2, 3, 0)],
        goal: TST_TSD,
        note: ["Opening C-Spin:", "cap it, TST -> TSD"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::BtCannon,
        rows: &[
            ".......###",
            "........##",
            "#######.##",
            "######..##",
            "#####...##",
            "######.###",
            "#######.##",
        ],
        steps: &[(T, 2, 5, 1), (T, 3, 6, 0)],
        goal: TSD_TST,
        note: ["BT Cannon:", "shifted TSD -> TST"],
        mirror: true,
        rubble: 0,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::MrTSpinStd,
        rows: &["##........", "####...###", "#...#.####", "##.#######"],
        steps: &[(I, 0, 6, 3), (T, 2, 4, 1), (T, 2, 1, 0)],
        goal: TSS_TSD,
        note: ["Mr. T-Spin STD:", "cap, TSS -> TSD"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Albatross,
        rows: &[
            ".........#",
            "..........",
            "#######.##",
            "######..##",
            "#####...##",
            "######.###",
            "#######.##",
        ],
        steps: &[(Z, 0, 7, 5), (T, 2, 5, 1), (T, 3, 6, 0)],
        goal: TSD_TST,
        note: ["Albatross opener:", "cap it, TSD -> TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::TripleDouble,
        rows: &[
            "####..####",
            "###...####",
            "###.######",
            "###..#####",
            "###.######",
            "####.#####",
        ],
        steps: &[(T, 1, 3, 1), (T, 2, 3, 0)],
        goal: TST_TSD,
        note: ["Triple Double:", "TST uncovers TSD"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::DtCannonMid,
        rows: &[
            "..########",
            "...#######",
            "##.#######",
            "#..#######",
            "#...######",
            "##.#######",
            "##.#######",
        ],
        steps: &[(T, 2, 1, 1), (T, 3, 1, 0)],
        goal: TSD_TST,
        note: ["Mid-game DT:", "TSD then TST"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::Fractal,
        rows: &[
            "###.......",
            "##...#####",
            "###.######",
            "##...#####",
            "###.######",
        ],
        steps: &[(T, 2, 2, 2), (T, 2, 2, 0)],
        goal: TSD_TSD,
        note: ["Fractal:", "two stacked TSDs"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::ImperialCross,
        rows: &[
            "####..####",
            "###...####",
            "###.######",
            "##...#####",
            "###.######",
        ],
        steps: &[(T, 3, 2, 0), (T, 2, 3, 0)],
        goal: TSD_TSD,
        note: ["Imperial Cross:", "spin twice in turn"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::Parapet,
        rows: &[
            "###......#",
            "######...#",
            "#######.##",
            "#######.##",
            "#######.##",
            "#######.##",
        ],
        steps: &[(S, 0, 3, 5), (J, 3, 7, 4), (T, 2, 5, 4), (I, 1, 7, 0)],
        goal: TSD_QUAD,
        note: ["Parapet donation:", "TSD -> Quad"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Kaidan,
        rows: &["#####.....", "#####.....", "######.###"],
        steps: &[(Z, 0, 7, 1), (T, 2, 5, 0)],
        goal: TSD,
        note: ["Kaidan staircase:", "prop Z, cap, spin"],
        mirror: true,
        rubble: 2,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::StmbCave,
        rows: &["####......", "#####...##", "#####...##"],
        steps: &[(Z, 0, 4, 1), (S, 1, 8, 2), (T, 2, 6, 1)],
        goal: TSD,
        note: ["STMB Cave:", "float overhang, TSD"],
        mirror: true,
        rubble: 2,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Stsd,
        rows: &[
            "..########",
            "...#######",
            "##.#######",
            "#..#######",
            "#..#######",
        ],
        steps: &[(T, 3, 1, 0), (T, 2, 0, 0)],
        goal: TSD_TSD,
        note: ["STSD:", "two TSDs in one well"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::ShachikuTrain,
        rows: &[
            "###.......",
            "##...#####",
            "###.######",
            "##...#####",
            "###.######",
            "##...#####",
            "###.######",
        ],
        steps: &[(T, 2, 2, 4), (T, 2, 2, 2), (T, 2, 2, 0)],
        goal: TSD_3X,
        note: ["Shachiku Train:", "3 TSDs in a row"],
        mirror: true,
        rubble: 1,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::PolymerTSpins,
        rows: &[
            "#####..###",
            "#####...##",
            ".######.##",
            "######..##",
            "#######.##",
        ],
        steps: &[(T, 3, 6, 0)],
        goal: TSD,
        note: ["Fin / Iso kick:", "turn into the drop"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::YoshihiroSd,
        rows: &["####....##", "######...#", "###...#.##", "####.#####"],
        steps: &[(T, 2, 6, 1), (T, 2, 3, 0)],
        goal: TSS_TSD,
        note: ["Yoshihiro SD:", "vertical TSS -> TSD"],
        mirror: true,
        rubble: 2,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::AnchorSet,
        rows: &[
            ".....#####",
            "##...#####",
            "###.######",
            "###.######",
            "###.######",
            "###.######",
            "###.######",
        ],
        steps: &[(J, 0, 0, 6), (T, 2, 2, 4), (I, 1, 3, 0)],
        goal: TSD_QUAD,
        note: ["Anchor Set:", "J overhang, TSD->Quad"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Donation,
        rows: &[
            "........##",
            "###...####",
            "####.#####",
            "####.#####",
            "####.#####",
            "####.#####",
            "####.#####",
        ],
        steps: &[(S, 0, 5, 6), (T, 2, 3, 4), (I, 1, 4, 0)],
        goal: TSD_QUAD,
        note: ["Donation:", "TSD uncovers Quad"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Skimming,
        rows: &["####......", "####....##", "###...####", "####.#####"],
        steps: &[(I, 0, 4, 2), (T, 2, 3, 0)],
        goal: SKIM_TSD,
        note: ["Skimming:", "skim top, uncover TSD"],
        mirror: true,
        rubble: 2,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::TetrisQuads,
        rows: &[
            "#####....#",
            "#####....#",
            "######...#",
            "########.#",
            "########.#",
            "########.#",
            "########.#",
            "########.#",
        ],
        steps: &[(O, 0, 6, 5), (L, 2, 5, 6), (I, 1, 8, 0), (I, 1, 8, 0)],
        goal: QUAD_QUAD,
        note: ["Clean well:", "fill flat, 2x Quad"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::LstStacking,
        rows: &[
            ".....#####",
            "......####",
            "...#.#####",
            "###...####",
            "####.#####",
        ],
        steps: &[(L, 1, 0, 2), (S, 1, 1, 2), (T, 2, 3, 2), (T, 2, 3, 0)],
        goal: TSD_TSD,
        note: ["LST loop:", "stack L+S, 2x TSD"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::StStacking,
        rows: &[
            "....######",
            ".....#####",
            "..#.######",
            ".....#####",
            "#.#.######",
        ],
        steps: &[(S, 1, 0, 0), (S, 1, 0, 2), (T, 2, 2, 2), (T, 2, 2, 0)],
        goal: TSD_TSD,
        note: ["ST staircase:", "prop S, fire 2x TSD"],
        mirror: true,
        rubble: 1,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::GraceSystem,
        rows: &["######....", "######....", "######....", "######...."],
        steps: &[(L, 0, 7, 0), (O, 0, 7, 1), (J, 2, 7, 2), (I, 1, 6, 0)],
        goal: PC,
        note: ["Grace System:", "pack the 4x4 box"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::SecondPc,
        rows: &["###....###", "###....###", "###....###", "###....###"],
        steps: &[(J, 0, 3, 0), (L, 3, 5, 0), (Z, 0, 3, 0), (I, 0, 3, 0)],
        goal: PC,
        note: ["2nd PC pattern:", "4 pieces, empty board"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::ThirdPc,
        rows: &["##....####", "####...###", "#####.####"],
        steps: &[(T, 2, 4, 0), (I, 0, 2, 0)],
        goal: PC,
        note: ["3rd PC finish:", "2-line clean PC"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::FourthPc,
        rows: &["#####...##", "#####...##", "####...###", "####...###"],
        steps: &[(J, 0, 4, 0), (O, 0, 5, 0), (J, 2, 5, 0)],
        goal: PC,
        note: ["4th PC pattern:", "fit all 3 pieces"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::FifthPc,
        rows: &["####...###", "####...###", "####...###", "####...###"],
        steps: &[(L, 0, 4, 0), (O, 0, 4, 0), (J, 2, 4, 0)],
        goal: PC,
        note: ["5th PC pattern:", "O base, L-J cap"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::SixthPc,
        rows: &["##....####", "##....####", "##....####", "##....####"],
        steps: &[(J, 0, 2, 0), (T, 3, 4, 0), (T, 2, 2, 0), (I, 0, 2, 0)],
        goal: PC,
        note: ["6th PC pattern:", "clear all 4 rows"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::SeventhPc,
        rows: &["#####....#", "#####..###", "#####...##", "#####...##"],
        steps: &[(L, 0, 5, 0), (O, 0, 5, 0), (I, 0, 5, 0)],
        goal: PC,
        note: ["7th PC pattern:", "last bag PC finish"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Dpc,
        rows: &["####....##", "###...####", "####.#####", "####....##"],
        steps: &[(T, 2, 3, 1), (O, 0, 4, 0), (O, 0, 6, 0)],
        goal: TSD_PC,
        note: ["DPC:", "TSD then empty board"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Ilsz,
        rows: &["###....###", "###....###", "###....###", "###....###"],
        steps: &[(L, 0, 4, 0), (S, 0, 4, 1), (J, 1, 3, 0), (I, 0, 3, 0)],
        goal: PC,
        note: ["ILSZ 4x4 PC:", "pack I, L, S, Z"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::TKicks,
        rows: &[
            "#####..###",
            "#####...##",
            ".######.##",
            "######..##",
            "#######.##",
        ],
        steps: &[(T, 3, 6, 0)],
        goal: TSD,
        note: ["Fin T-Kick:", "kick T 2 rows down"],
        mirror: true,
        rubble: 2,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::TKicks,
        rows: &[
            "#####..###",
            "#####...##",
            "#######.##",
            "######..##",
            "#######.##",
            "#######.##",
        ],
        steps: &[(T, 3, 6, 1)],
        goal: TST,
        note: ["TST Kick:", "rotate at the mouth"],
        mirror: true,
        rubble: 1,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::Gamushiro,
        rows: &[
            "....######",
            ".....#####",
            "##.#######",
            "#..#######",
            "#...######",
            "##.#######",
            "##.#######",
        ],
        steps: &[(Z, 0, 2, 5), (T, 2, 1, 1), (T, 3, 1, 0)],
        goal: TSD_TST,
        note: ["Gamushiro:", "cap Z, TSD -> TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::NewDtCannon,
        rows: &[
            ".....#####",
            ".....#####",
            "##.#######",
            "#..#######",
            "#...######",
            "##.#######",
            "##.#######",
        ],
        steps: &[(J, 2, 2, 5), (T, 2, 1, 1), (T, 3, 1, 0)],
        goal: TSD_TST,
        note: ["New DT Cannon:", "TSD into TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Sailboat,
        rows: &[
            ".........#",
            "#####...##",
            "######.###",
            "..........",
            ".....#####",
            "##...#####",
            "###.######",
        ],
        steps: &[(S, 0, 7, 6), (T, 2, 5, 4), (Z, 0, 0, 2), (T, 2, 2, 0)],
        goal: TSD_TSD,
        note: ["Sailboat:", "left TSD -> right TSD"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::SdPc,
        rows: &["###....###", "##...#####", "###.#...##", "######.###"],
        steps: &[(T, 2, 2, 1), (T, 2, 5, 0), (I, 0, 3, 0)],
        goal: TSS_TSD_PC,
        note: ["SD PC:", "TSS -> TSD -> PC"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::TtPc,
        rows: &[
            "..########",
            "...#######",
            "##.#######",
            "#..#######",
            "##.#######",
            "##.#######",
            "#..#######",
            "##.#######",
        ],
        steps: &[(T, 3, 1, 3), (T, 3, 1, 0)],
        goal: TST_TST,
        note: ["TT PC:", "back-to-back TSTs"],
        mirror: true,
        rubble: 0,
        swap_hold: false,
    },
    Blueprint {
        pack: Pack::BlackTeaCannon,
        rows: &[
            "........#.",
            "#######.##",
            "######..##",
            "#####...##",
            "######.###",
            "#######.##",
        ],
        steps: &[(J, 2, 7, 5), (T, 2, 5, 1), (T, 3, 6, 0)],
        goal: TSD_TST,
        note: ["Black Tea Cannon:", "TSD into TST"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::SakanaTsdPc,
        rows: &["####....##", "###...####", "####.#####", "####....##"],
        steps: &[(T, 2, 3, 1), (I, 0, 4, 0), (I, 0, 4, 0)],
        goal: TSD_PC,
        note: ["Sakana TSD -> PC:", "TSD then clear all"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
    Blueprint {
        pack: Pack::Viper,
        rows: &["####....##", "###...####", "####.#####", "####....##"],
        steps: &[(T, 2, 3, 1), (J, 0, 4, 0), (J, 2, 5, 0)],
        goal: TSD_PC,
        note: ["Viper opener:", "TSD into PC"],
        mirror: true,
        rubble: 0,
        swap_hold: true,
    },
];

/// Converts `(kind, rot, left_x, bottom_row)` into a `Piece` in board coords.
pub fn piece_at(kind: PieceType, rot: u8, left_x: i32, bottom_row: i32) -> Piece {
    let origin = Piece {
        kind,
        rotation: Rotation(rot % 4),
        x: 0,
        y: 0,
    };
    let blocks = origin.blocks();
    let min_x = blocks.iter().map(|b| b.0).min().unwrap_or(0);
    let max_y = blocks.iter().map(|b| b.1).max().unwrap_or(0);
    Piece {
        x: left_x - min_x,
        y: FLOOR - bottom_row - max_y,
        ..origin
    }
}

fn mirror_kind(kind: PieceType) -> PieceType {
    match kind {
        PieceType::S => PieceType::Z,
        PieceType::Z => PieceType::S,
        PieceType::J => PieceType::L,
        PieceType::L => PieceType::J,
        other => other,
    }
}

/// Finds the exact `Piece` whose 4 cells are the horizontal mirror of `piece`.
fn mirror_piece(piece: Piece) -> Piece {
    let kind = mirror_kind(piece.kind);
    let want: [(i32, i32); 4] = piece.blocks().map(|(x, y)| (WIDTH - 1 - x, y));
    for rot in 0..4 {
        for x in -2..WIDTH {
            for y in -2..=FLOOR {
                let candidate = Piece {
                    kind,
                    rotation: Rotation(rot),
                    x,
                    y,
                };
                if same_cells(candidate.blocks(), want) {
                    return candidate;
                }
            }
        }
    }
    piece
}

/// Builds a `Drill` from `bp` with explicit `mirrored` and `rubble_rows`.
pub fn instantiate(
    bp: &Blueprint,
    mirrored: bool,
    rubble_rows: usize,
    rng: &mut StdRng,
) -> Option<Drill> {
    let mut board = Board::new();
    // Optional rubble underneath the blueprint stack.
    let mut last_hole = rng.random_range(0..BOARD_WIDTH);
    for row in 0..rubble_rows {
        let mut hole = rng.random_range(0..BOARD_WIDTH - 1);
        if hole >= last_hole {
            hole += 1;
        }
        last_hole = hole;
        let y = FLOOR - row as i32;
        for x in 0..BOARD_WIDTH {
            if x != hole {
                board.set_garbage(x as i32, y, Some(PieceType::O));
            }
        }
    }
    let stack_h = bp.rows.len();
    for (idx, line) in bp.rows.iter().enumerate() {
        let row_above_floor = (stack_h - 1 - idx) + rubble_rows;
        let y = FLOOR - row_above_floor as i32;
        for (x, ch) in line.chars().enumerate().take(BOARD_WIDTH) {
            if ch != '.' {
                let bx = if mirrored { BOARD_WIDTH - 1 - x } else { x };
                board.set_garbage(bx as i32, y, Some(PieceType::O));
            }
        }
    }
    let mut solution = Vec::with_capacity(bp.steps.len());
    let mut pieces = Vec::with_capacity(bp.steps.len());
    for &(kind, rot, lx, brow) in bp.steps {
        let p = piece_at(kind, rot, lx, brow + rubble_rows as i32);
        let p = if mirrored { mirror_piece(p) } else { p };
        pieces.push(p.kind);
        solution.push(p);
    }
    // Verify the solution plays cleanly through the real SRS rules.
    let mut state = GameState::scripted(board.clone(), &pieces, None);
    for planned in &solution {
        let route = routes(&state).into_iter().find(|r| {
            r.piece.kind == planned.kind && same_cells(r.piece.blocks(), planned.blocks())
        })?;
        play(&mut state, &route);
    }
    Some(Drill {
        pack: bp.pack,
        goal: bp.goal,
        note: bp.note,
        board,
        pieces,
        solution,
    })
}

/// Picks a blueprint for `pack` and instantiates it with random variation.
pub fn for_pack(pack: Pack, rng: &mut StdRng) -> Option<Drill> {
    let matches: Vec<&Blueprint> = BLUEPRINTS.iter().filter(|bp| bp.pack == pack).collect();
    if matches.is_empty() {
        return None;
    }
    let bp = matches[rng.random_range(0..matches.len())];
    let mirrored = bp.mirror && rng.random_bool(0.5);
    let rubble = if bp.rubble > 0 {
        rng.random_range(0..=usize::from(bp.rubble))
    } else {
        0
    };
    let mut drill = instantiate(bp, mirrored, rubble, rng)?;
    if bp.swap_hold && drill.pieces.len() >= 2 && rng.random_bool(0.3) {
        let at = rng.random_range(0..drill.pieces.len() - 1);
        drill.pieces.swap(at, at + 1);
    }
    Some(drill)
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;

    use super::*;
    use crate::application::practice::{Verdict, judge_step};

    #[test]
    fn every_blueprint_solves_cleanly_both_ways() {
        let mut rng = StdRng::seed_from_u64(42);
        let mut failures = Vec::new();
        for (idx, bp) in BLUEPRINTS.iter().enumerate() {
            let ways: &[bool] = if bp.mirror { &[false, true] } else { &[false] };
            for &mirrored in ways {
                let mut board = Board::new();
                let stack_h = bp.rows.len();
                for (r_idx, line) in bp.rows.iter().enumerate() {
                    let row_above_floor = stack_h - 1 - r_idx;
                    let y = FLOOR - row_above_floor as i32;
                    for (x, ch) in line.chars().enumerate().take(BOARD_WIDTH) {
                        if ch != '.' {
                            let bx = if mirrored { BOARD_WIDTH - 1 - x } else { x };
                            board.set_garbage(bx as i32, y, Some(PieceType::O));
                        }
                    }
                }
                let mut solution = Vec::new();
                let mut pieces = Vec::new();
                for &(kind, rot, lx, brow) in bp.steps {
                    let p = piece_at(kind, rot, lx, brow);
                    let p = if mirrored { mirror_piece(p) } else { p };
                    pieces.push(p.kind);
                    solution.push(p);
                }
                let mut state = GameState::scripted(board, &pieces, None);
                let mut progress = 0;
                let last_idx = solution.len() - 1;
                let mut ok = true;
                for (step_idx, planned) in solution.iter().enumerate() {
                    let Some(route) = routes(&state).into_iter().find(|r| {
                        r.piece.kind == planned.kind
                            && same_cells(r.piece.blocks(), planned.blocks())
                    }) else {
                        failures.push(format!(
                            "bp #{idx} ({:?}, mirrored={mirrored}) step {step_idx} ({:?}) UNREACHABLE",
                            bp.pack, planned.kind
                        ));
                        ok = false;
                        break;
                    };
                    play(&mut state, &route);
                    let verdict = judge_step(bp.goal, &solution, &state, &mut progress);
                    if step_idx < last_idx && verdict != Verdict::Open {
                        failures.push(format!(
                            "bp #{idx} ({:?}, mirrored={mirrored}) step {step_idx} ended early: {verdict:?}",
                            bp.pack
                        ));
                        ok = false;
                        break;
                    }
                    if step_idx == last_idx && verdict != Verdict::Solved {
                        let lock = state.last_lock.as_ref();
                        failures.push(format!(
                            "bp #{idx} ({:?}, mirrored={mirrored}) last step {verdict:?} (progress={progress}, spin={:?}, cleared={:?}, pc={:?})",
                            bp.pack,
                            lock.map(|l| l.spin),
                            lock.map(|l| l.cleared_rows.len()),
                            lock.map(|l| l.perfect_clear),
                        ));
                        ok = false;
                    }
                }
                if ok {
                    assert!(instantiate(bp, mirrored, 0, &mut rng).is_some());
                }
            }
        }
        assert!(
            failures.is_empty(),
            "{} blueprint failures:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
}
