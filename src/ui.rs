//! UI rendering for the TUI

use ratatui::{
    prelude::*,
    widgets::*,
};

use crate::app::{App, Tab, Popup};

/// Main color scheme
const HIGHLIGHT_COLOR: Color = Color::Rgb(0, 188, 212); // Cyan
const ACCENT_COLOR: Color = Color::Rgb(255, 152, 0);    // Orange
const SUCCESS_COLOR: Color = Color::Rgb(76, 175, 80);   // Green
const ERROR_COLOR: Color = Color::Rgb(244, 67, 54);     // Red
const BG_DARK: Color = Color::Rgb(18, 18, 18);
const BG_PANEL: Color = Color::Rgb(30, 30, 30);

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Background
    frame.render_widget(
        Block::default().style(Style::default().bg(BG_DARK)),
        area,
    );

    // Main layout
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Header/tabs
            Constraint::Min(0),     // Main content
            Constraint::Length(3),  // Status bar
        ])
        .split(area);

    draw_header(frame, app, chunks[0]);
    draw_main_content(frame, app, chunks[1]);
    draw_status_bar(frame, app, chunks[2]);

    // Draw popup if active
    if !matches!(app.popup, Popup::None) {
        draw_popup(frame, app, area);
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let tabs: Vec<Line> = Tab::all()
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let style = if *tab == app.current_tab {
                Style::default().fg(HIGHLIGHT_COLOR).bold()
            } else {
                Style::default().fg(Color::Gray)
            };
            Line::from(format!(" {} {} ", i + 1, tab.name())).style(style)
        })
        .collect();

    let tabs_widget = Tabs::new(tabs)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(" APS Terminal UI ")
                .title_style(Style::default().fg(ACCENT_COLOR).bold())
                .style(Style::default().bg(BG_PANEL))
        )
        .select(Tab::all().iter().position(|t| *t == app.current_tab).unwrap_or(0))
        .highlight_style(Style::default().fg(HIGHLIGHT_COLOR).bold())
        .divider(" │ ");

    frame.render_widget(tabs_widget, area);
}

fn draw_main_content(frame: &mut Frame, app: &App, area: Rect) {
    match app.current_tab {
        Tab::Auth => draw_auth_tab(frame, app, area),
        Tab::Buckets => draw_buckets_tab(frame, app, area),
        Tab::Objects => draw_objects_tab(frame, app, area),
        Tab::Hubs => draw_hubs_tab(frame, app, area),
        Tab::Translation => draw_translation_tab(frame, app, area),
        Tab::Help => draw_help_tab(frame, area),
    }
}

fn draw_auth_tab(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(8),
            Constraint::Length(10),
            Constraint::Min(0),
        ])
        .split(area);

    // 2-legged status
    let two_leg_status = if app.is_2leg_authenticated {
        Span::styled("✓ Authenticated", Style::default().fg(SUCCESS_COLOR))
    } else {
        Span::styled("✗ Not tested", Style::default().fg(Color::Gray))
    };

    let two_leg_block = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::raw("  Status: "),
            two_leg_status,
        ]),
        Line::from(""),
        Line::from("  Client ID: ").style(Style::default().fg(Color::Gray)),
        Line::from(format!("  {}...", &app.config.client_id[..20.min(app.config.client_id.len())])),
        Line::from(""),
        Line::from("  Press [t] to test authentication").style(Style::default().fg(Color::DarkGray)),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" 2-Legged (Client Credentials) ")
            .title_style(Style::default().fg(ACCENT_COLOR))
            .style(Style::default().bg(BG_PANEL))
    );
    frame.render_widget(two_leg_block, chunks[0]);

    // 3-legged status
    let three_leg_status = if app.is_3leg_authenticated {
        Span::styled("✓ Logged in", Style::default().fg(SUCCESS_COLOR))
    } else {
        Span::styled("✗ Not logged in", Style::default().fg(Color::Gray))
    };

    let user_info = if let Some(ref name) = app.user_name {
        format!("  User: {}", name)
    } else {
        "  User: -".to_string()
    };

    let three_leg_block = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::raw("  Status: "),
            three_leg_status,
        ]),
        Line::from(""),
        Line::from(user_info).style(Style::default().fg(Color::White)),
        Line::from(""),
        Line::from("  Press [l] to login, [o] to logout").style(Style::default().fg(Color::DarkGray)),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" 3-Legged (User Login) ")
            .title_style(Style::default().fg(ACCENT_COLOR))
            .style(Style::default().bg(BG_PANEL))
    );
    frame.render_widget(three_leg_block, chunks[1]);
}

fn draw_buckets_tab(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(100)])
        .margin(1)
        .split(area);

    let items: Vec<ListItem> = app.buckets
        .iter()
        .enumerate()
        .map(|(i, bucket)| {
            let style = if i == app.bucket_selected {
                Style::default().fg(HIGHLIGHT_COLOR).bg(Color::Rgb(40, 40, 40))
            } else {
                Style::default().fg(Color::White)
            };
            
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:<35}", truncate(&bucket.key, 35)), style),
                Span::styled(format!(" {:<12}", bucket.policy), style.fg(Color::Gray)),
                Span::styled(format!(" {:<6}", bucket.region), style.fg(ACCENT_COLOR)),
                Span::styled(format!(" {}", bucket.created), style.fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let header = Line::from(vec![
        Span::styled(format!(" {:<35}", "Bucket Key"), Style::default().fg(Color::Gray).bold()),
        Span::styled(format!(" {:<12}", "Policy"), Style::default().fg(Color::Gray).bold()),
        Span::styled(format!(" {:<6}", "Region"), Style::default().fg(Color::Gray).bold()),
        Span::styled(" Created", Style::default().fg(Color::Gray).bold()),
    ]);

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(format!(" Buckets ({}) ", app.buckets.len()))
                .title_style(Style::default().fg(ACCENT_COLOR))
                .style(Style::default().bg(BG_PANEL))
        )
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    // Render header and list
    let inner = chunks[0].inner(Margin::new(1, 1));
    let list_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(inner);

    frame.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(format!(" Buckets ({}) - [r]efresh [c]reate [d]elete [Enter] open ", app.buckets.len()))
            .title_style(Style::default().fg(ACCENT_COLOR))
            .style(Style::default().bg(BG_PANEL)),
        chunks[0],
    );
    frame.render_widget(Paragraph::new(header), list_chunks[0]);
    frame.render_widget(list, list_chunks[1]);
}

fn draw_objects_tab(frame: &mut Frame, app: &App, area: Rect) {
    let bucket_name = app.current_bucket.as_deref().unwrap_or("No bucket selected");
    
    let items: Vec<ListItem> = app.objects
        .iter()
        .enumerate()
        .map(|(i, obj)| {
            let style = if i == app.object_selected {
                Style::default().fg(HIGHLIGHT_COLOR).bg(Color::Rgb(40, 40, 40))
            } else {
                Style::default().fg(Color::White)
            };
            
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:<45}", truncate(&obj.key, 45)), style),
                Span::styled(format!(" {:>12}", format_size(obj.size)), style.fg(Color::Gray)),
                Span::styled(format!("  {}", &obj.sha1[..8]), style.fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(format!(" Objects in '{}' ({}) - [r]efresh [d]elete [Esc] back ", bucket_name, app.objects.len()))
                .title_style(Style::default().fg(ACCENT_COLOR))
                .style(Style::default().bg(BG_PANEL))
        )
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_widget(list, area.inner(Margin::new(1, 1)));
}

fn draw_hubs_tab(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .margin(1)
        .split(area);

    // Hubs list
    let hub_items: Vec<ListItem> = app.hubs
        .iter()
        .enumerate()
        .map(|(i, hub)| {
            let style = if i == app.hub_selected {
                Style::default().fg(HIGHLIGHT_COLOR).bg(Color::Rgb(40, 40, 40))
            } else {
                Style::default().fg(Color::White)
            };
            
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {}", truncate(&hub.name, 40)), style),
            ]))
        })
        .collect();

    let hubs_list = List::new(hub_items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(format!(" Hubs ({}) - [r]efresh [Enter] select ", app.hubs.len()))
                .title_style(Style::default().fg(ACCENT_COLOR))
                .style(Style::default().bg(BG_PANEL))
        );
    frame.render_widget(hubs_list, chunks[0]);

    // Projects list
    let project_items: Vec<ListItem> = app.projects
        .iter()
        .enumerate()
        .map(|(i, proj)| {
            let style = if i == app.project_selected {
                Style::default().fg(HIGHLIGHT_COLOR).bg(Color::Rgb(40, 40, 40))
            } else {
                Style::default().fg(Color::White)
            };
            
            ListItem::new(format!(" {}", truncate(&proj.name, 40))).style(style)
        })
        .collect();

    let projects_list = List::new(project_items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(format!(" Projects ({}) ", app.projects.len()))
                .title_style(Style::default().fg(ACCENT_COLOR))
                .style(Style::default().bg(BG_PANEL))
        );
    frame.render_widget(projects_list, chunks[1]);

    // Show message if not authenticated
    if !app.is_3leg_authenticated {
        let msg = Paragraph::new("Login required to access Hubs")
            .style(Style::default().fg(Color::Yellow))
            .alignment(Alignment::Center);
        frame.render_widget(msg, centered_rect(50, 10, area));
    }
}

fn draw_translation_tab(frame: &mut Frame, _app: &App, area: Rect) {
    let content = Paragraph::new(vec![
        Line::from(""),
        Line::from("  Model Derivative / Translation").style(Style::default().fg(ACCENT_COLOR).bold()),
        Line::from(""),
        Line::from("  Coming soon...").style(Style::default().fg(Color::Gray)),
        Line::from(""),
        Line::from("  This feature will allow you to:"),
        Line::from("  • Start translation jobs"),
        Line::from("  • Check translation status"),
        Line::from("  • View manifests and derivatives"),
    ])
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(" Translation ")
            .title_style(Style::default().fg(ACCENT_COLOR))
            .style(Style::default().bg(BG_PANEL))
    );
    frame.render_widget(content, area.inner(Margin::new(1, 1)));
}

fn draw_help_tab(frame: &mut Frame, area: Rect) {
    let help_text = vec![
        Line::from(""),
        Line::from("  Keyboard Shortcuts").style(Style::default().fg(ACCENT_COLOR).bold()),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Tab/1-6  ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Switch between tabs"),
        ]),
        Line::from(vec![
            Span::styled("  r        ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Refresh current view"),
        ]),
        Line::from(vec![
            Span::styled("  j/k ↑/↓  ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Navigate up/down"),
        ]),
        Line::from(vec![
            Span::styled("  Enter    ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Select/Open item"),
        ]),
        Line::from(vec![
            Span::styled("  c        ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Create new item"),
        ]),
        Line::from(vec![
            Span::styled("  d/Del    ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Delete item"),
        ]),
        Line::from(vec![
            Span::styled("  Esc      ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Go back / Cancel"),
        ]),
        Line::from(vec![
            Span::styled("  q/Ctrl+C ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Quit application"),
        ]),
        Line::from(""),
        Line::from("  Auth Tab").style(Style::default().fg(ACCENT_COLOR).bold()),
        Line::from(vec![
            Span::styled("  t        ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Test 2-legged auth"),
        ]),
        Line::from(vec![
            Span::styled("  l        ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Login (3-legged OAuth)"),
        ]),
        Line::from(vec![
            Span::styled("  o        ", Style::default().fg(HIGHLIGHT_COLOR)),
            Span::raw("Logout"),
        ]),
    ];

    let help = Paragraph::new(help_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(" Help ")
                .title_style(Style::default().fg(ACCENT_COLOR))
                .style(Style::default().bg(BG_PANEL))
        );
    frame.render_widget(help, area.inner(Margin::new(1, 1)));
}

fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let auth_status = if app.is_2leg_authenticated && app.is_3leg_authenticated {
        Span::styled(" ● 2L+3L ", Style::default().fg(SUCCESS_COLOR))
    } else if app.is_2leg_authenticated {
        Span::styled(" ● 2L ", Style::default().fg(SUCCESS_COLOR))
    } else if app.is_3leg_authenticated {
        Span::styled(" ● 3L ", Style::default().fg(ACCENT_COLOR))
    } else {
        Span::styled(" ○ ", Style::default().fg(Color::Gray))
    };

    let status = Paragraph::new(Line::from(vec![
        auth_status,
        Span::styled("│ ", Style::default().fg(Color::DarkGray)),
        Span::raw(&app.status_message),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .style(Style::default().bg(BG_PANEL))
    );
    frame.render_widget(status, area);
}

fn draw_popup(frame: &mut Frame, app: &App, area: Rect) {
    let popup_area = centered_rect(60, 40, area);
    
    // Clear background
    frame.render_widget(Clear, popup_area);

    match &app.popup {
        Popup::Message { title, message } => {
            let popup = Paragraph::new(vec![
                Line::from(""),
                Line::from(message.as_str()),
                Line::from(""),
                Line::from("Press Enter or Esc to close").style(Style::default().fg(Color::DarkGray)),
            ])
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(HIGHLIGHT_COLOR))
                    .title(format!(" {} ", title))
                    .title_style(Style::default().fg(ACCENT_COLOR).bold())
                    .style(Style::default().bg(BG_PANEL))
            );
            frame.render_widget(popup, popup_area);
        }
        Popup::Confirm { message, .. } => {
            let popup = Paragraph::new(vec![
                Line::from(""),
                Line::from(message.as_str()),
                Line::from(""),
                Line::from(vec![
                    Span::styled("[y]es", Style::default().fg(SUCCESS_COLOR)),
                    Span::raw("  "),
                    Span::styled("[n]o", Style::default().fg(ERROR_COLOR)),
                ]),
            ])
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(ACCENT_COLOR))
                    .title(" Confirm ")
                    .title_style(Style::default().fg(ACCENT_COLOR).bold())
                    .style(Style::default().bg(BG_PANEL))
            );
            frame.render_widget(popup, popup_area);
        }
        Popup::CreateBucket { key, policy, region } => {
            let policies = ["transient", "temporary", "persistent"];
            let regions = ["US", "EMEA"];
            
            let popup = Paragraph::new(vec![
                Line::from(""),
                Line::from(vec![
                    Span::raw("  Bucket Key: "),
                    Span::styled(key.as_str(), Style::default().fg(HIGHLIGHT_COLOR)),
                    Span::styled("_", Style::default().fg(HIGHLIGHT_COLOR).add_modifier(Modifier::SLOW_BLINK)),
                ]),
                Line::from(""),
                Line::from(format!("  Policy: {}", policies[*policy])),
                Line::from(format!("  Region: {}", regions[*region])),
                Line::from(""),
                Line::from("  Press Enter to create, Esc to cancel").style(Style::default().fg(Color::DarkGray)),
            ])
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(HIGHLIGHT_COLOR))
                    .title(" Create Bucket ")
                    .title_style(Style::default().fg(ACCENT_COLOR).bold())
                    .style(Style::default().bg(BG_PANEL))
            );
            frame.render_widget(popup, popup_area);
        }
        Popup::Loading { message } => {
            let popup = Paragraph::new(vec![
                Line::from(""),
                Line::from(message.as_str()),
                Line::from(""),
            ])
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Gray))
                    .title(" Loading ")
                    .style(Style::default().bg(BG_PANEL))
            );
            frame.render_widget(popup, popup_area);
        }
        _ => {}
    }
}

/// Helper function to create a centered rect
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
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

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

