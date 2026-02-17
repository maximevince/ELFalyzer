use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

/// ELF file analyzer CLI
#[derive(Parser, Debug)]
#[clap(author, version, about)]
struct Args {
    /// Path to the ELF file to analyze
    file_path: PathBuf,

    /// Filter by section (e.g. ".text", ".data")
    #[clap(short = 'S', long)]
    section: Option<String>,

    /// Sort by field (name, size, address, section, source)
    #[clap(short, long, default_value = "size")]
    sort: String,

    /// Reverse sorting order
    #[clap(short, long)]
    reverse: bool,
}

mod elf;

fn main() -> Result<()> {
    let args = Args::parse();

    // Verify file exists
    if !args.file_path.exists() {
        return Err(anyhow::anyhow!(
            "File not found: {}",
            args.file_path.display()
        ));
    }

    // Parse ELF file
    let elf_file = elf::ElfFile::new(&args.file_path)?;

    // Get symbols and filter by section if needed
    let mut symbols = elf_file.symbols.clone();

    if let Some(section) = &args.section {
        symbols.retain(|s| &s.section == section);
    }

    // Sort symbols
    match args.sort.as_str() {
        "name" => symbols.sort_by(|a, b| a.name.cmp(&b.name)),
        "size" => symbols.sort_by(|a, b| a.size.cmp(&b.size)),
        "address" => symbols.sort_by(|a, b| a.address.cmp(&b.address)),
        "section" => symbols.sort_by(|a, b| a.section.cmp(&b.section)),
        "source" => symbols.sort_by(|a, b| {
            let a_file = a.source_file.as_deref().unwrap_or("");
            let b_file = b.source_file.as_deref().unwrap_or("");
            a_file.cmp(b_file)
        }),
        _ => return Err(anyhow::anyhow!("Invalid sort field: {}", args.sort)),
    }

    // Reverse if needed
    if args.reverse {
        symbols.reverse();
    }

    // Print header
    println!(
        "{:<40} | {:>10} | {:>10} | {:<15} | {:<40} | {:>6}",
        "NAME", "SIZE", "ADDRESS", "SECTION", "SOURCE FILE", "LINE"
    );
    println!("{}", "-".repeat(130));

    // Print symbols
    for symbol in &symbols {
        let size_formatted = format_size(symbol.size);
        let address_formatted = format!("0x{:x}", symbol.address);
        let source_file = symbol.source_file.as_deref().unwrap_or("-");
        let source_line = symbol
            .source_line
            .map(|l| l.to_string())
            .unwrap_or_else(|| "-".to_string());

        println!(
            "{:<40} | {:>10} | {:>10} | {:<15} | {:<40} | {:>6}",
            truncate(&symbol.name, 40),
            size_formatted,
            address_formatted,
            truncate(&symbol.section, 15),
            truncate(source_file, 40),
            source_line
        );
    }

    // Print summary
    println!("\nTotal: {} symbols", symbols.len());

    Ok(())
}

fn truncate(s: &str, max_len: usize) -> &str {
    if s.len() <= max_len {
        s
    } else {
        &s[0..max_len]
    }
}

fn format_size(size: u64) -> String {
    if size < 1024 {
        format!("{} B", size)
    } else if size < 1024 * 1024 {
        format!("{:.1} KB", size as f64 / 1024.0)
    } else {
        format!("{:.1} MB", size as f64 / (1024.0 * 1024.0))
    }
}
