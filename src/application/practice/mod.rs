//! Practice: set positions that only the target technique solves.
//!
//! Drills are grouped by category (Openers, Methods, Mid-Game, Stacking,
//! Perfect Clears, SRS, Misc) so the Practice screen can list and filter them.
//! A drill is a field, a fixed queue of pieces and a goal. A missed drill
//! comes back until solved; after two misses (or on `H`), the solution is
//! outlined step by step in the field.

mod blueprint;
mod drills;
mod packs;

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::domain::board::Board;
use crate::domain::piece::{Piece, PieceType};
use crate::domain::state::{GameState, Spin};

pub use drills::generate;

/// How long the solved field stays up before the next drill.
pub const SOLVED_PAUSE_MS: u64 = 900;
/// How long a missed attempt stays up before the drill starts again.
pub const MISSED_PAUSE_MS: u64 = 800;
/// Misses on one drill before its solution is shown automatically.
pub const MISSES_BEFORE_HINT: u32 = 2;

/// The seven sections of the Practice catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Openers,
    Methods,
    MidGame,
    Stacking,
    PerfectClears,
    Srs,
    Misc,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Openers,
        Category::Methods,
        Category::MidGame,
        Category::Stacking,
        Category::PerfectClears,
        Category::Srs,
        Category::Misc,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Openers => "OPENERS",
            Category::Methods => "METHODS",
            Category::MidGame => "MID-GAME",
            Category::Stacking => "STACKING",
            Category::PerfectClears => "PERFECT CLEARS",
            Category::Srs => "SRS",
            Category::Misc => "MISC",
        }
    }
}

/// Metadata shown for a pack on the Practice browser screen.
#[derive(Debug, Clone, Copy)]
pub struct PackInfo {
    pub pack: Pack,
    pub category: Category,
    pub label: &'static str,
    pub goal_tag: &'static str,
    pub blurb: &'static str,
    /// Extra search terms (abbreviations, aliases).
    pub keywords: &'static str,
}

/// A drill pack the player can pick from the Practice browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pack {
    // Openers
    Tki,
    DtCannonOpener,
    PerfectClearOpener,
    Hachispin,
    Mko,
    CSpin,
    BtCannon,
    MrTSpinStd,
    Albatross,
    PracticalOpeners,
    // Methods
    TSpinDouble,
    TSpinTriple,
    TripleDouble,
    DtCannonMid,
    Fractal,
    ImperialCross,
    Parapet,
    Kaidan,
    StmbCave,
    Stsd,
    ShachikuTrain,
    PolymerTSpins,
    YoshihiroSd,
    AnchorSet,
    // Mid-Game
    Finesse,
    SituationalFinesse,
    Donation,
    Skimming,
    // Stacking
    FourWide,
    TetrisQuads,
    LstStacking,
    StStacking,
    // Perfect Clears
    PerfectClear,
    GraceSystem,
    SecondPc,
    ThirdPc,
    FourthPc,
    FifthPc,
    SixthPc,
    SeventhPc,
    Dpc,
    Ilsz,
    // SRS
    Kicks,
    TSpinBasics,
    TKicks,
    JKicks,
    LKicks,
    SKicks,
    ZKicks,
    IKicks,
    // Misc
    Mixed,
    Gamushiro,
    NewDtCannon,
    Sailboat,
    SdPc,
    TtPc,
    BlackTeaCannon,
    FourWide6,
    SakanaTsdPc,
    Viper,
}

pub const CATALOG: [PackInfo; 60] = [
    // -------------------------------------------------------------- Openers
    PackInfo {
        pack: Pack::Tki,
        category: Category::Openers,
        label: "TKI",
        goal_tag: "TSD",
        blurb: "Build the classic 1-bag TKI opening from an empty board and fire a T-Spin Double.",
        keywords: "tki3 opener bag1 tsd castle flat top",
    },
    PackInfo {
        pack: Pack::DtCannonOpener,
        category: Category::Openers,
        label: "DT Cannon",
        goal_tag: "TSD → TST",
        blurb: "Finish the DT Cannon opening overhang and chain a T-Spin Double into a T-Spin Triple.",
        keywords: "dt cannon opener double triple tsd tst",
    },
    PackInfo {
        pack: Pack::PerfectClearOpener,
        category: Category::Openers,
        label: "Perfect Clear Opener",
        goal_tag: "PC",
        blurb: "Complete the classic 4-line Perfect Clear opening from the 4x6 opener box.",
        keywords: "pco opener pc perfect clear all clear",
    },
    PackInfo {
        pack: Pack::Hachispin,
        category: Category::Openers,
        label: "Hachispin",
        goal_tag: "TSS → TST",
        blurb: "Finish the Hachispin opener and execute a T-Spin Single followed by a T-Spin Triple.",
        keywords: "hachi hachispin opener tss tst",
    },
    PackInfo {
        pack: Pack::Mko,
        category: Category::Openers,
        label: "MKO",
        goal_tag: "TSD",
        blurb: "Stack the 1-bag MKO opening from an empty board and spin in the T-Spin Double.",
        keywords: "mko opener bag1 tsd",
    },
    PackInfo {
        pack: Pack::CSpin,
        category: Category::Openers,
        label: "C-Spin",
        goal_tag: "TST → TSD",
        blurb: "Complete the opening C-Spin overhang and fire a T-Spin Triple into a T-Spin Double.",
        keywords: "cspin c-spin opener triple double td tst tsd",
    },
    PackInfo {
        pack: Pack::BtCannon,
        category: Category::Openers,
        label: "BT Cannon",
        goal_tag: "TSD → TST",
        blurb: "Finish the BT Cannon opening shape and fire a T-Spin Double into a T-Spin Triple.",
        keywords: "bt beta cannon opener tsd tst",
    },
    PackInfo {
        pack: Pack::MrTSpinStd,
        category: Category::Openers,
        label: "Mr. T-Spin's STD",
        goal_tag: "TSS → TSD",
        blurb: "Finish Mr. T-Spin's STD opening and chain a T-Spin Single into a T-Spin Double.",
        keywords: "std mr tspin opener tss tsd",
    },
    PackInfo {
        pack: Pack::Albatross,
        category: Category::Openers,
        label: "Albatross",
        goal_tag: "TSD → TST",
        blurb: "Complete the Albatross opening overhang and fire a T-Spin Double into a T-Spin Triple.",
        keywords: "albatross opener tsd tst",
    },
    PackInfo {
        pack: Pack::PracticalOpeners,
        category: Category::Openers,
        label: "Practical Openers",
        goal_tag: "Mixed",
        blurb: "Random drills drawn from across the Openers pack.",
        keywords: "practical openers random mix",
    },
    // -------------------------------------------------------------- Methods
    PackInfo {
        pack: Pack::TSpinDouble,
        category: Category::Methods,
        label: "T-Spin Double",
        goal_tag: "TSD",
        blurb: "Generated mid-game T-Spin Double slots: ready to spin, or build the roof first.",
        keywords: "tsd tspin double roof",
    },
    PackInfo {
        pack: Pack::TSpinTriple,
        category: Category::Methods,
        label: "T-Spin Triple",
        goal_tag: "TST",
        blurb: "Generated mid-game T-Spin Triple wells: spin right in, or cap the mouth first.",
        keywords: "tst tspin triple roof well",
    },
    PackInfo {
        pack: Pack::TripleDouble,
        category: Category::Methods,
        label: "Triple Double",
        goal_tag: "TST → TSD",
        blurb: "Mid-game Triple Double: fire a T-Spin Triple that uncovers a T-Spin Double below.",
        keywords: "td triple double tst tsd midgame",
    },
    PackInfo {
        pack: Pack::DtCannonMid,
        category: Category::Methods,
        label: "DT Cannon (Mid-game)",
        goal_tag: "TSD → TST",
        blurb: "Build the mid-game DT overhang and chain a T-Spin Double into a T-Spin Triple.",
        keywords: "dt cannon midgame double triple tsd tst",
    },
    PackInfo {
        pack: Pack::Fractal,
        category: Category::Methods,
        label: "Fractal",
        goal_tag: "TSD → TSD",
        blurb: "Two T-Spin Doubles stacked directly on top of each other.",
        keywords: "fractal double tsd b2b",
    },
    PackInfo {
        pack: Pack::ImperialCross,
        category: Category::Methods,
        label: "Imperial Cross",
        goal_tag: "TSD → TSD",
        blurb: "Cross-shaped double T-Spin setup with a shifted overhang.",
        keywords: "imperial cross tsd double",
    },
    PackInfo {
        pack: Pack::Parapet,
        category: Category::Methods,
        label: "Parapet",
        goal_tag: "TSD → Quad",
        blurb: "Bridge a floating parapet overhang across a well for a TSD, then follow up with a Quad.",
        keywords: "parapet donation tsd quad tetris",
    },
    PackInfo {
        pack: Pack::Kaidan,
        category: Category::Methods,
        label: "Kaidan",
        goal_tag: "TSD",
        blurb: "Turn a staircase stack into a T-Spin Double using a propped piece.",
        keywords: "kaidan stairs staircase tsd",
    },
    PackInfo {
        pack: Pack::StmbCave,
        category: Category::Methods,
        label: "STMB Cave",
        goal_tag: "TSD",
        blurb: "Build a floating overhang across a 3-wide cave to score a T-Spin Double.",
        keywords: "stmb cave floating tsd",
    },
    PackInfo {
        pack: Pack::Stsd,
        category: Category::Methods,
        label: "STSD",
        goal_tag: "TSD → TSD",
        blurb: "Super T-Spin Double: use a TST-style overhang to fire two stacked T-Spin Doubles.",
        keywords: "stsd super tsd double",
    },
    PackInfo {
        pack: Pack::ShachikuTrain,
        category: Category::Methods,
        label: "Shachiku Train",
        goal_tag: "3× TSD",
        blurb: "Chain three back-to-back T-Spin Doubles down a stacked vertical well.",
        keywords: "shachiku train triple tsd chain",
    },
    PackInfo {
        pack: Pack::PolymerTSpins,
        category: Category::Methods,
        label: "Polymer T-Spins",
        goal_tag: "TSD",
        blurb: "Iso-TSD and Fin-TSD kicks where the T kicks two rows down into the slot.",
        keywords: "polymer ntsd fin iso neo tspin",
    },
    PackInfo {
        pack: Pack::YoshihiroSd,
        category: Category::Methods,
        label: "Yoshihiro SD",
        goal_tag: "TSS → TSD",
        blurb: "Use a staircase T-Spin Single to open a clean T-Spin Double underneath.",
        keywords: "yoshihiro sd tss tsd",
    },
    PackInfo {
        pack: Pack::AnchorSet,
        category: Category::Methods,
        label: "Anchor Set",
        goal_tag: "TSD → Quad",
        blurb: "Hang a corner anchor piece for a donation T-Spin Double, then fire the Quad.",
        keywords: "anchor set corner donation tsd quad",
    },
    // ------------------------------------------------------------- Mid-Game
    PackInfo {
        pack: Pack::Finesse,
        category: Category::MidGame,
        label: "Finesse",
        goal_tag: "0 faults",
        blurb: "Place each piece onto the gold target using optimal Jstris keypresses (0 faults).",
        keywords: "finesse speed 0 fault keys optimal",
    },
    PackInfo {
        pack: Pack::SituationalFinesse,
        category: Category::MidGame,
        label: "Situational Finesse",
        goal_tag: "0 faults",
        blurb: "Hit the target on uneven terrain with 0 finesse faults.",
        keywords: "situational finesse terrain keys",
    },
    PackInfo {
        pack: Pack::Donation,
        category: Category::MidGame,
        label: "Donation",
        goal_tag: "TSD → Quad",
        blurb: "Temporarily cover a well to score a T-Spin Double, uncovering a clean Quad.",
        keywords: "donation tsd quad tetris overhang",
    },
    PackInfo {
        pack: Pack::Skimming,
        category: Category::MidGame,
        label: "Skimming",
        goal_tag: "Skim → TSD",
        blurb: "Clear a covering line cleanly to expose a buried T-Spin Double slot.",
        keywords: "skim skimming clean uncover tsd",
    },
    // ------------------------------------------------------------- Stacking
    PackInfo {
        pack: Pack::FourWide,
        category: Category::Stacking,
        label: "4-Wide",
        goal_tag: "5–7 Combo",
        blurb: "Keep a 4-wide well combo alive: every piece in the queue must clear a line.",
        keywords: "4w 4-wide four wide combo well",
    },
    PackInfo {
        pack: Pack::TetrisQuads,
        category: Category::Stacking,
        label: "Tetris (Quads)",
        goal_tag: "2× Quad",
        blurb: "Finish a clean 9-0 stack and fire back-to-back Quads without plugging the well.",
        keywords: "tetris quad b2b 9-0 stacking",
    },
    PackInfo {
        pack: Pack::LstStacking,
        category: Category::Stacking,
        label: "LST Stacking",
        goal_tag: "TSD → TSD",
        blurb: "Keep the repeating L-S-T pattern going to fire back-to-back T-Spin Doubles.",
        keywords: "lst stacking tsd loop",
    },
    PackInfo {
        pack: Pack::StStacking,
        category: Category::Stacking,
        label: "ST Stacking",
        goal_tag: "TSD → TSD",
        blurb: "Maintain the S-piece staircase for repeated T-Spin Doubles.",
        keywords: "st stacking staircase tsd",
    },
    // ------------------------------------------------------- Perfect Clears
    PackInfo {
        pack: Pack::PerfectClear,
        category: Category::PerfectClears,
        label: "Perfect Clear (Endings)",
        goal_tag: "PC",
        blurb: "Generated 2 to 4 piece endings that leave the entire board empty.",
        keywords: "pc perfect clear all clear endings",
    },
    PackInfo {
        pack: Pack::GraceSystem,
        category: Category::PerfectClears,
        label: "Grace System",
        goal_tag: "PC",
        blurb: "Solve the 4-line Perfect Clear inside the classic Grace System 4x4 cavity.",
        keywords: "grace system pc perfect clear",
    },
    PackInfo {
        pack: Pack::SecondPc,
        category: Category::PerfectClears,
        label: "2nd PC",
        goal_tag: "PC",
        blurb: "Finish a 2nd-bag 4-line Perfect Clear pattern.",
        keywords: "2nd second pc perfect clear",
    },
    PackInfo {
        pack: Pack::ThirdPc,
        category: Category::PerfectClears,
        label: "3rd PC",
        goal_tag: "PC",
        blurb: "Finish a 3rd-bag Perfect Clear residual.",
        keywords: "3rd third pc perfect clear",
    },
    PackInfo {
        pack: Pack::FourthPc,
        category: Category::PerfectClears,
        label: "4th PC",
        goal_tag: "PC",
        blurb: "Finish a 4th-bag Perfect Clear residual.",
        keywords: "4th fourth pc perfect clear",
    },
    PackInfo {
        pack: Pack::FifthPc,
        category: Category::PerfectClears,
        label: "5th PC",
        goal_tag: "PC",
        blurb: "Finish a 5th-bag Perfect Clear residual.",
        keywords: "5th fifth pc perfect clear",
    },
    PackInfo {
        pack: Pack::SixthPc,
        category: Category::PerfectClears,
        label: "6th PC",
        goal_tag: "PC",
        blurb: "Finish a 6th-bag Perfect Clear residual.",
        keywords: "6th sixth pc perfect clear",
    },
    PackInfo {
        pack: Pack::SeventhPc,
        category: Category::PerfectClears,
        label: "7th PC",
        goal_tag: "PC",
        blurb: "Finish a 7th-bag Perfect Clear pattern.",
        keywords: "7th seventh pc perfect clear",
    },
    PackInfo {
        pack: Pack::Dpc,
        category: Category::PerfectClears,
        label: "DPC",
        goal_tag: "TSD → PC",
        blurb: "Double Perfect Clear: fire the T-Spin Double and clear the rest of the board.",
        keywords: "dpc double perfect clear tsd pc",
    },
    PackInfo {
        pack: Pack::Ilsz,
        category: Category::PerfectClears,
        label: "ILSZ",
        goal_tag: "PC",
        blurb: "Finish a Perfect Clear from the classic ILSZ 4-wide residual box.",
        keywords: "ilsz pc perfect clear",
    },
    // ------------------------------------------------------------------ SRS
    PackInfo {
        pack: Pack::Kicks,
        category: Category::Srs,
        label: "Kicks Overview",
        goal_tag: "SRS Kick",
        blurb: "Generated tight gaps for S, Z, J, L and I that only a late SRS kick can fill.",
        keywords: "srs kicks overview spin tuck",
    },
    PackInfo {
        pack: Pack::TSpinBasics,
        category: Category::Srs,
        label: "T-Spin",
        goal_tag: "TSS / TSD",
        blurb: "Practice the 3-corner rule on ready T-Spin Single and T-Spin Double slots.",
        keywords: "srs tspin t-spin 3 corner tss tsd",
    },
    PackInfo {
        pack: Pack::TKicks,
        category: Category::Srs,
        label: "T Kicks",
        goal_tag: "TSD / TST",
        blurb: "Deep T kicks (TST kick and Fin kick) that drop the T two rows down into the slot.",
        keywords: "srs t kicks fin tst iso",
    },
    PackInfo {
        pack: Pack::JKicks,
        category: Category::Srs,
        label: "J Kicks",
        goal_tag: "J Kick",
        blurb: "Generated gaps that only a J-piece SRS wall kick can reach.",
        keywords: "srs j kicks j-spin",
    },
    PackInfo {
        pack: Pack::LKicks,
        category: Category::Srs,
        label: "L Kicks",
        goal_tag: "L Kick",
        blurb: "Generated gaps that only an L-piece SRS wall kick can reach.",
        keywords: "srs l kicks l-spin",
    },
    PackInfo {
        pack: Pack::SKicks,
        category: Category::Srs,
        label: "S Kicks",
        goal_tag: "S Kick",
        blurb: "Generated gaps that only an S-piece SRS wall kick can reach.",
        keywords: "srs s kicks s-spin",
    },
    PackInfo {
        pack: Pack::ZKicks,
        category: Category::Srs,
        label: "Z Kicks",
        goal_tag: "Z Kick",
        blurb: "Generated gaps that only a Z-piece SRS wall kick can reach.",
        keywords: "srs z kicks z-spin",
    },
    PackInfo {
        pack: Pack::IKicks,
        category: Category::Srs,
        label: "I Kicks",
        goal_tag: "I Kick",
        blurb: "Generated gaps that only an I-piece SRS wall kick can reach.",
        keywords: "srs i kicks i-spin",
    },
    // ----------------------------------------------------------------- Misc
    PackInfo {
        pack: Pack::Mixed,
        category: Category::Misc,
        label: "Mixed (All)",
        goal_tag: "Any",
        blurb: "A random drill from anywhere in the catalog to test recognition under pressure.",
        keywords: "mixed random all reflex",
    },
    PackInfo {
        pack: Pack::Gamushiro,
        category: Category::Misc,
        label: "Gamushiro Stacking",
        goal_tag: "TSD → TST",
        blurb: "Complete the Gamushiro opening shape and fire a T-Spin Double into a T-Spin Triple.",
        keywords: "gamushiro opener tsd tst",
    },
    PackInfo {
        pack: Pack::NewDtCannon,
        category: Category::Misc,
        label: "New DT Cannon",
        goal_tag: "TSD → TST",
        blurb: "Complete the New DT Cannon variant and chain a TSD into a TST.",
        keywords: "new dt cannon opener tsd tst",
    },
    PackInfo {
        pack: Pack::Sailboat,
        category: Category::Misc,
        label: "Sailboat",
        goal_tag: "TSD → TSD",
        blurb: "Finish the Sailboat opening overhang and fire back-to-back T-Spin Doubles.",
        keywords: "sailboat opener tsd",
    },
    PackInfo {
        pack: Pack::SdPc,
        category: Category::Misc,
        label: "Single Double PC",
        goal_tag: "TSS → TSD → PC",
        blurb: "Fire a T-Spin Single, then a T-Spin Double, and clear the remaining board.",
        keywords: "sd pc single double tss tsd perfect clear",
    },
    PackInfo {
        pack: Pack::TtPc,
        category: Category::Misc,
        label: "Triple Triple PC",
        goal_tag: "TST → TST",
        blurb: "Chain two back-to-back T-Spin Triples from the TT PC shape.",
        keywords: "tt pc triple triple tst",
    },
    PackInfo {
        pack: Pack::BlackTeaCannon,
        category: Category::Misc,
        label: "Black Tea Cannon",
        goal_tag: "TSD → TST",
        blurb: "Complete the Black Tea Cannon shape and chain a T-Spin Double into a T-Spin Triple.",
        keywords: "black tea cannon opener tsd tst",
    },
    PackInfo {
        pack: Pack::FourWide6,
        category: Category::Misc,
        label: "4-Wide 6-Residuals",
        goal_tag: "5–7 Combo",
        blurb: "4-wide combo drills starting from heavier 6-cell residual shapes.",
        keywords: "4w 4-wide 6 residual combo",
    },
    PackInfo {
        pack: Pack::SakanaTsdPc,
        category: Category::Misc,
        label: "Sakana's TSD → PC",
        goal_tag: "TSD → PC",
        blurb: "Fire a T-Spin Double and finish the Perfect Clear with the remaining pieces.",
        keywords: "sakana tsd pc perfect clear",
    },
    PackInfo {
        pack: Pack::Viper,
        category: Category::Misc,
        label: "Viper",
        goal_tag: "TSD → PC",
        blurb: "Complete the Viper opener with a T-Spin Double followed by a Perfect Clear.",
        keywords: "viper opener tsd pc",
    },
];

impl Pack {
    pub fn info(self) -> &'static PackInfo {
        CATALOG
            .iter()
            .find(|info| info.pack == self)
            .expect("every Pack is in CATALOG")
    }

    pub fn label(self) -> &'static str {
        self.info().label
    }

    pub fn category(self) -> Category {
        self.info().category
    }

    /// Human-readable count of authored forms vs procedural generator, shown
    /// in the Practice browser detail card.
    pub fn form_summary(self) -> String {
        match self {
            Pack::Mixed | Pack::PracticalOpeners => "Mixed".to_string(),
            Pack::TSpinDouble
            | Pack::TSpinTriple
            | Pack::TSpinBasics
            | Pack::Kicks
            | Pack::JKicks
            | Pack::LKicks
            | Pack::SKicks
            | Pack::ZKicks
            | Pack::IKicks
            | Pack::PerfectClear
            | Pack::FourWide
            | Pack::FourWide6
            | Pack::Finesse
            | Pack::SituationalFinesse => "Procedural".to_string(),
            other => match packs::form_count(other) {
                1 => "1 form".to_string(),
                n => format!("{n} forms"),
            },
        }
    }
}

/// Catalog entries matching every space-separated token in `query`
/// (case-insensitive, across label, category, goal tag and keywords).
pub fn filter_catalog(query: &str) -> Vec<&'static PackInfo> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    if tokens.is_empty() {
        return CATALOG.iter().collect();
    }
    CATALOG
        .iter()
        .filter(|info| {
            let haystack = format!(
                "{} {} {} {}",
                info.label,
                info.category.label(),
                info.goal_tag,
                info.keywords
            )
            .to_ascii_lowercase();
            tokens.iter().all(|tok| haystack.contains(tok))
        })
        .collect()
}

/// One milestone inside a multi-step drill (e.g. TSD then TST).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Milestone {
    /// A full T-spin clearing exactly `lines` (1 = TSS, 2 = TSD, 3 = TST).
    TSpin(u8),
    /// A 4-line clear (Quad / Tetris).
    Quad,
    /// A placement clearing at least `lines` (for skimming).
    Clear(u8),
    /// A placement that leaves the field empty.
    PerfectClear,
}

impl Milestone {
    pub fn short(self) -> &'static str {
        match self {
            Milestone::TSpin(1) => "TSS",
            Milestone::TSpin(2) => "TSD",
            Milestone::TSpin(3) => "TST",
            Milestone::TSpin(_) => "T-Spin",
            Milestone::Quad => "Quad",
            Milestone::Clear(1) => "Skim",
            Milestone::Clear(_) => "Clear",
            Milestone::PerfectClear => "PC",
        }
    }

    fn matches(self, spin: Spin, cleared: usize, perfect_clear: bool) -> bool {
        match self {
            Milestone::TSpin(lines) => spin == Spin::Full && cleared == usize::from(lines),
            Milestone::Quad => cleared == 4,
            Milestone::Clear(lines) => cleared >= usize::from(lines),
            Milestone::PerfectClear => perfect_clear,
        }
    }
}

/// What solves a drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// A T-spin that clears exactly this many lines.
    TSpin { lines: u8 },
    /// One placement that clears at least this many lines.
    Clear { lines: u8 },
    /// A placement that leaves the field empty.
    PerfectClear,
    /// This many placements in a row that each clear a line.
    Combo { clears: u8 },
    /// Hit each milestone in order (setup pieces may be placed in between).
    Chain(&'static [Milestone]),
    /// Place the piece on the highlighted target with 0 finesse faults.
    Finesse,
}

impl Goal {
    pub fn label(self) -> String {
        match self {
            Goal::TSpin { lines: 1 } => "T-Spin Single".to_string(),
            Goal::TSpin { lines: 2 } => "T-Spin Double".to_string(),
            Goal::TSpin { .. } => "T-Spin Triple".to_string(),
            Goal::Clear { lines: 1 } => "Clear 1 line".to_string(),
            Goal::Clear { lines } => format!("Clear {lines} lines"),
            Goal::PerfectClear => "Perfect Clear".to_string(),
            Goal::Combo { clears } => format!("Combo of {clears}"),
            Goal::Chain(steps) => steps
                .iter()
                .map(|m| m.short())
                .collect::<Vec<_>>()
                .join(" → "),
            Goal::Finesse => "0-Fault Finesse".to_string(),
        }
    }
}

/// One position to solve.
#[derive(Debug, Clone)]
pub struct Drill {
    /// The pack it belongs to (never [`Pack::Mixed`] or [`Pack::PracticalOpeners`]).
    pub pack: Pack,
    pub goal: Goal,
    /// A few words on how, shown under the goal: two short lines.
    pub note: [&'static str; 2],
    pub board: Board,
    /// The pieces, in the order they are dealt.
    pub pieces: Vec<PieceType>,
    /// One way to solve it: where each piece rests, in the order they are
    /// played (which differs from `pieces` when the hold is needed).
    pub solution: Vec<Piece>,
}

impl Drill {
    /// The game as the drill starts.
    pub fn state(&self) -> GameState {
        GameState::scripted(self.board.clone(), &self.pieces, None)
    }
}

/// Where an attempt stands after a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Still playable.
    Open,
    Solved,
    Missed,
}

fn remaining_t_pieces(state: &GameState) -> usize {
    if state.out_of_pieces {
        return 0;
    }
    usize::from(state.active.kind == PieceType::T)
        + usize::from(state.hold == Some(PieceType::T))
        + state.queue.iter().filter(|k| **k == PieceType::T).count()
}

/// Judges the last placement of an attempt against the drill's goal, updating
/// `progress` for multi-step chains.
pub fn judge_step(
    goal: Goal,
    solution: &[Piece],
    state: &GameState,
    progress: &mut usize,
) -> Verdict {
    let ended = state.game_over || state.out_of_pieces;
    let Some(lock) = state.last_lock.as_ref() else {
        return if ended {
            Verdict::Missed
        } else {
            Verdict::Open
        };
    };
    let cleared = lock.cleared_rows.len();
    match goal {
        Goal::TSpin { lines } => {
            if lock.spin == Spin::Full && cleared == usize::from(lines) {
                return Verdict::Solved;
            }
            if ended || remaining_t_pieces(state) == 0 {
                Verdict::Missed
            } else {
                Verdict::Open
            }
        }
        Goal::Clear { lines } => {
            if cleared >= usize::from(lines) {
                Verdict::Solved
            } else if ended {
                Verdict::Missed
            } else {
                Verdict::Open
            }
        }
        Goal::PerfectClear => {
            if lock.perfect_clear {
                Verdict::Solved
            } else if ended {
                Verdict::Missed
            } else {
                Verdict::Open
            }
        }
        Goal::Combo { clears } => {
            if state.combo >= u32::from(clears) {
                Verdict::Solved
            } else if ended || cleared == 0 {
                Verdict::Missed
            } else {
                Verdict::Open
            }
        }
        Goal::Chain(steps) => {
            if let Some(next) = steps.get(*progress)
                && next.matches(lock.spin, cleared, lock.perfect_clear)
            {
                *progress += 1;
                if *progress >= steps.len() {
                    return Verdict::Solved;
                }
            }
            let needed_ts = steps[*progress..]
                .iter()
                .filter(|m| matches!(m, Milestone::TSpin(_)))
                .count();
            if ended || remaining_t_pieces(state) < needed_ts {
                Verdict::Missed
            } else {
                Verdict::Open
            }
        }
        Goal::Finesse => {
            let on_target = solution
                .first()
                .is_some_and(|target| same_cells(lock.cells, target.blocks()));
            if on_target && state.finesse_faults == 0 {
                Verdict::Solved
            } else {
                Verdict::Missed
            }
        }
    }
}

/// Convenience wrapper for single-step goals (no chain progress needed).
pub fn judge(goal: Goal, state: &GameState) -> Verdict {
    let mut progress = 0;
    judge_step(goal, &[], state, &mut progress)
}

/// What the player is doing with the current drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    /// Solved at this time on the session clock; the next drill follows.
    Solved {
        at_ms: u64,
    },
    /// Missed at this time; the same drill starts again.
    Missed {
        at_ms: u64,
    },
}

/// What to show a player who keeps missing (or pressed `H`, or plays Finesse).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// Where the piece in play goes.
    Place([(i32, i32); 4]),
    /// The piece to play now is not the one in play: hold first.
    Hold,
}

/// A practice session: the drill in play and how the player is doing.
#[derive(Debug)]
pub struct PracticeRun {
    pub pack: Pack,
    rng: StdRng,
    pub drill: Drill,
    pub phase: Phase,
    /// Session clock when this drill was first shown.
    pub drill_started_ms: u64,
    /// Misses on this drill so far.
    pub misses_here: u32,
    pub solved: u32,
    /// Drills solved in a row at the first attempt without asking for a hint.
    pub streak: u32,
    pub best_streak: u32,
    pub misses: u32,
    /// Milestones completed in this attempt (for [`Goal::Chain`]).
    pub progress: usize,
    /// Manual hint override from pressing `H`; `None` falls back to auto-hint after misses.
    hint_override: Option<bool>,
    /// Hint was turned on at any point during this drill (keeps streaks honest).
    used_hint: bool,
    /// Reason for the last finesse miss, if any.
    pub finesse_fault: bool,
    /// Steps of the drill's solution played so far in this attempt; `None`
    /// once the player has left it.
    followed: Option<usize>,
    seen_lock: Option<u32>,
}

impl PracticeRun {
    /// Starts a session and returns it with the first drill's game.
    pub fn new(pack: Pack, seed: u64) -> (Self, GameState) {
        let mut rng = StdRng::seed_from_u64(seed);
        let drill = generate(pack, &mut rng);
        let state = drill.state();
        (
            Self {
                pack,
                rng,
                drill,
                phase: Phase::Playing,
                drill_started_ms: 0,
                misses_here: 0,
                solved: 0,
                streak: 0,
                best_streak: 0,
                misses: 0,
                progress: 0,
                hint_override: None,
                used_hint: false,
                finesse_fault: false,
                followed: Some(0),
                seen_lock: None,
            },
            state,
        )
    }

    /// Time spent on the current drill: it runs until the drill is solved.
    pub fn clock_ms(&self, now_ms: u64) -> u64 {
        let until = match self.phase {
            Phase::Solved { at_ms } => at_ms,
            _ => now_ms,
        };
        until.saturating_sub(self.drill_started_ms)
    }

    /// Whether the step-by-step outline is currently enabled (ignoring Finesse's target).
    fn hint_visible(&self) -> bool {
        self.hint_override
            .unwrap_or(self.misses_here >= MISSES_BEFORE_HINT)
    }

    /// Toggles the step-by-step outline for the current drill.
    pub fn toggle_hint(&mut self) {
        let next = !self.hint_visible();
        self.hint_override = Some(next);
        if next {
            self.used_hint = true;
        }
    }

    /// Looks at the game after a step. Returns the verdict when a placement
    /// just decided the attempt.
    pub fn observe(&mut self, state: &GameState, now_ms: u64) -> Option<Verdict> {
        if self.phase != Phase::Playing {
            return None;
        }
        let seq = state.last_lock.as_ref().map(|lock| lock.seq);
        let placed = seq != self.seen_lock;
        if !placed && !state.game_over {
            return None;
        }
        self.seen_lock = seq;
        if placed && let Some(lock) = state.last_lock.as_ref() {
            self.followed = self.followed.and_then(|step| {
                let planned = self.drill.solution.get(step)?;
                same_cells(lock.cells, planned.blocks()).then_some(step + 1)
            });
        }
        match judge_step(
            self.drill.goal,
            &self.drill.solution,
            state,
            &mut self.progress,
        ) {
            Verdict::Open => None,
            Verdict::Solved => {
                self.solved += 1;
                if self.misses_here == 0 && !self.used_hint {
                    self.streak += 1;
                    self.best_streak = self.best_streak.max(self.streak);
                }
                self.phase = Phase::Solved { at_ms: now_ms };
                Some(Verdict::Solved)
            }
            Verdict::Missed => {
                self.finesse_fault = self.drill.goal == Goal::Finesse && state.finesse_faults > 0;
                self.miss();
                self.phase = Phase::Missed { at_ms: now_ms };
                Some(Verdict::Missed)
            }
        }
    }

    /// Moves on once a result has been up long enough: the next drill after a
    /// solve, the same one after a miss. True when `state` was replaced.
    pub fn advance(&mut self, state: &mut GameState, now_ms: u64) -> bool {
        match self.phase {
            Phase::Solved { at_ms } if now_ms >= at_ms.saturating_add(SOLVED_PAUSE_MS) => {
                self.next(state, now_ms);
                true
            }
            Phase::Missed { at_ms } if now_ms >= at_ms.saturating_add(MISSED_PAUSE_MS) => {
                self.again(state);
                true
            }
            _ => false,
        }
    }

    /// The restart key: the same drill from the top. Giving up an attempt
    /// counts as a miss.
    pub fn retry(&mut self, state: &mut GameState, now_ms: u64) {
        match self.phase {
            Phase::Solved { .. } => self.next(state, now_ms),
            Phase::Missed { .. } => self.again(state),
            Phase::Playing => {
                self.miss();
                self.again(state);
            }
        }
    }

    /// Leaves the current drill for a new one.
    pub fn skip(&mut self, state: &mut GameState, now_ms: u64) {
        if !matches!(self.phase, Phase::Solved { .. }) {
            self.streak = 0;
        }
        self.next(state, now_ms);
    }

    /// The target outline: always shown for Finesse, or after enough misses / `H`.
    pub fn hint(&self, state: &GameState) -> Option<Hint> {
        if self.phase != Phase::Playing {
            return None;
        }
        let show = self.drill.goal == Goal::Finesse || self.hint_visible();
        if !show {
            return None;
        }
        let planned = self.drill.solution.get(self.followed?)?;
        if planned.kind == state.active.kind {
            Some(Hint::Place(planned.blocks()))
        } else {
            Some(Hint::Hold)
        }
    }

    fn miss(&mut self) {
        self.misses += 1;
        self.misses_here += 1;
        self.streak = 0;
    }

    fn again(&mut self, state: &mut GameState) {
        *state = self.drill.state();
        self.phase = Phase::Playing;
        self.progress = 0;
        self.finesse_fault = false;
        self.followed = Some(0);
        self.seen_lock = None;
    }

    fn next(&mut self, state: &mut GameState, now_ms: u64) {
        self.drill = generate(self.pack, &mut self.rng);
        self.drill_started_ms = now_ms;
        self.misses_here = 0;
        self.hint_override = None;
        self.used_hint = false;
        self.again(state);
    }
}

pub(super) fn same_cells(mut a: [(i32, i32); 4], mut b: [(i32, i32); 4]) -> bool {
    a.sort_unstable();
    b.sort_unstable();
    a == b
}
