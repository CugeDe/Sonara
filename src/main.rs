mod audio;
mod bluetooth;
mod cli;
#[cfg(feature = "gui")]
mod desktop;
mod status;

use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(feature = "gui")]
    if args.is_empty() {
        return desktop::start();
    }
    cli::run(&args)
}
