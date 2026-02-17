use std::io;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use tui_input::{Input, backend::crossterm::EventHandler};

use crate::elf::{ElfFile, Symbol};
use crate::ui;

// Structure to hold source code preview information
#[derive(Debug, Clone)]
pub struct SourcePreview {
    pub file_path: String,
    pub line_number: u32,
    pub content: Vec<(u32, String)>, // Line number and content
    pub error: Option<String>,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Filter,
    Search,
    SectionSelect,
}

pub struct App {
    elf_file: ElfFile,
    symbols: Vec<Symbol>,
    filtered_symbols: Vec<Symbol>,
    selected_section: Option<String>,
    filter_input: Input,
    search_input: Input,
    input_mode: InputMode,
    sort_field: SortField,
    sort_order: SortOrder,
    selected_index: usize,
    scroll_offset: usize,
    section_select_index: usize,
    section_select_scroll: usize,
    last_search_match: Option<usize>,
    show_help: bool,
    show_details: bool,
    visible_height: usize,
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
            search_input: Input::default(),
            input_mode: InputMode::Normal,
            sort_field: SortField::Size,
            sort_order: SortOrder::Descending,
            selected_index: 0,
            scroll_offset: 0,
            section_select_index: 0,
            section_select_scroll: 0,
            last_search_match: None,
            show_help: false,
            show_details: false,
            visible_height: 20, // Will be adjusted based on terminal size
        };

        app.apply_filters();
        app.sort_symbols();

        Ok(app)
    }

    pub fn run(&mut self) -> Result<()> {
        // Make sure the initial state is consistent
        self.apply_filters();
        self.sort_symbols();

        // Setup terminal
        enable_raw_mode()?;

        // We're running in a TTY - if not, we'd get an error above
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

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

    fn main_loop<B: ratatui::backend::Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
    ) -> Result<()> {
        loop {
            terminal.draw(|f| ui::draw(f, self))?;

            // Update visible height from terminal size
            if let Ok(size) = terminal.size() {
                // Adjust for:
                // - Title/header: 3 lines
                // - Section tabs: 2 lines
                // - Status bar: 1 line
                // - Table header & borders: 3 lines
                self.visible_height = size.height.saturating_sub(9) as usize;
                self.update_scroll();
            }

            if event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    // Handle different input modes
                    match self.input_mode {
                        InputMode::Filter => {
                            match (key.code, key.modifiers) {
                                (KeyCode::Esc, _) => {
                                    self.input_mode = InputMode::Normal;
                                }
                                (KeyCode::Enter, _) => {
                                    self.input_mode = InputMode::Normal;
                                    self.apply_filters();
                                }
                                _ => {
                                    self.filter_input.handle_event(&Event::Key(key));
                                    self.apply_filters();
                                }
                            }
                            continue;
                        }

                        InputMode::Search => {
                            match (key.code, key.modifiers) {
                                (KeyCode::Esc, _) => {
                                    self.input_mode = InputMode::Normal;
                                }
                                (KeyCode::Enter, _) => {
                                    self.search_next();
                                    self.input_mode = InputMode::Normal;
                                }
                                (KeyCode::Char('n'), KeyModifiers::CONTROL) => {
                                    self.search_next();
                                }
                                (KeyCode::Char('p'), KeyModifiers::CONTROL) => {
                                    self.search_prev();
                                }
                                _ => {
                                    self.search_input.handle_event(&Event::Key(key));
                                    // Search as you type
                                    self.search_next_from_current();
                                }
                            }
                            continue;
                        }

                        InputMode::SectionSelect => {
                            match (key.code, key.modifiers) {
                                (KeyCode::Esc, _) => {
                                    self.input_mode = InputMode::Normal;
                                }
                                (KeyCode::Enter, _) => {
                                    // Apply section selection
                                    if self.section_select_index == 0 {
                                        // "All" option
                                        self.selected_section = None;
                                    } else if let Some(section) =
                                        self.elf_file.sections.get(self.section_select_index - 1)
                                    {
                                        self.selected_section = Some(section.clone());
                                    }
                                    self.apply_filters();
                                    self.input_mode = InputMode::Normal;
                                }
                                (KeyCode::Down, _) | (KeyCode::Char('j'), _) => {
                                    self.select_next_section();
                                }
                                (KeyCode::Up, _) | (KeyCode::Char('k'), _) => {
                                    self.select_prev_section();
                                }
                                _ => {}
                            }
                            continue;
                        }

                        InputMode::Normal => {
                            // Handle normal mode
                            match (key.code, key.modifiers) {
                                // Exit
                                (KeyCode::Char('q'), _)
                                | (KeyCode::Char('c'), KeyModifiers::CONTROL)
                                | (KeyCode::Esc, _) => {
                                    return Ok(());
                                }

                                // Toggle help
                                (KeyCode::Char('h'), _) | (KeyCode::F(1), _) => {
                                    self.show_help = !self.show_help;
                                }

                                // Change sort field
                                (KeyCode::Char('s'), _) => {
                                    self.sort_field = self.sort_field.next();
                                    self.sort_symbols();
                                }

                                // Reverse sort order
                                (KeyCode::Char('r'), _) => {
                                    self.sort_order = self.sort_order.toggle();
                                    self.sort_symbols();
                                }

                                // Filter by text
                                (KeyCode::Char('f'), _) => {
                                    self.input_mode = InputMode::Filter;
                                }

                                // Search
                                (KeyCode::Char('/'), _) => {
                                    self.input_mode = InputMode::Search;
                                }

                                // Clear filter
                                (KeyCode::Char('c'), _) => {
                                    self.filter_input = Input::default();
                                    self.apply_filters();
                                }

                                // Toggle detail view
                                (KeyCode::Char('d'), KeyModifiers::NONE)
                                | (KeyCode::Char(' '), _) => {
                                    self.show_details = !self.show_details;
                                }

                                // Show all sections
                                (KeyCode::Char('a'), _) => {
                                    self.selected_section = None;
                                    self.apply_filters();
                                }

                                // Show section selection popup
                                (KeyCode::Char('S'), _) => {
                                    self.update_section_select_index();
                                    self.input_mode = InputMode::SectionSelect;
                                }

                                // Navigation: Single line down
                                (KeyCode::Down, _) | (KeyCode::Char('j'), _) => {
                                    self.select_next();
                                }

                                // Navigation: Single line up
                                (KeyCode::Up, _) | (KeyCode::Char('k'), _) => {
                                    self.select_prev();
                                }

                                // Navigation: Page down
                                (KeyCode::PageDown, _)
                                | (KeyCode::Char('d'), KeyModifiers::CONTROL) => {
                                    self.select_page_down();
                                }

                                // Navigation: Page up
                                (KeyCode::PageUp, _)
                                | (KeyCode::Char('u'), KeyModifiers::CONTROL) => {
                                    self.select_page_up();
                                }

                                // Navigation: Go to beginning
                                (KeyCode::Home, _) | (KeyCode::Char('g'), _) => {
                                    self.selected_index = 0;
                                    // Force scroll to top
                                    self.scroll_offset = 0;
                                }

                                // Search navigation
                                (KeyCode::Char('n'), KeyModifiers::CONTROL) => {
                                    if !self.search_input.value().is_empty() {
                                        self.search_next();
                                    }
                                }

                                (KeyCode::Char('p'), KeyModifiers::CONTROL) => {
                                    if !self.search_input.value().is_empty() {
                                        self.search_prev();
                                    }
                                }

                                // Navigation: Go to end
                                (KeyCode::End, _) | (KeyCode::Char('G'), _) => {
                                    if !self.filtered_symbols.is_empty() {
                                        self.selected_index = self.filtered_symbols.len() - 1;

                                        // Calculate the scroll position to show the last item at the bottom
                                        // of the visible area, not in the middle
                                        let max_visible = std::cmp::min(
                                            self.visible_height,
                                            self.filtered_symbols.len(),
                                        );

                                        if self.filtered_symbols.len() > max_visible {
                                            // Set scroll offset to show the last page of items
                                            // with the last item as the last visible row
                                            self.scroll_offset =
                                                self.filtered_symbols.len() - max_visible;
                                        } else {
                                            // If all items fit, no need to scroll
                                            self.scroll_offset = 0;
                                        }
                                    }
                                }

                                // Filter by section of selected symbol
                                (KeyCode::Enter, _) => {
                                    // If there's a section at this index, select it
                                    if let Some(symbol) =
                                        self.filtered_symbols.get(self.selected_index)
                                    {
                                        self.selected_section = Some(symbol.section.clone());
                                        self.apply_filters();
                                    }
                                }

                                // Section tabs
                                (KeyCode::Char(n), _) if n.is_ascii_digit() && n != '0' => {
                                    // Get the section at index n-1
                                    let idx = n.to_digit(10).unwrap() as usize - 1;
                                    if let Some(section) = self.elf_file.sections.get(idx) {
                                        self.selected_section = Some(section.clone());
                                        self.apply_filters();
                                    }
                                }

                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }

    // Update scroll position based on selected index
    fn update_scroll(&mut self) {
        if self.filtered_symbols.is_empty() {
            self.scroll_offset = 0;
            return;
        }

        // Ensure we have the correct visible_height value
        let max_visible = std::cmp::min(self.visible_height, self.filtered_symbols.len());

        // Only scroll when reaching the edge of the view
        // For scrolling up, move as soon as selection is above view
        if self.selected_index < self.scroll_offset {
            // Need to scroll up to show selected item at top
            self.scroll_offset = self.selected_index;
        }
        // For scrolling down, wait until selection is at the last visible row
        else if self.selected_index >= self.scroll_offset + max_visible {
            // Need to scroll down just enough to show the selected item
            // This ensures the selected item is always the last visible row
            self.scroll_offset = self.selected_index - max_visible + 1;

            // But don't scroll past the end
            let max_offset = self.filtered_symbols.len().saturating_sub(max_visible);
            self.scroll_offset = std::cmp::min(self.scroll_offset, max_offset);
        }
    }

    // Search functions
    fn search_next_from_current(&mut self) {
        if self.search_input.value().is_empty() || self.filtered_symbols.is_empty() {
            return;
        }

        let search_term = self.search_input.value().to_lowercase();
        let start_idx = self.selected_index;

        // Search forward from current position
        for i in 0..self.filtered_symbols.len() {
            let idx = (start_idx + i + 1) % self.filtered_symbols.len();
            let symbol = &self.filtered_symbols[idx];

            if self.symbol_matches_search(symbol, &search_term) {
                self.selected_index = idx;
                self.last_search_match = Some(idx);
                self.update_scroll();
                return;
            }
        }
    }

    fn search_next(&mut self) {
        if self.search_input.value().is_empty() || self.filtered_symbols.is_empty() {
            return;
        }

        let search_term = self.search_input.value().to_lowercase();
        let start_idx = self.selected_index;

        // Search forward from current position
        for i in 0..self.filtered_symbols.len() {
            let idx = (start_idx + i + 1) % self.filtered_symbols.len();
            let symbol = &self.filtered_symbols[idx];

            if self.symbol_matches_search(symbol, &search_term) {
                self.selected_index = idx;
                self.last_search_match = Some(idx);
                self.update_scroll();
                return;
            }
        }
    }

    fn search_prev(&mut self) {
        if self.search_input.value().is_empty() || self.filtered_symbols.is_empty() {
            return;
        }

        let search_term = self.search_input.value().to_lowercase();
        let start_idx = self.selected_index;

        // Search backward from current position
        for i in 0..self.filtered_symbols.len() {
            let idx = if start_idx > i {
                start_idx - (i + 1)
            } else {
                self.filtered_symbols.len() - (i + 1 - start_idx)
            };

            let symbol = &self.filtered_symbols[idx];

            if self.symbol_matches_search(symbol, &search_term) {
                self.selected_index = idx;
                self.last_search_match = Some(idx);
                self.update_scroll();
                return;
            }
        }
    }

    fn symbol_matches_search(&self, symbol: &Symbol, search_term: &str) -> bool {
        symbol.name.to_lowercase().contains(search_term)
            || symbol.section.to_lowercase().contains(search_term)
            || symbol
                .source_file
                .as_ref()
                .is_some_and(|s| s.to_lowercase().contains(search_term))
    }

    // After selection changes, update scroll and check if selection is in visible area
    fn select_next(&mut self) {
        if !self.filtered_symbols.is_empty() {
            // First update the index
            self.selected_index = (self.selected_index + 1) % self.filtered_symbols.len();

            // Then update scroll position for visibility
            self.update_scroll();
        }
    }

    fn select_prev(&mut self) {
        if !self.filtered_symbols.is_empty() {
            // First update the index
            self.selected_index = if self.selected_index > 0 {
                self.selected_index - 1
            } else {
                self.filtered_symbols.len() - 1
            };

            // Then update scroll position for visibility
            self.update_scroll();
        }
    }

    fn select_page_down(&mut self) {
        if !self.filtered_symbols.is_empty() {
            // Move down by a page
            let max_idx = self.filtered_symbols.len() - 1;

            // Use max_visible rather than full visible_height
            let max_visible = std::cmp::min(self.visible_height, self.filtered_symbols.len());
            let page_size = max_visible.saturating_sub(1); // Subtract 1 to leave one line overlap

            // Update the index, but don't exceed max_idx
            self.selected_index = std::cmp::min(self.selected_index + page_size, max_idx);

            // Then update scroll position for visibility
            self.update_scroll();
        }
    }

    fn select_page_up(&mut self) {
        if !self.filtered_symbols.is_empty() {
            // Move up by a page
            // Use max_visible rather than full visible_height
            let max_visible = std::cmp::min(self.visible_height, self.filtered_symbols.len());
            let page_size = max_visible.saturating_sub(1); // Subtract 1 to leave one line overlap

            // Update the index
            self.selected_index = self.selected_index.saturating_sub(page_size);

            // Then update scroll position for visibility
            self.update_scroll();
        }
    }

    fn apply_filters(&mut self) {
        let filter_text = self.filter_input.value().to_lowercase();

        self.filtered_symbols = self
            .symbols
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
                    let source_match = symbol
                        .source_file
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
            self.selected_index = if self.filtered_symbols.is_empty() {
                0
            } else {
                self.filtered_symbols.len() - 1
            };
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

    pub fn filtered_symbols(&self) -> &[Symbol] {
        &self.filtered_symbols
    }

    pub fn visible_symbols(&self) -> &[Symbol] {
        if self.filtered_symbols.is_empty() {
            return &[];
        }

        let end = std::cmp::min(
            self.scroll_offset + self.visible_height,
            self.filtered_symbols.len(),
        );

        if self.scroll_offset < end {
            &self.filtered_symbols[self.scroll_offset..end]
        } else {
            &[]
        }
    }

    #[allow(dead_code)]
    pub fn selected_index(&self) -> usize {
        self.selected_index
    }

    #[allow(dead_code)]
    pub fn scroll_offset(&self) -> usize {
        self.scroll_offset
    }

    pub fn visible_selected_index(&self) -> usize {
        self.selected_index.saturating_sub(self.scroll_offset)
    }

    pub fn selected_symbol(&self) -> Option<&Symbol> {
        self.filtered_symbols.get(self.selected_index)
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

    pub fn search_text(&self) -> &str {
        self.search_input.value()
    }

    pub fn input_mode(&self) -> InputMode {
        self.input_mode
    }

    pub fn file_path(&self) -> String {
        self.elf_file.path().to_string_lossy().to_string()
    }

    pub fn show_help(&self) -> bool {
        self.show_help
    }

    pub fn show_details(&self) -> bool {
        self.show_details
    }

    #[allow(dead_code)]
    pub fn visible_height(&self) -> usize {
        self.visible_height
    }

    fn select_next_section(&mut self) {
        let sections_count = self.elf_file.sections.len();
        // +1 for the "All" option
        let total_options = sections_count + 1;

        if total_options > 0 {
            // Move to next index, wrapping around if needed
            self.section_select_index = (self.section_select_index + 1) % total_options;
            self.update_section_scroll();
        }
    }

    fn select_prev_section(&mut self) {
        let sections_count = self.elf_file.sections.len();
        // +1 for the "All" option
        let total_options = sections_count + 1;

        if total_options > 0 {
            // Move to previous index, wrapping around if needed
            self.section_select_index = if self.section_select_index > 0 {
                self.section_select_index - 1
            } else {
                total_options - 1
            };
            self.update_section_scroll();
        }
    }

    // Update section selection popup scroll position
    fn update_section_scroll(&mut self) {
        // Maximum number of visible items in the popup
        const VISIBLE_SECTIONS: usize = 10;

        // For scrolling up, move as soon as selection is above view
        if self.section_select_index < self.section_select_scroll {
            // Need to scroll up to show selected item
            self.section_select_scroll = self.section_select_index;
        }
        // For scrolling down, wait until selection is at the last visible row
        else if self.section_select_index >= self.section_select_scroll + VISIBLE_SECTIONS {
            // Need to scroll down to show selected item as the last visible item
            self.section_select_scroll = self.section_select_index - VISIBLE_SECTIONS + 1;

            // Calculate maximum offset
            let total_items = self.elf_file.sections.len() + 1; // +1 for "All"
            let max_offset = total_items.saturating_sub(VISIBLE_SECTIONS);
            self.section_select_scroll = std::cmp::min(self.section_select_scroll, max_offset);
        }
    }

    // Reset section_select_index to match the currently selected section
    fn update_section_select_index(&mut self) {
        // Reset scroll position
        self.section_select_scroll = 0;

        if let Some(selected) = &self.selected_section {
            // Find the index of the selected section
            for (i, section) in self.elf_file.sections.iter().enumerate() {
                if section == selected {
                    self.section_select_index = i + 1; // +1 because 0 is "All"
                    self.update_section_scroll(); // Update scroll to ensure visibility
                    return;
                }
            }
        } else {
            // "All" is selected (index 0)
            self.section_select_index = 0;
        }
    }

    pub fn section_select_index(&self) -> usize {
        self.section_select_index
    }

    pub fn section_select_scroll(&self) -> usize {
        self.section_select_scroll
    }

    // Method to get source code preview for the selected symbol
    pub fn get_source_preview(&self) -> Option<SourcePreview> {
        if let Some(symbol) = self.selected_symbol() {
            // If symbol has source file and line information
            if let (Some(file_path), Some(line_number)) = (&symbol.source_file, symbol.source_line)
            {
                // Try to read the source file
                match std::fs::read_to_string(file_path) {
                    Ok(content) => {
                        // Split into lines
                        let lines: Vec<String> = content.lines().map(String::from).collect();

                        // Line number is 1-based, but vector is 0-based
                        let line_idx = line_number.saturating_sub(1) as usize;

                        // Calculate the range to show (5 lines before and after)
                        let context_lines = 5;
                        let start_line = line_idx.saturating_sub(context_lines);
                        let end_line = std::cmp::min(line_idx + context_lines + 1, lines.len());

                        // Extract the lines with their line numbers
                        let preview_lines: Vec<(u32, String)> = (start_line..end_line)
                            .map(|idx| ((idx + 1) as u32, lines[idx].clone()))
                            .collect();

                        return Some(SourcePreview {
                            file_path: file_path.clone(),
                            line_number,
                            content: preview_lines,
                            error: None,
                        });
                    }
                    Err(e) => {
                        // Return error information
                        return Some(SourcePreview {
                            file_path: file_path.clone(),
                            line_number,
                            content: Vec::new(),
                            error: Some(format!("Error reading source file: {}", e)),
                        });
                    }
                }
            }
        }
        None
    }
}
