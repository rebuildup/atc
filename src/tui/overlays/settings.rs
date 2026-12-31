//! Settings overlay (`,`): grouped, keyboard-driven editor for
//! `.atc/config.json` plus a read-only **account** section showing the
//! live session handle, bridge address, and action hints (FR-013).
//! Selection is `(section, item)`; Enter/Space/←→ cycles editable
//! values and persists immediately.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};

use crate::config::Config;
use crate::tui::overlays::palette::centered_rect;
use crate::tui::state::AppState;
use crate::tui::theme::Theme;

/// Section titles shown above each group.
pub(crate) const SECTIONS: [&str; 4] = ["general", "testing", "display", "account"];

/// Number of settings sections (cursor wraps across all of them).
#[must_use]
pub(crate) fn section_count() -> usize {
    SECTIONS.len()
}

/// `language` cycle options per runtime: `auto` clears the override
/// so the request defers to `runtime` (design doc §0.4, #956). Only
/// selectors the runtime can actually submit are offered — foreign
/// languages and other Python implementations are absent.
const LANG_AUTO_RUST: &[&str] = &["auto", "rust"];
const LANG_AUTO_PYTHON: &[&str] = &["auto", "python"];
const LANG_AUTO_PYPY: &[&str] = &["auto", "pypy"];
/// `runtime` cycle options: the default runtime for *new* answers
/// (design doc §0.6) — editing it never rewrites existing problems'
/// variants, so every family is offered in every workspace.
const RUNTIME_ALL: &[&str] = &["rust", "python", "pypy"];

/// Numeric accessor pair for `+/-` adjusted rows.
type Numeric = Option<(fn(&Config) -> f64, fn(&mut Config, f64))>;

/// One settings row. `get` reads the *display* value from the whole
/// dashboard state so account/bridge rows can show live data;
/// `options`/`numeric` describe how `cycle` mutates `state.config`.
struct Row {
    /// Display label.
    label: &'static str,
    /// Current display value.
    get: fn(&AppState) -> String,
    /// Cycle options (`[]` = numeric/free-form).
    options: &'static [&'static str],
    /// Step accessors for numeric rows.
    numeric: Numeric,
}

/// Runtime mirrored into `state.config.runtime`; an unparsable
/// value falls back to Rust rows for display only — strict paths
/// (`runtime::resolve`) still refuse it (#956).
fn ui_runtime(state: &AppState) -> crate::workspace::runtime::Runtime {
    crate::workspace::runtime::Runtime::parse(&state.config.runtime)
        .unwrap_or(crate::workspace::runtime::Runtime::Rust)
}

#[allow(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn rows(state: &AppState) -> Vec<(usize, Row)> {
    use crate::workspace::runtime::{Family, Runtime};
    let runtime = ui_runtime(state);
    let language_options: &'static [&'static str] = match runtime {
        Runtime::Rust => LANG_AUTO_RUST,
        Runtime::Python => LANG_AUTO_PYTHON,
        Runtime::Pypy => LANG_AUTO_PYPY,
    };
    let mut rows = vec![(
        0,
        Row {
            label: "language",
            get: |s: &AppState| {
                if s.config.language.is_empty() {
                    "auto".to_owned()
                } else {
                    s.config.language.clone()
                }
            },
            options: language_options,
            numeric: None,
        },
    )];
    // The default runtime for NEW answers (design doc §0.6): every
    // workspace type edits `config.runtime`; existing problems keep
    // their resolved variants. Cycling clears the `language`
    // override atomically so the new runtime's selector applies
    // (#956).
    rows.push((
        0,
        Row {
            label: "runtime",
            get: |s: &AppState| s.config.runtime.clone(),
            options: RUNTIME_ALL,
            numeric: None,
        },
    ));
    if runtime.family() == Family::Rust {
        // `build_profile` drives Cargo only; it is not applicable to
        // Python-family workspaces and must not look editable (#956).
        rows.push((
            0,
            Row {
                label: "build_profile",
                get: |s: &AppState| s.config.build_profile.clone(),
                options: &["debug", "release"],
                numeric: None,
            },
        ));
    }
    rows.extend([
        (
            1,
            Row {
                label: "test_parallelism",
                get: |s: &AppState| s.config.test_parallelism.to_string(),
                options: &[],
                numeric: Some((
                    |c| c.test_parallelism as f64,
                    |c, v| {
                        c.test_parallelism = v.clamp(1.0, 32.0) as usize;
                    },
                )),
            },
        ),
        (
            1,
            Row {
                label: "timeout_scale",
                get: |s: &AppState| format!("{:.1}x", s.config.timeout_scale),
                options: &[],
                numeric: Some((
                    |c| c.timeout_scale,
                    |c, v| {
                        c.timeout_scale = v.clamp(0.1, 100.0);
                    },
                )),
            },
        ),
        (
            1,
            Row {
                label: "auto_test_on_save",
                get: |s: &AppState| s.config.auto_test_on_save.to_string(),
                options: &["false", "true"],
                numeric: None,
            },
        ),
        (
            1,
            Row {
                label: "submit_require_pass",
                get: |s: &AppState| s.config.submit_require_pass.to_string(),
                options: &["false", "true"],
                numeric: None,
            },
        ),
        (
            2,
            Row {
                label: "auto_follow",
                get: |s: &AppState| s.config.auto_follow.to_string(),
                options: &["false", "true"],
                numeric: None,
            },
        ),
        (
            2,
            Row {
                label: "theme",
                get: |s: &AppState| s.config.theme.clone(),
                options: &["dark", "high_contrast", "minimal"],
                numeric: None,
            },
        ),
        (
            2,
            Row {
                label: "density",
                get: |s: &AppState| s.config.density.clone(),
                options: &["auto", "compact", "wide"],
                numeric: None,
            },
        ),
        (
            3,
            Row {
                label: "session",
                get: |s| {
                    if s.session {
                        s.account.clone().unwrap_or_else(|| "logged in".to_owned())
                    } else {
                        "guest — not logged in".to_owned()
                    }
                },
                options: &[],
                numeric: None,
            },
        ),
        (
            3,
            Row {
                label: "bridge",
                get: |s| s.bridge.clone().unwrap_or_else(|| "—".to_owned()),
                options: &[],
                numeric: None,
            },
        ),
        (
            3,
            Row {
                label: "actions",
                get: |_| "[l] login  [L] logout  [d] doctor".to_owned(),
                options: &[],
                numeric: None,
            },
        ),
    ]);
    rows
}

/// Number of editable rows in `section` (for cursor clamping).
#[must_use]
pub(crate) fn item_count(state: &AppState, section: usize) -> usize {
    rows(state).iter().filter(|(s, _)| *s == section).count()
}

/// Row descriptor for render/input sharing.
pub(crate) struct Flat {
    /// Section index.
    pub section: usize,
    /// Row index within the section.
    pub item: usize,
    /// Label.
    pub label: &'static str,
    /// Current value.
    pub value: String,
    /// `true` when the row can be cycled (editable config value).
    pub editable: bool,
}

/// All rows flattened in display order.
#[must_use]
pub(crate) fn flat(state: &AppState) -> Vec<Flat> {
    let mut per_section = [0usize; 4];
    rows(state)
        .into_iter()
        .map(|(section, row)| {
            let item = per_section[section];
            per_section[section] += 1;
            Flat {
                section,
                item,
                label: row.label,
                value: (row.get)(state),
                editable: !row.options.is_empty() || row.numeric.is_some(),
            }
        })
        .collect()
}

/// Applies `dir` (+1/-1) to the setting at `(section, item)`.
/// Returns `true` when `state.config` changed. Read-only account
/// rows always return `false`.
pub(crate) fn cycle(state: &mut AppState, section: usize, item: usize, dir: isize) -> bool {
    let Some((_, row)) = rows(state)
        .into_iter()
        .filter(|(s, _)| *s == section)
        .nth(item)
    else {
        return false;
    };
    if !row.options.is_empty() {
        let current = (row.get)(state);
        let len = isize::try_from(row.options.len()).unwrap_or(1);
        // A hand-edited config value outside `options` (e.g. a custom
        // `language` pattern) is kept visible; the first cycle moves
        // to an endpoint instead of silently snapping to index 1.
        let next = match row.options.iter().position(|o| *o == current) {
            Some(pos) => (isize::try_from(pos).unwrap_or(0) + dir).rem_euclid(len),
            None if dir < 0 => len - 1,
            None => 0,
        };
        let value = row.options[usize::try_from(next).unwrap_or(0)];
        return apply(&mut state.config, row.label, value);
    }
    if let Some((get, set)) = row.numeric {
        let current = get(&state.config);
        // Step size: 1 for parallelism, 0.5 for the scale.
        let step = if row.label == "timeout_scale" {
            0.5
        } else {
            1.0
        };
        #[allow(clippy::cast_precision_loss)]
        let delta = f64::from(i32::try_from(dir.signum()).unwrap_or(0)) * step;
        set(&mut state.config, current + delta);
        return true;
    }
    false
}

/// Writes a string value into the matching config field.
fn apply(config: &mut Config, label: &str, value: &str) -> bool {
    if label == "runtime" {
        if config.runtime == value {
            return false;
        }
        config.runtime.clear();
        config.runtime.push_str(value);
        // The override belongs to the previous runtime; clearing it
        // in the same save lets the new runtime's selector apply
        // (#956).
        config.language.clear();
        return true;
    }
    if label == "language" {
        let next = if value == "auto" { "" } else { value };
        if config.language == next {
            return false;
        }
        config.language.clear();
        config.language.push_str(next);
        return true;
    }
    let slot = match label {
        "build_profile" => &mut config.build_profile,
        "theme" => &mut config.theme,
        "density" => &mut config.density,
        "auto_test_on_save" => return set_bool(&mut config.auto_test_on_save, value),
        "submit_require_pass" => return set_bool(&mut config.submit_require_pass, value),
        "auto_follow" => return set_bool(&mut config.auto_follow, value),
        _ => return false,
    };
    if slot.as_str() == value {
        return false;
    }
    slot.clear();
    slot.push_str(value);
    true
}

fn set_bool(slot: &mut bool, value: &str) -> bool {
    let next = value == "true";
    if *slot == next {
        return false;
    }
    *slot = next;
    true
}

/// Renders the settings overlay.
pub(crate) fn render(frame: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    debug_assert!(matches!(
        state.overlay,
        crate::tui::state::Overlay::Settings { .. }
    ));
    let width = area.width.saturating_sub(8).clamp(36, 72);
    let height = area.height.saturating_sub(6).clamp(10, 26);
    let rect = centered_rect(area, width, height);
    frame.render_widget(Clear, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border_focus())
        .style(style_bg(theme))
        .title(Span::styled(" settings ", theme.primary()));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);
    let all = flat(state);
    let mut lines: Vec<Line> = Vec::new();
    let mut current_section = usize::MAX;
    for flat_row in &all {
        if flat_row.section != current_section {
            current_section = flat_row.section;
            if !lines.is_empty() {
                lines.push(Line::from(""));
            }
            lines.push(Line::from(Span::styled(
                format!(" {} ", SECTIONS[current_section]),
                theme.accent().add_modifier(Modifier::BOLD),
            )));
        }
        let selected = match &state.overlay {
            crate::tui::state::Overlay::Settings { section, item } => {
                *section == flat_row.section && *item == flat_row.item
            }
            _ => false,
        };
        let marker = if selected { "▎" } else { " " };
        let label_style = if selected {
            theme.selected()
        } else {
            theme.primary()
        };
        let value_style = if selected {
            theme.selected()
        } else if flat_row.editable {
            theme.secondary()
        } else {
            theme.muted()
        };
        let mut spans = vec![
            Span::styled(format!("{marker} {:<22}", flat_row.label), label_style),
            Span::styled(format!("‹ {} ›", flat_row.value), value_style),
        ];
        if flat_row.editable && selected {
            spans.push(Span::styled("  +/- cycle", theme.muted()));
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), rows[0]);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " ↑↓ select · enter/space cycle · ,/[] section · l/L/d account · esc close ".to_owned(),
            theme.muted(),
        )))
        .alignment(Alignment::Center),
        rows[1],
    );
}

/// Panel background style honoring the theme.
fn style_bg(theme: &Theme) -> ratatui::style::Style {
    ratatui::style::Style::default().bg(theme.bg_elevated)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
