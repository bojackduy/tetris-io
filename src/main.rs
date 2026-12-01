const HELP: &str = "\
Tetris in your terminal: Jstris-accurate handling, four solo modes and multiplayer rooms.

Usage: tetris-io [OPTIONS]

Options:
  -V, --version       Print the version
  -h, --help          Print this help
      --trace [PATH]  Log input and game events to PATH (default: tetris-trace.log)

https://bojackduy.github.io/tetris-io/
";

fn main() -> std::io::Result<()> {
    // Answered before the terminal is touched, so they work in scripts and pipes.
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-V" | "--version" => {
                println!("tetris-io {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            _ => {}
        }
    }
    tetris_io::app::r#loop::run()
}
