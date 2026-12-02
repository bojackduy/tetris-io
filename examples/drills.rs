//! Prints sample drills: `cargo run --release --example drills -- <pack-index> <count> [seed]`.
use std::time::Instant;

use rand::SeedableRng;
use rand::rngs::StdRng;
use tetris_io::application::practice::{CATALOG, generate};
use tetris_io::domain::board::BOARD_HEIGHT;

fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let pack = CATALOG[args.first().copied().unwrap_or(0) as usize % CATALOG.len()].pack;
    let count = args.get(1).copied().unwrap_or(4);
    let mut rng = StdRng::seed_from_u64(args.get(2).copied().unwrap_or(1));
    let mut slowest = 0.0f64;
    let started = Instant::now();
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for _ in 0..count {
        let at = Instant::now();
        let drill = generate(pack, &mut rng);
        slowest = slowest.max(at.elapsed().as_secs_f64() * 1000.0);
        let cells = drill.board.cells();
        let top = (0..BOARD_HEIGHT)
            .find(|y| cells[*y].iter().any(Option::is_some))
            .unwrap_or(BOARD_HEIGHT);
        let mut lines = vec![format!("{} | {:?}", drill.goal.label(), drill.pieces)];
        let answer: Vec<(i32, i32, usize)> = drill
            .solution
            .iter()
            .enumerate()
            .flat_map(|(n, piece)| piece.blocks().map(|(x, y)| (x, y, n)))
            .collect();
        for (y, row) in cells.iter().enumerate().skip(top.saturating_sub(4)) {
            let mut line = String::new();
            for (x, cell) in row.iter().enumerate() {
                let step = answer
                    .iter()
                    .find(|(ax, ay, _)| *ax == x as i32 && *ay == y as i32);
                line.push_str(match (cell.is_some(), step) {
                    (true, _) => "##",
                    (false, Some((_, _, n))) => {
                        ["11", "22", "33", "44", "55", "66", "77", "88"][*n % 8]
                    }
                    _ => " .",
                });
            }
            lines.push(line);
        }
        blocks.push(lines);
    }
    if count <= 12 {
        for chunk in blocks.chunks(4) {
            let tall = chunk.iter().map(Vec::len).max().unwrap_or(0);
            for row in 0..tall {
                let mut out = String::new();
                for block in chunk {
                    // Bottom-align the fields.
                    let pad = tall - block.len();
                    let text = if row == 0 {
                        block[0].as_str()
                    } else if row > pad {
                        block[row - pad].as_str()
                    } else {
                        ""
                    };
                    out.push_str(&format!("{text:<34}"));
                }
                println!("{}", out.trim_end());
            }
            println!();
        }
    }
    println!(
        "{count} drills in {:.1} ms, slowest {slowest:.2} ms",
        started.elapsed().as_secs_f64() * 1000.0
    );
}
