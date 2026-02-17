mod app;
mod elf;
mod ui;

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

/// ELF file analyzer with a TUI
#[derive(Parser, Debug)]
#[clap(author, version, about)]
struct Args {
    /// Path to the ELF file to analyze
    file_path: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Verify file exists
    if !args.file_path.exists() {
        return Err(anyhow::anyhow!(
            "File not found: {}",
            args.file_path.display()
        ));
    }

    match app::App::new(args.file_path) {
        Ok(mut app) => app.run(),
        Err(e) => {
            eprintln!("Error initializing app: {}", e);
            eprintln!("Detailed error: {:?}", e);
            Err(e)
        }
    }
}
