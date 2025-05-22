use std::io;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Result, Context};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use tui_input::{backend::crossterm::EventHandler, Input};

use crate::elf::{ElfFile, Symbol};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    Name,
    Size,
    Address,
    Section,
    SourceFile,
}

impl SortField {
    pub fn as_str(&self) -> &'static str {
        match self {
            SortField::Name => "Name",
            SortField::Size => "Size",
            SortField::Address => "Address",
            SortField::Section => "Section",
            SortField::SourceFile => "Source File",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            SortField::Name => SortField::Size,
            SortField::Size => SortField::Address,
            SortField::Address => SortField::Section,
            SortField::Section => SortField::SourceFile,
            SortField::SourceFile => SortField::Name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

impl SortOrder {
    pub fn toggle(&self) -> Self {
        match self {
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::Ascending,
        }
    }
}

pub struct App {
    elf_file: ElfFile,
    symbols: Vec<Symbol>,
    filtered_symbols: Vec<Symbol>,
    selected_section: Option<String>,
    filter_input: Input,
    filter_editing: bool,
    sort_field: SortField,
    sort_order: SortOrder,
    selected_index: usize,
    show_help: bool,
}

impl App {
    pub fn new(file_path: PathBuf) -> Result<Self> {
        let elf_file = ElfFile::new(&file_path)
            .with_context(|| format!("Failed to parse ELF file: {}", file_path.display()))?;
        
        let symbols = elf_file.symbols.clone();
        
        let mut app = App {
            elf_file,
            symbols,
            filtered_symbols: Vec::new(),
            selected_section: None,
            filter_input: Input::default(),
            filter_editing: false,
            sort_field: SortField::Size,
            sort_order: SortOrder::Descending,
            selected_index: 0,
            show_help: false,
        };
        
        app.apply_filters();
        app.sort_symbols();
        
        Ok(app)
    }
    
    pub fn run(&mut self) -> Result<()> {
        // Setup terminal
        eprintln!("Enabling raw mode...");
        match enable_raw_mode() {
            Ok(_) => eprintln!("Raw mode enabled"),
            Err(e) => {
                eprintln!("Failed to enable raw mode: {}", e);
                return Err(anyhow::anyhow!("Failed to enable raw mode: {}", e));
            }
        }
        
        eprintln!("Setting up terminal...");
        let mut stdout = io::stdout();
        
        match execute!(stdout, EnterAlternateScreen, EnableMouseCapture) {
            Ok(_) => eprintln!("Terminal configured"),
            Err(e) => {
                eprintln!("Failed to configure terminal: {}", e);
                disable_raw_mode()?;
                return Err(anyhow::anyhow!("Failed to configure terminal: {}", e));
            }
        }
        
        let backend = CrosstermBackend::new(stdout);
        
        let mut terminal = match Terminal::new(backend) {
            Ok(t) => {
                eprintln!("Terminal created");
                t
            },
            Err(e) => {
                eprintln!("Failed to create terminal: {}", e);
                disable_raw_mode()?;
                return Err(anyhow::anyhow!("Failed to create terminal: {}", e));
            }
        };
        
        // Main loop
        let result = self.main_loop(&mut terminal);
        
        // Restore terminal
        disable_raw_mode()?;
        execute!(
            terminal.backend_mut(),
            LeaveAlternateScreen,
            DisableMouseCapture
        )?;
        terminal.show_cursor()?;
        
        result
    }
    
    fn main_loop<B: ratatui::backend::Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        loop {
            terminal.draw(|f| ui::draw(f, self))?;
            
            if event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    // Handle filter input mode
                    if self.filter_editing {
                        match (key.code, key.modifiers) {
                            (KeyCode::Esc, _) => {
                                self.filter_editing = false;
                            }
                            (KeyCode::Enter, _) => {
                                self.filter_editing = false;
                                self.apply_filters();
                            }
                            _ => {
                                self.filter_input.handle_event(&Event::Key(key));
                                self.apply_filters();
                            }
                        }
                        continue;
                    }
                    
                    // Handle normal mode
                    match (key.code, key.modifiers) {
                        (KeyCode::Char('q'), _) | (KeyCode::Char('c'), KeyModifiers::CONTROL) => {
                            return Ok(());
                        }
                        (KeyCode::Char('h'), _) => {
                            self.show_help = !self.show_help;
                        }
                        (KeyCode::Char('s'), _) => {
                            self.sort_field = self.sort_field.next();
                            self.sort_symbols();
                        }
                        (KeyCode::Char('r'), _) => {
                            self.sort_order = self.sort_order.toggle();
                            self.sort_symbols();
                        }
                        (KeyCode::Char('f'), _) => {
                            self.filter_editing = true;
                        }
                        (KeyCode::Char('c'), _) => {
                            self.filter_input = Input::default();
                            self.apply_filters();
                        }
                        (KeyCode::Char('a'), _) => {
                            self.selected_section = None;
                            self.apply_filters();
                        }
                        (KeyCode::Down, _) | (KeyCode::Char('j'), _) => {
                            self.select_next();
                        }
                        (KeyCode::Up, _) | (KeyCode::Char('k'), _) => {
                            self.select_prev();
                        }
                        (KeyCode::Enter, _) => {
                            // If there's a section at this index, select it
                            if let Some(symbol) = self.filtered_symbols.get(self.selected_index) {
                                self.selected_section = Some(symbol.section.clone());
                                self.apply_filters();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    
    fn select_next(&mut self) {
        if !self.filtered_symbols.is_empty() {
            self.selected_index = (self.selected_index + 1) % self.filtered_symbols.len();
        }
    }
    
    fn select_prev(&mut self) {
        if !self.filtered_symbols.is_empty() {
            self.selected_index = if self.selected_index > 0 {
                self.selected_index - 1
            } else {
                self.filtered_symbols.len() - 1
            };
        }
    }
    
    fn apply_filters(&mut self) {
        let filter_text = self.filter_input.value().to_lowercase();
        
        self.filtered_symbols = self.symbols
            .iter()
            .filter(|symbol| {
                // Apply section filter if selected
                if let Some(section) = &self.selected_section {
                    if symbol.section != *section {
                        return false;
                    }
                }
                
                // Apply text filter if any
                if !filter_text.is_empty() {
                    let name_match = symbol.name.to_lowercase().contains(&filter_text);
                    let section_match = symbol.section.to_lowercase().contains(&filter_text);
                    let source_match = symbol.source_file
                        .as_ref()
                        .map(|s| s.to_lowercase().contains(&filter_text))
                        .unwrap_or(false);
                    
                    if !name_match && !section_match && !source_match {
                        return false;
                    }
                }
                
                true
            })
            .cloned()
            .collect();
        
        self.sort_symbols();
        
        // Reset selection if out of bounds
        if self.selected_index >= self.filtered_symbols.len() {
            self.selected_index = if self.filtered_symbols.is_empty() { 0 } else { self.filtered_symbols.len() - 1 };
        }
    }
    
    fn sort_symbols(&mut self) {
        self.filtered_symbols.sort_by(|a, b| {
            let ordering = match self.sort_field {
                SortField::Name => a.name.cmp(&b.name),
                SortField::Size => a.size.cmp(&b.size),
                SortField::Address => a.address.cmp(&b.address),
                SortField::Section => a.section.cmp(&b.section),
                SortField::SourceFile => {
                    let a_file = a.source_file.as_deref().unwrap_or("");
                    let b_file = b.source_file.as_deref().unwrap_or("");
                    a_file.cmp(b_file)
                }
            };
            
            match self.sort_order {
                SortOrder::Ascending => ordering,
                SortOrder::Descending => ordering.reverse(),
            }
        });
    }
    
    pub fn symbols(&self) -> &[Symbol] {
        &self.filtered_symbols
    }
    
    pub fn selected_index(&self) -> usize {
        self.selected_index
    }
    
    pub fn selected_section(&self) -> Option<&str> {
        self.selected_section.as_deref()
    }
    
    pub fn sort_field(&self) -> SortField {
        self.sort_field
    }
    
    pub fn sort_order(&self) -> SortOrder {
        self.sort_order
    }
    
    pub fn sections(&self) -> &[String] {
        &self.elf_file.sections
    }
    
    pub fn filter_text(&self) -> &str {
        self.filter_input.value()
    }
    
    pub fn is_filter_editing(&self) -> bool {
        self.filter_editing
    }
    
    pub fn file_path(&self) -> String {
        self.elf_file.path().to_string_lossy().to_string()
    }
    
    pub fn show_help(&self) -> bool {
        self.show_help
    }
}