//! Research dossier rendering: Braille payoff chart and verification-seal table
//! (tantra-ui gap 0012 item 3, TUI half).
//!
//! Money and quantities stay `Decimal` in the view models; `f64` appears only at
//! the ratatui plotting boundary ([`coord_f64`]).

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Axis, Chart, Dataset, GraphType, Paragraph, Row, Table, Wrap};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use tantra_ui_core::charts::{PayoffCurveGeometry, PayoffSegmentKind};
use tantra_ui_core::{
    BadgeTone, FanPointViewModel, ResearchDossierViewModel, VerificationSealViewModel,
};

use crate::tui::theme;

/// Shown when the dossier carries no payoff curve.
pub const NO_PAYOFF_TEXT: &str = "No payoff curve in this dossier.";

/// Shown when the dossier carries no projection path.
pub const FAN_EMPTY_TEXT: &str = "No projection path in this dossier.";

const CHART_HEIGHT: u16 = 12;

fn coord_f64(value: Decimal) -> f64 {
    // render-only coordinate, not financial math
    value.to_f64().unwrap_or(0.0)
}

fn tone_color(tone: BadgeTone) -> Color {
    match tone {
        BadgeTone::Positive => theme::SUCCESS,
        BadgeTone::Negative => theme::ERROR,
        BadgeTone::Warning => theme::WARNING,
        BadgeTone::Info => theme::INFO,
        BadgeTone::Neutral => theme::TEXT_MUTED,
    }
}

/// The first candidate payoff geometry in the dossier, if any.
pub fn first_payoff(vm: &ResearchDossierViewModel) -> Option<&PayoffCurveGeometry> {
    vm.candidates.iter().find_map(|c| c.payoff.as_ref())
}

/// The SIP projection fan points, when at least two exist.
pub fn fan_series(vm: &ResearchDossierViewModel) -> Option<&[FanPointViewModel]> {
    vm.sip
        .as_ref()
        .map(|s| s.fan.as_slice())
        .filter(|f| f.len() >= 2)
}

/// Rows of the verification-seal table as (label, value, style) triples.
pub fn seal_rows(seal: &VerificationSealViewModel) -> Vec<(String, String, Style)> {
    let muted = theme::fg(theme::TEXT);
    let mut rows = vec![
        (
            "Status".to_string(),
            seal.badge.label.clone(),
            theme::fg(tone_color(seal.badge.tone)).add_modifier(Modifier::BOLD),
        ),
        (
            "Actionable".to_string(),
            if seal.actionable { "yes" } else { "no" }.to_string(),
            muted,
        ),
        ("Receipt".to_string(), seal.receipt_id.clone(), muted),
        (
            "Commit".to_string(),
            seal.lakehouse_commit_sha
                .clone()
                .unwrap_or_else(|| "n/a".to_string()),
            muted,
        ),
        ("As of".to_string(), seal.as_of_ist.clone(), muted),
        (
            "Fee schedule".to_string(),
            seal.fee_schedule_id.clone(),
            muted,
        ),
        (
            "Backtests".to_string(),
            if seal.backtest_run_ids.is_empty() {
                "none".to_string()
            } else {
                seal.backtest_run_ids.join(", ")
            },
            muted,
        ),
    ];
    if !seal.unavailable_capabilities.is_empty() {
        rows.push((
            "Unavailable".to_string(),
            seal.unavailable_capabilities.join(", "),
            theme::fg(theme::WARNING),
        ));
    }
    rows
}

/// Height (including borders) the seal table needs.
pub fn seal_height(seal: &VerificationSealViewModel) -> u16 {
    (seal_rows(seal).len() as u16).saturating_add(2)
}

/// Render the verification-seal table.
pub fn draw_dossier_seal(frame: &mut Frame, area: Rect, seal: &VerificationSealViewModel) {
    let rows: Vec<Row> = seal_rows(seal)
        .into_iter()
        .map(|(k, v, s)| {
            Row::new(vec![
                Span::styled(k, theme::fg(theme::TEXT_MUTED)),
                Span::styled(v, s),
            ])
        })
        .collect();
    let table = Table::new(rows, [Constraint::Length(14), Constraint::Min(10)])
        .block(theme::panel_block("Verification seal", theme::ACCENT));
    frame.render_widget(table, area);
}

/// Render the Braille payoff chart for the dossier's first candidate payoff,
/// or an honest empty state when none exists.
pub fn draw_dossier_payoff(frame: &mut Frame, area: Rect, vm: &ResearchDossierViewModel) {
    let block = theme::panel_block("Payoff at expiry", theme::ACCENT);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(geo) = first_payoff(vm) else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                NO_PAYOFF_TEXT,
                theme::fg(theme::TEXT_MUTED),
            )))
            .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    };
    let seg_data: Vec<(PayoffSegmentKind, Vec<(f64, f64)>)> = geo
        .segments
        .iter()
        .map(|s| {
            (
                s.kind,
                s.points
                    .iter()
                    .map(|p| (coord_f64(p.x), coord_f64(p.y)))
                    .collect(),
            )
        })
        .collect();
    let (x0, x1) = (coord_f64(geo.x_range.min), coord_f64(geo.x_range.max));
    let (y0, y1) = (coord_f64(geo.y_range.min), coord_f64(geo.y_range.max));
    let zero = [(x0, 0.0), (x1, 0.0)];
    let mut sets = vec![
        Dataset::default()
            .marker(Marker::Braille)
            .graph_type(GraphType::Line)
            .style(theme::fg(theme::BORDER))
            .data(&zero),
    ];
    for (kind, data) in &seg_data {
        let color = match kind {
            PayoffSegmentKind::Profit => theme::SUCCESS,
            PayoffSegmentKind::Loss => theme::ERROR,
        };
        sets.push(
            Dataset::default()
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(theme::fg(color))
                .data(data),
        );
    }
    let label = theme::fg(theme::TEXT_MUTED);
    let chart = Chart::new(sets)
        .x_axis(Axis::default().bounds([x0, x1]).labels(vec![
            Span::styled(format!("{}", geo.x_range.min.round_dp(2)), label),
            Span::styled(format!("{}", geo.x_range.max.round_dp(2)), label),
        ]))
        .y_axis(Axis::default().bounds([y0, y1]).labels(vec![
            Span::styled(format!("{}", geo.y_range.min.round_dp(2)), label),
            Span::styled(format!("{}", geo.y_range.max.round_dp(2)), label),
        ]));
    frame.render_widget(chart, inner);
}

/// Render the SIP projection fan (contributed + p10/p50/p90 value paths), or an
/// honest empty state when the dossier has no projection path.
pub fn draw_dossier_fan(frame: &mut Frame, area: Rect, vm: &ResearchDossierViewModel) {
    let block = theme::panel_block("SIP projection fan", theme::ACCENT);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(fan) = fan_series(vm) else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                FAN_EMPTY_TEXT,
                theme::fg(theme::TEXT_MUTED),
            )))
            .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    };
    type Pick = fn(&FanPointViewModel) -> Option<Decimal>;
    let picks: [(Pick, Color); 4] = [
        (|p| Some(p.contributed), theme::TEXT_MUTED),
        (|p| p.p10, theme::ERROR),
        (|p| p.p50, theme::ACCENT),
        (|p| p.p90, theme::SUCCESS),
    ];
    let series: Vec<(Color, Vec<(f64, f64)>)> = picks
        .iter()
        .map(|(pick, color)| {
            let data = fan
                .iter()
                .enumerate()
                .filter_map(|(i, p)| pick(p).map(|v| (i as f64, coord_f64(v))))
                .collect();
            (*color, data)
        })
        .collect();
    let values = series.iter().flat_map(|(_, d)| d.iter().map(|(_, y)| *y));
    let lo = values.clone().fold(f64::INFINITY, f64::min);
    let hi = values.fold(f64::NEG_INFINITY, f64::max);
    let (lo, hi) = if hi > lo {
        (lo, hi)
    } else {
        (lo - 1.0, hi + 1.0)
    };
    let sets: Vec<Dataset> = series
        .iter()
        .map(|(color, data)| {
            Dataset::default()
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(theme::fg(*color))
                .data(data)
        })
        .collect();
    let label = theme::fg(theme::TEXT_MUTED);
    let last = fan.len() - 1;
    let chart = Chart::new(sets)
        .x_axis(Axis::default().bounds([0.0, last as f64]).labels(vec![
            Span::styled(fan[0].date.clone(), label),
            Span::styled(fan[last].date.clone(), label),
        ]))
        .y_axis(Axis::default().bounds([lo, hi]).labels(vec![
            Span::styled(format!("{lo:.0}"), label),
            Span::styled(format!("{hi:.0}"), label),
        ]));
    frame.render_widget(chart, inner);
}

/// Render the full dossier pane: text summary on top, then seal table and
/// payoff chart when the area is tall enough.
pub fn draw_dossier(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    lines: &[String],
    scroll: u16,
    vm: &ResearchDossierViewModel,
) {
    let seal_h = seal_height(&vm.seal);
    let need = seal_h + CHART_HEIGHT + 4;
    if area.height < need {
        // Too short for the widgets: text only, never a clipped chart.
        draw_lines(frame, area, title, lines, scroll);
        return;
    }
    let parts = Layout::vertical([
        Constraint::Min(4),
        Constraint::Length(seal_h),
        Constraint::Length(CHART_HEIGHT),
    ])
    .split(area);
    draw_lines(frame, parts[0], title, lines, scroll);
    draw_dossier_seal(frame, parts[1], &vm.seal);
    if first_payoff(vm).is_none() && fan_series(vm).is_some() {
        draw_dossier_fan(frame, parts[2], vm);
    } else {
        draw_dossier_payoff(frame, parts[2], vm);
    }
}

fn draw_lines(frame: &mut Frame, area: Rect, title: &str, lines: &[String], scroll: u16) {
    let block = theme::panel_block(title, theme::ACCENT);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let visible: Vec<Line> = lines
        .iter()
        .skip(usize::from(scroll))
        .map(|l| Line::from(l.clone()))
        .collect();
    frame.render_widget(Paragraph::new(visible).wrap(Wrap { trim: false }), inner);
}
