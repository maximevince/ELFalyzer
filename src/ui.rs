use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
    Frame,
};

use crate::app::{App, SortField, SortOrder};

const HELP_TEXT: &str = r#"
Keyboard Controls:
  q, Ctrl+c: Quit
  h: Toggle help
  j, Down: Move selection down
  k, Up: Move selection up
  s: Change sort field
  r: Reverse sort order
  f: Filter symbols by text
  c: Clear filter
  a: Show all sections
  Enter: Filter by section of selected symbol
"#;

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Title + Info
            Constraint::Min(0),     // Main content
            Constraint::Length(1),  // Status bar
        ])
        .split(f.size());

    draw_title(f, app, chunks[0]);
    
    if app.show_help() {
        draw_help(f, chunks[1]);
    } else {
        draw_symbols_table(f, app, chunks[1]);
    }
    
    draw_status_bar(f, app, chunks[2]);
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
    let symbols = app.symbols();
    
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
        let style = if i == app.selected_index() {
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
    
    let table = Table::new(rows, widths)
        .header(header)
        .block(Block::default().borders(Borders::ALL).title("Symbols"))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD))
        .column_spacing(1);
    
    if app.is_filter_editing() {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(0),
                Constraint::Length(3),
            ])
            .split(area);
        
        f.render_widget(table, chunks[0]);
        
        // Render filter input box
        let filter_input = Paragraph::new(app.filter_text())
            .style(Style::default().fg(Color::Yellow))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Filter (press Enter to apply, Esc to cancel)")
                    .border_style(Style::default().fg(Color::Magenta)),
            );
        f.render_widget(filter_input, chunks[1]);
    } else {
        f.render_widget(table, area);
    }
}

fn draw_help(f: &mut Frame, area: Rect) {
    let help = Paragraph::new(HELP_TEXT)
        .block(Block::default().borders(Borders::ALL).title("Help"))
        .style(Style::default().fg(Color::White));
    
    f.render_widget(help, area);
}

fn draw_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let info = format!(
        " {} symbols | Press 'h' for help ",
        app.symbols().len()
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