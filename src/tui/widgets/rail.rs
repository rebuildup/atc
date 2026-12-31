//! Problem rail / matrix: one row per joined problem with semantic
//! verdict pills, a mini pass gauge, save age, and live job pills.
//! Rendering is driven by the resolved [`Breakpoint`] — the same
//! value [`crate::tui::layout::Rects::rail_row_at`] uses for mouse
//! hit-testing, so clicks always land on the row they show.
//!
//! Rows display the directory `label`; all state lookups (results,
//! live activities, `src/<label>.rs` mtimes) key on the canonical
//! `contest/task` problem key.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};

use crate::activity::results::TestStatus;
use crate::tui::layout::{Breakpoint, rail_header_rows};
use crate::tui::state::AppState;
use crate::tui::theme::Theme;
use crate::tui::widgets::{adaptive_slot, ago, elapsed_secs, live_pill, pill};
use crate::workspace::ProblemRef;

/// Renders the rail panel for the resolved breakpoint. Variant
/// badge hit rects `(rect, problem index)` are appended to `hits`
/// for mouse dispatch (design doc §0.6).
pub(crate) fn render(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    theme: &Theme,
    bp: Breakpoint,
    hits: &mut Vec<(Rect, usize)>,
) {
    if area.is_empty() {
        return;
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border_muted())
        .style(Style::default().bg(theme.bg_surface));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    if state.problems.is_empty() {
        frame.render_widget(
            Paragraph::new(" no joined problems — J: join  ^P: palette").style(theme.muted()),
            inner,
        );
        return;
    }
    if state.visible_len() == 0 {
        frame.render_widget(
            Paragraph::new(format!(
                " no problems in {} — c: contests",
                state.active_contest.as_deref().unwrap_or("?")
            ))
            .style(theme.muted()),
            inner,
        );
        return;
    }

    // Split off the fixed column-header row (wide/medium only); the
    // remaining inner rows scroll through problem lines.
    let header_rows = rail_header_rows(bp);
    let (head, body) = if header_rows > 0 && inner.height > 1 {
        let head = Rect { height: 1, ..inner };
        let body = Rect {
            y: inner.y + 1,
            height: inner.height - 1,
            ..inner
        };
        (Some(head), body)
    } else {
        (None, inner)
    };
    if let Some(head) = head {
        frame.render_widget(Paragraph::new(header_line(state, theme)), head);
    }

    let label_w = label_width(state);
    let rows: Vec<RailRow> = match bp {
        Breakpoint::Wide | Breakpoint::Medium => problem_rows(state, theme, label_w, true),
        _ => problem_rows(state, theme, label_w, false),
    };
    let visible = usize::from(body.height);
    let start = state.rail_scroll.min(rows.len().saturating_sub(visible));
    let end = (start + visible).min(rows.len());
    for (offset, row) in rows[start..end].iter().enumerate() {
        if let Some(badge) = &row.badge {
            hits.push((
                Rect {
                    x: body
                        .x
                        .saturating_add(u16::try_from(row.badge_prefix).unwrap_or(0)),
                    y: body.y.saturating_add(u16::try_from(offset).unwrap_or(0)),
                    width: u16::try_from(badge.len() + 2).unwrap_or(1),
                    height: 1,
                },
                row.index,
            ));
        }
    }
    frame.render_widget(
        Paragraph::new(
            rows[start..end]
                .iter()
                .map(|r| r.line.clone())
                .collect::<Vec<_>>(),
        ),
        body,
    );
}

/// One rendered rail row plus the data needed for badge hit-tests.
struct RailRow {
    /// Index into `state.problems`.
    index: usize,
    /// The rendered line.
    line: Line<'static>,
    /// Selected-variant runtime badge text, when resolved.
    badge: Option<String>,
    /// Columns before the badge span inside the row (for hit rects).
    badge_prefix: usize,
}

/// Dynamic label column width: longest *visible* label clamped to
/// [4, 14].
fn label_width(state: &AppState) -> usize {
    state
        .visible_indices()
        .iter()
        .filter_map(|&i| state.problems.get(i))
        .map(|e| e.label.chars().count())
        .max()
        .unwrap_or(0)
        .clamp(4, 14)
}

/// All scrollable rail rows: one per *visible* problem (contest
/// filter applied). Problem-less jobs are not listed here — they
/// have their own strip (`render::jobs_strip`) plus the header
/// counter.
fn problem_rows(state: &AppState, theme: &Theme, label_w: usize, wide: bool) -> Vec<RailRow> {
    state
        .visible_indices()
        .iter()
        .filter_map(|&index| state.problems.get(index).map(|entry| (index, entry)))
        .map(|(index, entry)| {
            let (line, badge, badge_prefix) = if wide {
                row_wide(state, index, entry, label_w, theme)
            } else {
                row_compact(state, index, entry, theme)
            };
            RailRow {
                index,
                line,
                badge,
                badge_prefix,
            }
        })
        .collect()
}

/// Column header for the wide/medium layout.
fn header_line(state: &AppState, theme: &Theme) -> Line<'static> {
    let label_w = label_width(state);
    Line::from(vec![
        Span::styled(
            format!(" {:<label_w$}  ", "label", label_w = label_w),
            theme.muted(),
        ),
        Span::styled("test     submit   src   live".to_owned(), theme.muted()),
    ])
}

/// One wide/medium problem row: `▎ label [rt]  test  submit  src  live  meta`.
/// Returns the line, the variant badge text, and the badge's column
/// offset for hit-testing.
fn row_wide(
    state: &AppState,
    index: usize,
    entry: &ProblemRef,
    label_w: usize,
    theme: &Theme,
) -> (Line<'static>, Option<String>, usize) {
    let active = index == state.selected;
    let key = entry.key();
    let marker = if active { "▎" } else { " " };
    let mut spans = vec![
        Span::styled(
            format!("{marker} "),
            if active {
                theme.accent()
            } else {
                theme.muted()
            },
        ),
        Span::styled(
            format!("{:<label_w$}  ", entry.label, label_w = label_w),
            if active {
                theme.selected()
            } else {
                theme.primary()
            },
        ),
    ];
    let badge = variant_badge(state, entry);
    // marker(2) + label field(label_w + 2) precede the badge.
    let badge_prefix = label_w + 4;
    if let Some(badge) = &badge {
        spans.push(variant_badge_span(badge, theme));
    }
    spans.extend(test_cell_spans(state, &key, theme));
    spans.extend(submit_cell_spans(state, &key, theme));
    spans.push(Span::styled(
        format!(" {:<7}", src_age(state, &key)),
        theme.muted(),
    ));
    spans.extend(live_cell_spans(state, &key, theme));
    spans.extend(adaptive_slot(state, entry, theme));
    (Line::from(spans), badge, badge_prefix)
}

/// Compact row for narrow rails: `▎ label [rt] [pill] [pill] age`.
fn row_compact(
    state: &AppState,
    index: usize,
    entry: &ProblemRef,
    theme: &Theme,
) -> (Line<'static>, Option<String>, usize) {
    let active = index == state.selected;
    let key = entry.key();
    let mut spans = vec![
        Span::styled(
            if active { "▎ " } else { "  " },
            if active {
                theme.accent()
            } else {
                theme.muted()
            },
        ),
        Span::styled(
            entry.label.clone(),
            if active {
                theme.selected()
            } else {
                theme.primary()
            },
        ),
    ];
    let badge = variant_badge(state, entry);
    // marker(2) + the unpadded label precede the badge.
    let badge_prefix = 2 + entry.label.chars().count();
    if let Some(badge) = &badge {
        spans.push(variant_badge_span(badge, theme));
    }
    if let Some(test) = test_summary(state, &key) {
        spans.push(Span::raw(" "));
        spans.push(pill(&test.badge, &test.verdict, theme));
    }
    if let Some(submit) = submit_summary(state, &key) {
        spans.push(Span::raw(" "));
        spans.push(pill(&submit.badge, &submit.verdict, theme));
    }
    spans.push(Span::styled(
        format!(" {}", src_age(state, &key)),
        theme.muted(),
    ));
    spans.extend(live_cell_spans(state, &key, theme));
    spans.extend(adaptive_slot(state, entry, theme));
    (Line::from(spans), badge, badge_prefix)
}

/// The selected variant's runtime badge text for `entry`, when the
/// last sync resolved one (absent for ambiguous/source-less
/// problems — the picker still lists their variants).
fn variant_badge(state: &AppState, entry: &ProblemRef) -> Option<String> {
    state
        .variant_of(entry)
        .map(|runtime| runtime.as_str().to_owned())
}

/// ` <runtime> ` badge span shown on every resolved problem row.
fn variant_badge_span(badge: &str, theme: &Theme) -> Span<'static> {
    Span::styled(format!(" {badge} "), theme.accent())
}

/// Test column: live run wins, then last persisted verdict + gauge.
fn test_cell_spans(state: &AppState, key: &str, theme: &Theme) -> Vec<Span<'static>> {
    if let Some(activity) = state.live_for(key).find(|a| a.kind == "test") {
        return live_pill(state.tick, "test", &activity.phase, theme);
    }
    let Some(summary) = test_summary(state, key) else {
        return vec![Span::styled(" --       ".to_owned(), theme.muted())];
    };
    let gauge = pass_gauge(state, key);
    vec![
        pill(&summary.badge, &summary.verdict, theme),
        Span::styled(format!(" {gauge}  "), theme.muted()),
    ]
}

/// Submit column: live submit/judge wins, then last verdict + exec.
fn submit_cell_spans(state: &AppState, key: &str, theme: &Theme) -> Vec<Span<'static>> {
    if let Some(activity) = state.live_for(key).find(|a| a.kind == "submit") {
        return live_pill(state.tick, "submit", &activity.phase, theme);
    }
    let Some(summary) = submit_summary(state, key) else {
        return vec![Span::styled(" --        ".to_owned(), theme.muted())];
    };
    vec![
        pill(&summary.badge, &summary.verdict, theme),
        Span::styled(format!(" {} ", summary.exec), theme.muted()),
    ]
}

/// Live-activity cell: spinner + `kind phase Xs` for each live op.
fn live_cell_spans(state: &AppState, key: &str, theme: &Theme) -> Vec<Span<'static>> {
    let live: Vec<_> = state.live_for(key).collect();
    if live.is_empty() {
        return vec![Span::styled("--".to_owned(), theme.muted())];
    }
    let mut spans = Vec::new();
    for (i, a) in live.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        spans.extend(live_pill(state.tick, &a.kind, &a.phase, theme));
        if let Some(secs) = elapsed_secs(a.started_at_ms) {
            spans.push(Span::styled(format!("{secs}s"), theme.muted()));
        }
    }
    spans
}

/// Latest test summary for a problem key: badge text + verdict code.
fn test_summary(state: &AppState, key: &str) -> Option<Summary> {
    state.test_result(key)?;
    let badge = state.test_label(key);
    Some(Summary {
        badge: badge.to_owned(),
        verdict: badge.to_owned(),
        exec: String::new(),
    })
}

/// Latest submit summary for a problem key.
fn submit_summary(state: &AppState, key: &str) -> Option<Summary> {
    let results = state.results.get(key)?;
    let entry = results.submits.last()?;
    Some(Summary {
        badge: entry.verdict.clone(),
        verdict: entry.verdict.clone(),
        exec: entry
            .exec_ms
            .map_or_else(String::new, |ms| format!("{ms}ms")),
    })
}

/// `src/<label>.rs` save age.
fn src_age(state: &AppState, key: &str) -> String {
    state.src_mtime(key).map_or_else(
        || "--".to_owned(),
        |mtime| {
            let ms = mtime
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
            ago(ms)
        },
    )
}

/// Mini pass gauge `███░░ 3/5` from the latest test result.
fn pass_gauge(state: &AppState, key: &str) -> String {
    let Some(test) = state.test_result(key) else {
        return String::new();
    };
    let total = test.cases.len();
    if total == 0
        || matches!(
            state.test_status(key),
            TestStatus::Stale | TestStatus::Unverified
        )
    {
        return String::new();
    }
    let passed = test.cases.iter().filter(|c| c.pass).count();
    let width = total.min(6);
    let fill = passed.min(width);
    let empty = width.saturating_sub(fill);
    format!("{}{} {passed}/{total}", "█".repeat(fill), "░".repeat(empty))
}

/// Compact badge/verdict/exec triple shared by rail cells.
struct Summary {
    badge: String,
    verdict: String,
    exec: String,
}
