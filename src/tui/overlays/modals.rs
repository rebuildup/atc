//! Modal overlays: Join contest, Submit confirmation, Doctor
//! diagnostics, and keybinding help. All are centered boxes rendered
//! above the dashboard; `input.rs` owns their key handling.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

use crate::tui::overlays::palette::centered_rect;
use crate::tui::state::AppState;
use crate::tui::theme::Theme;

/// Shared chrome: clear + bordered elevated panel with a title.
fn panel(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    title: &str,
    w: u16,
    h: u16,
) -> Rect {
    let rect = centered_rect(area, area.width.saturating_sub(8).min(w).max(30), h);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border_focus())
        .style(ratatui::style::Style::default().bg(theme.bg_elevated))
        .title(Span::styled(format!(" {title} "), theme.primary()));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let _ = state;
    inner
}

/// Join modal (`J`): contest/problem id text input plus a fetch
/// language (`Tab` cycles; `None` = the workspace default runtime).
pub(crate) fn render_join(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let crate::tui::state::Overlay::Join { input, language } = &state.overlay else {
        return;
    };
    let inner = panel(frame, area, state, theme, "join", 64, 10);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);
    let language_text = language.map_or_else(
        || "default (workspace runtime)".to_owned(),
        |runtime| format!("{} ({})", runtime.as_str(), runtime.label()),
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::from(vec![
                Span::styled(" contest or problem: ", theme.secondary()),
                Span::styled(format!("> {input}"), theme.primary()),
                Span::styled("▌", theme.accent()),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled(" language: ", theme.secondary()),
                Span::styled(language_text, theme.primary()),
                Span::styled("  (tab to cycle)", theme.muted()),
            ]),
            Line::styled(
                " e.g. abc351 (contest) or abc351_a (task)".to_owned(),
                theme.muted(),
            ),
        ]),
        rows[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " Enter: join · Esc: cancel ".to_owned(),
            theme.muted(),
        )))
        .alignment(Alignment::Center),
        rows[2],
    );
}

/// Submit confirmation displays the pinned target and resolved Rust option.
pub(crate) fn render_submit(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    plan: &crate::commands::submit::SubmitPlan,
) {
    let inner = panel(frame, area, state, theme, "submit", 76, 14);
    let rows = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    let mut lines = vec![
        Line::styled(
            plan.problem.key(),
            theme.primary().add_modifier(Modifier::BOLD),
        ),
        Line::styled(
            format!(
                "{} · {}",
                plan.runtime.as_str(),
                plan.problem.source_path_for(plan.runtime).display()
            ),
            theme.secondary(),
        ),
        Line::styled(
            format!("{} (ID {})", plan.language.name, plan.language.id),
            theme.primary(),
        ),
        Line::styled(plan.parity_status(), theme.muted()),
    ];
    if plan.requires_browser {
        lines.push(Line::styled(
            "official form requires browser auth: the browser form is prepared \
             and verified, but you submit it yourself — nothing is sent by atc",
            ratatui::style::Style::default().fg(ratatui::style::Color::Yellow),
        ));
    }
    let status = plan.test.text();
    if state.confirmation_changed {
        lines.push(Line::styled(
            "UNVERIFIED: source or tests changed. Esc: reopen submit.",
            theme.accent(),
        ));
    } else if plan.warn_on_test && !plan.test.passed() {
        lines.push(Line::styled(
            format!("{status} (submit_require_pass)"),
            ratatui::style::Style::default().fg(ratatui::style::Color::Yellow),
        ));
    } else {
        lines.push(Line::styled(status, theme.secondary()));
    }
    if let Some(test) = state
        .results
        .get(&plan.problem.key())
        .and_then(|r| r.selected_test(&plan.problem))
    {
        let passed = test.cases.iter().filter(|c| c.pass).count();
        lines.push(Line::styled(
            format!("Previous run: {passed}/{} passed", test.cases.len()),
            theme.muted(),
        ));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), rows[0]);
    let footer = if plan.requires_browser {
        "Enter/y: prepare the official form in the browser · Esc/n: cancel"
    } else {
        "Enter/y: submit to AtCoder · Esc/n: cancel"
    };
    frame.render_widget(
        Paragraph::new(footer)
            .alignment(Alignment::Center)
            .style(theme.muted()),
        rows[1],
    );
}

/// Keeps the recovery instructions visible until dismissed.
pub(crate) fn render_submit_feedback(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    message: &str,
    can_open: bool,
) {
    let inner = panel(frame, area, state, theme, "submit", 80, 15);
    let rows = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    frame.render_widget(
        Paragraph::new(message)
            .style(theme.primary())
            .wrap(Wrap { trim: true }),
        rows[0],
    );
    let actions = if can_open {
        "o: open official page · Esc: close"
    } else {
        "Esc: close"
    };
    frame.render_widget(
        Paragraph::new(actions).alignment(Alignment::Center),
        rows[1],
    );
}

/// Variant picker (`v` / rail badge): one row per available runtime
/// with its last local-test verdict; Enter persists the choice.
pub(crate) fn render_variant_picker(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
) {
    let crate::tui::state::Overlay::VariantPicker {
        problem,
        index,
        rows,
        current,
    } = &state.overlay
    else {
        return;
    };
    let inner = panel(frame, area, state, theme, "variant", 64, 12);
    let rows_layout = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    let mut lines = vec![Line::styled(problem.clone(), theme.primary())];
    if rows.is_empty() {
        lines.push(Line::styled(
            " no answer variants available".to_owned(),
            theme.muted(),
        ));
    }
    for (i, row) in rows.iter().enumerate() {
        let selected = i == *index;
        let is_current = current.is_some_and(|rt| rt == row.runtime);
        let marker = if selected { "▎" } else { " " };
        let source = state
            .problems
            .iter()
            .find(|p| p.key() == *problem)
            .map(|p| {
                p.source_path_for(row.runtime)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let badge_style = match row.badge.as_str() {
            "PASS" | "PASS*" => theme.primary(),
            "—" => theme.muted(),
            _ => ratatui::style::Style::default().fg(ratatui::style::Color::Yellow),
        };
        let state_marker = if !row.created {
            "  (new — enter fetches)"
        } else if is_current {
            "  (current)"
        } else {
            ""
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{marker} "), theme.accent()),
            Span::styled(
                format!(" {:<7} {:<9}", row.runtime.as_str(), row.runtime.label()),
                if selected {
                    theme.selected()
                } else {
                    theme.primary()
                },
            ),
            Span::styled(format!("{source:<10}"), theme.muted()),
            Span::styled(format!(" {}", row.badge), badge_style),
            Span::styled(state_marker.to_owned(), theme.muted()),
        ]));
    }
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        rows_layout[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " ↑↓ move · enter select/fetch · esc close ".to_owned(),
            theme.muted(),
        )))
        .alignment(Alignment::Center),
        rows_layout[1],
    );
}

/// Doctor diagnostics modal: rows pushed by the `Job::Doctor`
/// worker via `UiMsg::DoctorDone`.
pub(crate) fn render_doctor(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let inner = panel(frame, area, state, theme, "doctor", 76, 18);
    let mut lines = Vec::new();
    match &state.doctor_checks {
        None => {
            lines.push(Line::styled(
                format!(
                    " {} running diagnostics…",
                    crate::tui::widgets::spinner_frame(state.tick)
                ),
                theme.muted(),
            ));
        }
        Some(checks) => {
            for check in checks {
                let (mark, style) = match check.status.as_str() {
                    "ok" => ("✓", theme.primary()),
                    "warn" => (
                        "!",
                        ratatui::style::Style::default().fg(ratatui::style::Color::Yellow),
                    ),
                    _ => (
                        "✗",
                        ratatui::style::Style::default().fg(ratatui::style::Color::Red),
                    ),
                };
                lines.push(Line::from(vec![
                    Span::styled(format!(" {mark} "), style),
                    Span::styled(format!("{:<22}", check.name), theme.primary()),
                    Span::styled(check.detail.clone(), theme.secondary()),
                ]));
            }
        }
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

/// Preview the selected contest's Rust settings before confirmation.
pub(crate) fn render_rust_update(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    result: Option<&Result<crate::rust_env::update::Report, String>>,
    scroll: u16,
) {
    let inner = panel(
        frame,
        area,
        state,
        theme,
        "contest Rust environment",
        80,
        21,
    );
    let text = match result {
        Some(Ok(report)) => report.lines().join("\n"),
        Some(Err(error)) => error.clone(),
        None => "Checking contest Rust files…".to_owned(),
    };
    let max_scroll = text.lines().count().saturating_sub(1);
    let visible = text
        .lines()
        .skip(usize::from(scroll).min(max_scroll))
        .map(Line::from)
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(visible).wrap(Wrap { trim: false }), inner);
}

/// Keybinding help overlay (`?`).
pub(crate) fn render_help(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let inner = panel(frame, area, state, theme, "keys", 60, 20);
    let rows: &[(&str, &str)] = &[
        ("↑ ↓  j k  PgUp PgDn", "select problem / scroll"),
        ("a", "toggle auto-follow"),
        ("Enter Space", "expand/collapse case I/O"),
        ("t", "run tests on selected problem"),
        ("s", "submit selected problem (confirm)"),
        ("r", "refresh cases (get)"),
        ("o", "open problem page in browser"),
        ("v", "pick answer variant (badge click too)"),
        ("e", "open answer source in editor"),
        ("J", "join contest/problem"),
        ("l / L", "login / logout"),
        ("d", "doctor diagnostics"),
        (",", "settings"),
        ("^P  :", "command palette"),
        ("Ctrl+U / Ctrl+D", "scroll inspector"),
        ("wheel", "scroll inspector / rail"),
        ("q  Ctrl+C", "quit"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(keys, desc)| {
            Line::from(vec![
                Span::styled(format!(" {keys:<18}"), theme.accent()),
                Span::styled((*desc).to_owned(), theme.secondary()),
            ])
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::styled(
        " activities + results sync live from .atc/ — CLI and TUI jobs are identical".to_owned(),
        theme.muted(),
    ));
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}
