use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use addr2line::{Context, gimli};
use anyhow::Result;
use object::{Object, ObjectSection, ObjectSymbol};
use path_clean::PathClean;

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub size: u64,
    pub address: u64,
    pub section: String,
    pub source_file: Option<String>,
    pub source_line: Option<u32>,
}

pub struct ElfFile {
    #[allow(dead_code)]
    path: PathBuf,
    pub symbols: Vec<Symbol>,
    #[allow(dead_code)]
    pub sections: Vec<String>,
    #[allow(dead_code)]
    addr2line_ctx: Option<Context<gimli::EndianRcSlice<gimli::RunTimeEndian>>>,
}

impl ElfFile {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        eprintln!("Reading file: {}", path.display());

        let file_data = match fs::read(&path) {
            Ok(data) => {
                eprintln!("Read {} bytes from file", data.len());
                data
            }
            Err(e) => {
                eprintln!("Error reading file: {}", e);
                return Err(anyhow::anyhow!("Failed to read file: {}", e));
            }
        };

        eprintln!("Parsing ELF file...");
        let object_file = match object::File::parse(&file_data[..]) {
            Ok(obj) => {
                eprintln!("Successfully parsed ELF file");
                obj
            }
            Err(e) => {
                eprintln!("Error parsing ELF: {}", e);
                return Err(anyhow::anyhow!("Failed to parse ELF file: {}", e));
            }
        };

        // Create addr2line context for source file/line info
        let addr2line_ctx = Context::new(&object_file)
            .map_err(|e| anyhow::anyhow!("Failed to create addr2line context: {}", e))
            .ok();

        // Extract sections
        let mut sections = Vec::new();
        for section in object_file.sections() {
            if let Some(name) = section
                .name()
                .ok()
                .map(|n| n.to_string())
                .filter(|n| !n.is_empty())
            {
                sections.push(name);
            }
        }
        sections.sort();

        // Create section map for quick lookups
        let section_map = object_file
            .sections()
            .filter_map(|section| {
                section
                    .name()
                    .ok()
                    .map(|name| (section.index(), name.to_string()))
            })
            .collect::<HashMap<_, _>>();

        // Extract symbols
        let mut symbols = Vec::new();
        for symbol in object_file.symbols() {
            // Skip symbols with zero size or unnamed symbols
            if symbol.size() == 0 || symbol.name().is_err() {
                continue;
            }

            let name = symbol
                .name()
                .map(|n| n.to_string())
                .unwrap_or_else(|_| "[unknown]".to_string());

            let section = section_map
                .get(&symbol.section_index().unwrap_or(object::SectionIndex(0)))
                .cloned()
                .unwrap_or_else(|| "[none]".to_string());

            // Get source info if available
            let (source_file, source_line) = if let Some(ctx) = &addr2line_ctx {
                Self::get_source_info(ctx, symbol.address())
            } else {
                (None, None)
            };

            symbols.push(Symbol {
                name,
                size: symbol.size(),
                address: symbol.address(),
                section,
                source_file,
                source_line,
            });
        }

        Ok(ElfFile {
            path,
            symbols,
            sections,
            addr2line_ctx,
        })
    }

    fn get_source_info(
        ctx: &Context<gimli::EndianRcSlice<gimli::RunTimeEndian>>,
        addr: u64,
    ) -> (Option<String>, Option<u32>) {
        if let Ok(Some(loc)) = ctx.find_location(addr) {
            let file = loc.file.map(|f| {
                Path::new(f)
                    .to_path_buf()
                    .clean()
                    .to_string_lossy()
                    .to_string()
            });
            return (file, loc.line);
        }
        (None, None)
    }

    #[allow(dead_code)]
    pub fn path(&self) -> &Path {
        &self.path
    }
}
