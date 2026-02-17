# ELFalyzer

[![CI](https://github.com/maximevince/ELFalyzer/actions/workflows/ci.yml/badge.svg)](https://github.com/maximevince/ELFalyzer/actions/workflows/ci.yml)

A tool for analyzing ELF files. ELFalyzer extracts symbol information from ELF files, including size, address, section, and source file/line information.

## Features

- Lists all symbols in an ELF file
- Shows symbol sizes, addresses, sections, and source information
- Supports filtering by section (e.g., `.text`, `.data`, `.bss`)
- Allows sorting by different fields (name, size, address, section, source)
- Provides both a CLI version and a TUI version (TUI version may require specific terminal settings)

## Installation

### From releases

Download pre-built binaries from the [Releases](https://github.com/maximevince/ELFalyzer/releases) page.

### From source

```bash
# Clone the repository
git clone https://github.com/maximevince/ELFalyzer.git
cd ELFalyzer

# Build the project
cargo build --release

# The binaries will be in target/release/elfalyzer and target/release/elfalyzer-tui
```

## Usage

### CLI Version

```bash
# Basic usage - show all symbols sorted by size
./elfalyzer /path/to/your/elf/file

# Sort by name
./elfalyzer /path/to/your/elf/file -s name

# Filter by section and reverse sort order
./elfalyzer /path/to/your/elf/file -S .text -s size -r

# Show help
./elfalyzer --help
```

#### Command-line options

- `-S, --section <SECTION>`: Filter by section (e.g., ".text", ".data")
- `-s, --sort <SORT>`: Sort by field (name, size, address, section, source)
- `-r, --reverse`: Reverse sorting order
- `-h, --help`: Show help information
- `-V, --version`: Show version information

### TUI Version (Experimental)

```bash
# Run the TUI version
./elfalyzer-tui /path/to/your/elf/file
```

#### TUI Controls

**Navigation**
- Arrow keys/j/k: Navigate up and down
- PgDown/Ctrl+d: Page down
- PgUp/Ctrl+u: Page up
- Home/g: Go to beginning
- End/G: Go to end
- q/Ctrl+c/Esc: Quit

**Display Options**
- s: Change sort field (name, size, address, section, source)
- r: Reverse sort order
- d, Space: Toggle detailed view with source preview for selected symbol
- 1-9: Quick select section by number
- h/F1: Toggle help screen

**Filtering & Searching**
- f: Filter symbols by text
- /: Search symbols
- Ctrl+n: Next search match
- Ctrl+p: Previous search match
- c: Clear filter
- a: Show all sections
- S: Open section selection popup
- Enter: Filter by section of selected symbol

## License

This project is licensed under the [GNU General Public License v3.0](LICENSE).

## Acknowledgments

- [object](https://crates.io/crates/object) - For ELF file parsing
- [addr2line](https://crates.io/crates/addr2line) - For source file and line information
- [ratatui](https://crates.io/crates/ratatui) - For the TUI interface
- [crossterm](https://crates.io/crates/crossterm) - For terminal control
- [clap](https://crates.io/crates/clap) - For command-line argument parsing
