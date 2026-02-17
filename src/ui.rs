use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Tabs},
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
    d, Space: Toggle detail view with source code preview
    1-9: Quick select section
    
  Filtering & Searching:
    f: Filter symbols by text
    /: Search symbols
    c: Clear filter
    a: Show all sections
    S: Open section selection popup
    Enter: Filter by section of selected symbol
    
  Search Navigation:
    Ctrl+n: Find next match
    Ctrl+p: Find previous match
"#;

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Title + Info
            Constraint::Length(2), // Section tabs
            Constraint::Min(0),    // Main content
            Constraint::Length(1), // Status bar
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
        }
        InputMode::Search => {
            draw_input_popup(f, "Search", app.search_text());
        }
        InputMode::SectionSelect => {
            draw_section_select_popup(f, app);
        }
        InputMode::Normal => {
            // No popup
        }
    }

    // Draw detailed view if enabled
    if app.show_details() {
        draw_symbol_details(f, app);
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
            Span::styled(
                title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" | "),
            Span::styled(sort_info, Style::default().fg(Color::Yellow)),
            Span::raw(" | "),
            Span::styled(filter_info, Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![Span::styled(
            filter_text,
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::ITALIC),
        )]),
    ]))
    .block(title_block);

    f.render_widget(title, area);
}

fn draw_symbols_table(f: &mut Frame, app: &App, area: Rect) {
    // Recalculate visible height based on the actual available area
    // to ensure we only display what fits on the screen
    // Subtract 3 for:
    // - 1 line for table header
    // - 1 line for top border
    // - 1 line for bottom border
    let max_visible_rows = area.height.saturating_sub(3) as usize;

    let symbols = app.visible_symbols();
    // Make sure we don't display more rows than can fit in the available area
    let display_symbols = if symbols.len() > max_visible_rows {
        &symbols[0..max_visible_rows]
    } else {
        symbols
    };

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
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            Cell::from(*h).style(style)
        });

    let header = Row::new(header_cells)
        .style(Style::default().fg(Color::White))
        .height(1);

    let rows = display_symbols.iter().enumerate().map(|(i, symbol)| {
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
            Cell::from(
                symbol
                    .source_file
                    .clone()
                    .unwrap_or_else(|| "-".to_string()),
            ),
            Cell::from(
                symbol
                    .source_line
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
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
        .title(format!("Symbols ({} total)", app.filtered_symbols().len()));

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
        InputMode::SectionSelect => "[SECTION SELECT] ",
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

    let total_symbols = app.filtered_symbols().len();
    let visible_symbols = app.visible_symbols().len();

    let count_info = if total_symbols == visible_symbols {
        format!("| {} symbols ", total_symbols)
    } else {
        format!("| {}/{} symbols ", visible_symbols, total_symbols)
    };

    let info = format!(
        " {}{}{}{}| Press 'h' for help ",
        mode_indicator, filter_info, search_info, count_info
    );

    let status = Paragraph::new(info).style(Style::default().fg(Color::White).bg(Color::Blue));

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
        Span::styled(
            "0",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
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
            Span::styled(
                number.to_string(),
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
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

fn draw_symbol_details(f: &mut Frame, app: &App) {
    // Increase the height to accommodate source code preview
    let area = centered_rect(80, 20, f.size());

    // Clear the area
    f.render_widget(Clear, area);

    if let Some(symbol) = app.selected_symbol() {
        // Create a layout with two sections: details and source preview
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(9), // Symbol details
                Constraint::Min(0),    // Source preview (takes remaining space)
            ])
            .split(area);

        // Create content for symbol details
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
            Span::raw(
                symbol
                    .source_line
                    .map(|l| l.to_string())
                    .unwrap_or_else(|| "-".to_string()),
            ),
        ]));

        // Add instructions
        content.push(Line::from(""));
        content.push(Line::from(Span::styled(
            "Press 'd' or Space to close this view",
            Style::default().fg(Color::Cyan),
        )));

        let details = Paragraph::new(Text::from(content))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Symbol Details"),
            )
            .style(Style::default().fg(Color::White))
            .alignment(ratatui::layout::Alignment::Left);

        f.render_widget(details, chunks[0]);

        // Draw source preview if available
        if let Some(preview) = app.get_source_preview() {
            let mut preview_content = Vec::new();

            if let Some(error) = preview.error {
                // Show error message
                preview_content.push(Line::from(vec![
                    Span::styled(
                        "Error: ",
                        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(error, Style::default().fg(Color::Red)),
                ]));
            } else {
                // Show file path
                preview_content.push(Line::from(vec![
                    Span::styled("File: ", Style::default().fg(Color::Yellow)),
                    Span::raw(&preview.file_path),
                ]));

                // Add empty line
                preview_content.push(Line::from(""));

                // Show source code
                for (line_num, line_content) in &preview.content {
                    // Highlight the current line
                    if *line_num == preview.line_number {
                        preview_content.push(Line::from(vec![
                            Span::styled(
                                format!("{:4} ", line_num),
                                Style::default()
                                    .fg(Color::Yellow)
                                    .add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(
                                line_content,
                                Style::default()
                                    .fg(Color::Green)
                                    .add_modifier(Modifier::BOLD),
                            ),
                        ]));
                    } else {
                        preview_content.push(Line::from(vec![
                            Span::styled(
                                format!("{:4} ", line_num),
                                Style::default().fg(Color::DarkGray),
                            ),
                            Span::raw(line_content),
                        ]));
                    }
                }
            }

            let source_preview = Paragraph::new(Text::from(preview_content))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("Source Preview"),
                )
                .style(Style::default().fg(Color::White))
                .alignment(ratatui::layout::Alignment::Left);

            f.render_widget(source_preview, chunks[1]);
        }
    }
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

fn draw_section_select_popup(f: &mut Frame, app: &App) {
    let sections = app.sections();
    let selected_idx = app.section_select_index();
    let scroll_offset = app.section_select_scroll();

    // Maximum number of items to display in the popup (excluding title, borders, instructions)
    const MAX_VISIBLE_ITEMS: usize = 12;

    // Calculate popup height
    let num_sections = sections.len();
    let popup_height = std::cmp::min(num_sections + 5, MAX_VISIBLE_ITEMS + 5); // +5 for title, borders, instructions, and "All" option

    let area = centered_rect(60, popup_height as u16, f.size());

    // Clear the area
    f.render_widget(Clear, area);

    // Create the content
    let mut items = Vec::new();

    // Add scroll indicator if needed
    if scroll_offset > 0 {
        items.push(Line::from(vec![Span::styled(
            "↑ (more sections above)",
            Style::default().fg(Color::Yellow),
        )]));
    }

    // Calculate visible range
    let max_display = MAX_VISIBLE_ITEMS
        - if scroll_offset > 0 { 1 } else { 0 }
        - if scroll_offset + MAX_VISIBLE_ITEMS < num_sections + 1 {
            1
        } else {
            0
        };
    let end_idx = std::cmp::min(scroll_offset + max_display, num_sections + 1); // +1 for "All"

    // Add "All Sections" option if in visible range
    if scroll_offset == 0 {
        let all_style = if selected_idx == 0 {
            Style::default().fg(Color::Black).bg(Color::White)
        } else {
            Style::default()
        };
        items.push(Line::from(vec![Span::styled("All Sections", all_style)]));
    }

    // Add individual sections in the visible range
    for i in scroll_offset.saturating_sub(1)..end_idx.saturating_sub(1) {
        let section_idx = i + 1; // Real index (0 is "All")

        // Skip if out of bounds
        if section_idx > sections.len() {
            break;
        }

        // Skip "All" if we've already added it or scrolled past it
        if section_idx == 0 {
            continue;
        }

        let style = if section_idx == selected_idx {
            Style::default().fg(Color::Black).bg(Color::White)
        } else {
            Style::default()
        };

        if let Some(section) = sections.get(section_idx - 1) {
            // -1 because sections start at index 0
            items.push(Line::from(vec![Span::styled(section, style)]));
        }
    }

    // Add scroll indicator if there are more items below
    if scroll_offset + max_display < num_sections + 1 {
        items.push(Line::from(vec![Span::styled(
            "↓ (more sections below)",
            Style::default().fg(Color::Yellow),
        )]));
    }

    // Create the list
    let content = Paragraph::new(Text::from(items))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Select Section")
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .style(Style::default().fg(Color::White));

    f.render_widget(content, area);

    // Add instructions at the bottom
    let instructions_area = Rect {
        x: area.x,
        y: area.y + area.height - 2,
        width: area.width,
        height: 2,
    };

    let instructions = Paragraph::new(Text::from(vec![Line::from(vec![
        Span::raw("Up/Down: Navigate | "),
        Span::raw("Enter: Select | "),
        Span::raw("Esc: Cancel"),
    ])]))
    .style(Style::default().fg(Color::Yellow));

    f.render_widget(instructions, instructions_area);
}
