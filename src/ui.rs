use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Tabs},
    Frame,
};

use crate::app::{App, InputMode, SortField, SortOrder};

const HELP_TEXT: &str = r#"
Keyboard Controls:
  Navigation:
    q, Ctrl+c, Esc: Quit
    h, F1: Toggle help
    j, Down: Move selection down
    k, Up: Move selection up
    PgDown, Ctrl+d: Page down
    PgUp, Ctrl+u: Page up
    g, Home: Go to top
    G, End: Go to bottom
    
  Display:
    s: Change sort field (name, size, address, section, source)
    r: Reverse sort order
    d: Toggle detail view
    1-9: Quick select section
    
  Filtering & Searching:
    f: Filter symbols by text
    /: Search symbols
    c: Clear filter
    a: Show all sections
    Enter: Filter by section of selected symbol
    
  Search Navigation:
    Ctrl+n: Find next match
    Ctrl+p: Find previous match
"#;

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Title + Info
            Constraint::Length(2),  // Section tabs
            Constraint::Min(0),     // Main content
            Constraint::Length(1),  // Status bar
        ])
        .split(f.size());

    draw_title(f, app, chunks[0]);
    draw_section_tabs(f, app, chunks[1]);
    
    if app.show_help() {
        draw_help(f, chunks[2]);
    } else {
        draw_symbols_table(f, app, chunks[2]);
    }
    
    draw_status_bar(f, app, chunks[3]);
    
    // Draw modal dialogs on top if needed
    match app.input_mode() {
        InputMode::Filter => {
            draw_input_popup(f, "Filter", app.filter_text());
        },
        InputMode::Search => {
            draw_input_popup(f, "Search", app.search_text());
        },
        InputMode::Normal => {
            // No popup
        }
    }
    
    // Draw detailed view if enabled
    if app.show_details() {
        if let Some(symbol) = app.selected_symbol() {
            draw_symbol_details(f, symbol);
        }
    }
}

fn draw_title(f: &mut Frame, app: &App, area: Rect) {
    let title = format!(" ELFalyzer - {} ", app.file_path());
    let filter_info = if let Some(section) = app.selected_section() {
        format!("Section: {}", section)
    } else {
        "All Sections".to_string()
    };
    
    let sort_info = format!(
        "Sort by: {} ({})",
        app.sort_field().as_str(),
        match app.sort_order() {
            SortOrder::Ascending => "⬆",
            SortOrder::Descending => "⬇",
        }
    );
    
    let filter_text = if !app.filter_text().is_empty() {
        format!("Filter: {}", app.filter_text())
    } else {
        "".to_string()
    };
    
    let title_block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::White));
    
    let title = Paragraph::new(Text::from(vec![
        Line::from(vec![
            Span::styled(title, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(" | "),
            Span::styled(sort_info, Style::default().fg(Color::Yellow)),
            Span::raw(" | "),
            Span::styled(filter_info, Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled(
                filter_text,
                Style::default().fg(Color::Magenta).add_modifier(Modifier::ITALIC),
            ),
        ]),
    ]))
    .block(title_block);
    
    f.render_widget(title, area);
}

fn draw_symbols_table(f: &mut Frame, app: &App, area: Rect) {
    let symbols = app.visible_symbols();
    let selected_idx = app.visible_selected_index();
    
    let header_cells = ["Name", "Size", "Address", "Section", "Source File", "Line"]
        .iter()
        .map(|h| {
            let style = if matches!(
                (app.sort_field(), *h),
                (SortField::Name, "Name")
                    | (SortField::Size, "Size")
                    | (SortField::Address, "Address")
                    | (SortField::Section, "Section")
                    | (SortField::SourceFile, "Source File")
            ) {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            
            Cell::from(*h).style(style)
        });
    
    let header = Row::new(header_cells)
        .style(Style::default().fg(Color::White))
        .height(1);
    
    let rows = symbols.iter().enumerate().map(|(i, symbol)| {
        let style = if i == selected_idx {
            Style::default().fg(Color::Black).bg(Color::White)
        } else {
            Style::default().fg(Color::White)
        };
        
        let size_formatted = format_size(symbol.size);
        let address_formatted = format!("0x{:x}", symbol.address);
        
        let cells = vec![
            Cell::from(symbol.name.clone()),
            Cell::from(size_formatted),
            Cell::from(address_formatted),
            Cell::from(symbol.section.clone()),
            Cell::from(symbol.source_file.clone().unwrap_or_else(|| "-".to_string())),
            Cell::from(symbol.source_line.map(|l| l.to_string()).unwrap_or_else(|| "-".to_string())),
        ];
        
        Row::new(cells).style(style).height(1)
    });
    
    let widths = [
        Constraint::Percentage(30),
        Constraint::Length(10),
        Constraint::Length(12),
        Constraint::Length(10),
        Constraint::Percentage(30),
        Constraint::Length(8),
    ];
    
    let block = Block::default()
        .borders(Borders::ALL)
        .title(format!("Symbols ({} total)", app.symbols().len()));
    
    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .highlight_style(Style::default().add_modifier(Modifier::BOLD))
        .column_spacing(1);
    
    f.render_widget(table, area);
}

fn draw_help(f: &mut Frame, area: Rect) {
    let help = Paragraph::new(HELP_TEXT)
        .block(Block::default().borders(Borders::ALL).title("Help"))
        .style(Style::default().fg(Color::White));
    
    f.render_widget(help, area);
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let mode_indicator = match app.input_mode() {
        InputMode::Normal => "",
        InputMode::Filter => "[FILTER] ",
        InputMode::Search => "[SEARCH] ",
    };
    
    let filter_info = if !app.filter_text().is_empty() {
        format!("| Filter: {} ", app.filter_text())
    } else {
        String::new()
    };
    
    let search_info = if !app.search_text().is_empty() {
        format!("| Search: {} ", app.search_text())
    } else {
        String::new()
    };
    
    let total_symbols = app.symbols().len();
    let visible_symbols = app.visible_symbols().len();
    
    let count_info = if total_symbols == visible_symbols {
        format!("| {} symbols ", total_symbols)
    } else {
        format!("| {}/{} symbols ", visible_symbols, total_symbols)
    };
    
    let info = format!(
        " {}{}{}{}| Press 'h' for help ",
        mode_indicator,
        filter_info,
        search_info,
        count_info
    );
    
    let status = Paragraph::new(info)
        .style(Style::default().fg(Color::White).bg(Color::Blue));
    
    f.render_widget(status, area);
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

fn draw_section_tabs(f: &mut Frame, app: &App, area: Rect) {
    let sections = app.sections();
    if sections.is_empty() {
        return;
    }

    // Display the first 9 sections with numbers 1-9
    let max_display = std::cmp::min(sections.len(), 9);
    let mut tab_titles: Vec<Line> = Vec::with_capacity(max_display + 1);
    
    // Add "All" tab
    let all_style = if app.selected_section().is_none() {
        Style::default().fg(Color::Black).bg(Color::White)
    } else {
        Style::default()
    };
    tab_titles.push(Line::from(vec![
        Span::styled("0", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw(":"),
        Span::styled("All", all_style),
    ]));
    
    // Add section tabs with numbers
    for (i, section) in sections.iter().take(max_display).enumerate() {
        let number = i + 1;
        let section_style = if let Some(selected) = app.selected_section() {
            if selected == section {
                Style::default().fg(Color::Black).bg(Color::White)
            } else {
                Style::default()
            }
        } else {
            Style::default()
        };
        
        tab_titles.push(Line::from(vec![
            Span::styled(number.to_string(), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":"),
            Span::styled(section.clone(), section_style),
        ]));
    }
    
    let tabs = Tabs::new(tab_titles)
        .block(Block::default().borders(Borders::ALL).title("Sections"))
        .style(Style::default())
        .highlight_style(Style::default().fg(Color::Black).bg(Color::White))
        .divider(Span::raw(" | "));
    
    f.render_widget(tabs, area);
}

fn draw_input_popup(f: &mut Frame, title: &str, input_text: &str) {
    let area = centered_rect(60, 3, f.size());
    
    // Clear the area
    f.render_widget(Clear, area);
    
    // Create the popup
    let input = Paragraph::new(input_text)
        .style(Style::default().fg(Color::Yellow))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("{} (press Enter to apply, Esc to cancel)", title))
                .border_style(Style::default().fg(Color::Magenta)),
        );
    
    // Show cursor at end of input
    f.set_cursor(
        area.x + input_text.len() as u16 + 1, // +1 for border
        area.y + 1,
    );
    
    f.render_widget(input, area);
}

fn draw_symbol_details(f: &mut Frame, symbol: &crate::elf::Symbol) {
    let area = centered_rect(80, 12, f.size());
    
    // Clear the area
    f.render_widget(Clear, area);
    
    // Create content
    let mut content = Vec::new();
    
    content.push(Line::from(vec![
        Span::styled("Name: ", Style::default().fg(Color::Yellow)),
        Span::raw(&symbol.name),
    ]));
    
    content.push(Line::from(vec![
        Span::styled("Size: ", Style::default().fg(Color::Yellow)),
        Span::raw(format_size(symbol.size)),
    ]));
    
    content.push(Line::from(vec![
        Span::styled("Address: ", Style::default().fg(Color::Yellow)),
        Span::raw(format!("0x{:x}", symbol.address)),
    ]));
    
    content.push(Line::from(vec![
        Span::styled("Section: ", Style::default().fg(Color::Yellow)),
        Span::raw(&symbol.section),
    ]));
    
    content.push(Line::from(vec![
        Span::styled("Source File: ", Style::default().fg(Color::Yellow)),
        Span::raw(symbol.source_file.as_deref().unwrap_or("-")),
    ]));
    
    content.push(Line::from(vec![
        Span::styled("Source Line: ", Style::default().fg(Color::Yellow)),
        Span::raw(symbol.source_line.map(|l| l.to_string()).unwrap_or_else(|| "-".to_string())),
    ]));
    
    // Add empty line
    content.push(Line::from(""));
    
    // Add instructions
    content.push(Line::from(Span::styled(
        "Press 'd' to close this view",
        Style::default().fg(Color::Cyan),
    )));
    
    let details = Paragraph::new(Text::from(content))
        .block(Block::default().borders(Borders::ALL).title("Symbol Details"))
        .style(Style::default().fg(Color::White))
        .alignment(ratatui::layout::Alignment::Left);
    
    f.render_widget(details, area);
}

/// Helper function to create a centered rect using up certain percentage of the available rect
fn centered_rect(percent_x: u16, height: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - height) / 2),
            Constraint::Length(height),
            Constraint::Percentage((100 - height) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}