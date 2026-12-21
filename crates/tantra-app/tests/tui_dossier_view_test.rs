//! Dossier payoff chart and verification-seal rendering (gap 0012 item 3).
#![cfg(feature = "tui")]

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use tantra_app::tui::dossier_view::{
    FAN_EMPTY_TEXT, NO_PAYOFF_TEXT, draw_dossier, draw_dossier_fan, draw_dossier_payoff,
    draw_dossier_seal, seal_height,
};
use tantra_research::ResearchDossier;
use tantra_ui_core::{ResearchDossierViewModel, dossier_text_lines};

const RECEIPT: &str = r#"{"receipt_id":"00000000-0000-4000-8000-000000000002","lakehouse_commit_sha":"abcdef1234567","as_of_ist":"2026-11-27T15:30:00+05:30","backtest_run_ids":["bt-001"],"fee_schedule_id":"zerodha-2026-10","status":"verified"}"#;
const IMPACT: &str = r#"{"total_equity_before":{"amount":"1000000.00","currency":"Inr"},"total_equity_after":{"amount":"1000000.00","currency":"Inr"},"hhi_before":"0.25","hhi_after":"0.26","effective_n_before":"4","effective_n_after":"3.85","max_single_weight_before":"0.4","max_single_weight_after":"0.4","sector_weights_before":[{"sector":"Information Technology","weight":"0.4"}],"sector_weights_after":[{"sector":"Information Technology","weight":"0.36"}],"marginal_correlations":[{"instrument":{"exchange":"NSE","symbol":"RELIANCE"},"correlation":"0.35"}],"single_point_accumulation_flags":[]}"#;
const PAYOFF: &str = r#"{"points":[{"underlying_price":"100","pnl":{"amount":"-500","currency":"Inr"}},{"underlying_price":"110","pnl":{"amount":"-500","currency":"Inr"}},{"underlying_price":"120","pnl":{"amount":"500","currency":"Inr"}},{"underlying_price":"130","pnl":{"amount":"1500","currency":"Inr"}}],"breakevens":["115"],"max_loss":{"amount":"500","currency":"Inr"}}"#;

fn vm(extra_candidate: &str) -> ResearchDossierViewModel {
    let plan = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tantra-core/crates/tantra-research/schema/golden/v10/TradePlan__long_signal.json"
    ))
    .expect("golden fixture");
    let json = format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"capital_deployment","question":"Where?","summary":"Add RELIANCE.","portfolio_impact":{IMPACT},"candidates":[{{"plan":{plan},"rationale":"Momentum breakout","target_weight":"0.05"{extra_candidate}}}],"receipt":{RECEIPT}}}"#
    );
    let d: ResearchDossier = serde_json::from_str(&json).expect("dossier json");
    ResearchDossierViewModel::from_dossier(&d).expect("view model")
}

fn text(buf: &Buffer) -> String {
    let a = buf.area;
    let mut s = String::new();
    for y in 0..a.height {
        for x in 0..a.width {
            s.push_str(buf[(x, y)].symbol());
        }
        s.push('\n');
    }
    s
}

fn render(w: u16, h: u16, f: impl FnOnce(&mut ratatui::Frame)) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).expect("terminal");
    t.draw(f).expect("draw");
    t.backend().buffer().clone()
}

fn has_braille(s: &str) -> bool {
    s.chars().any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
}

#[test]
fn seal_table_shows_receipt_fields() {
    let v = vm("");
    let h = seal_height(&v.seal);
    let buf = render(80, h, |f| draw_dossier_seal(f, f.area(), &v.seal));
    let s = text(&buf);
    for needle in [
        "Verification seal",
        "Status",
        "00000000-0000-4000-8000-000000000002",
        "abcdef1234567",
        "2026-11-27T15:30:00+05:30",
        "bt-001",
        "zerodha-2026-10",
    ] {
        assert!(s.contains(needle), "missing {needle}:\n{s}");
    }
    assert!(s.contains(&v.seal.badge.label));
}

#[test]
fn payoff_chart_draws_braille_curve() {
    let v = vm(&format!(r#","payoff":{PAYOFF}"#));
    let buf = render(60, 14, |f| draw_dossier_payoff(f, f.area(), &v));
    let s = text(&buf);
    assert!(s.contains("Payoff at expiry"));
    assert!(has_braille(&s), "no braille cells:\n{s}");
    assert!(!s.contains(NO_PAYOFF_TEXT));
}

#[test]
fn payoff_empty_state_is_honest() {
    let v = vm("");
    let buf = render(60, 6, |f| draw_dossier_payoff(f, f.area(), &v));
    let s = text(&buf);
    assert!(s.contains(NO_PAYOFF_TEXT));
    assert!(!has_braille(&s));
}

#[test]
fn full_dossier_shows_text_seal_and_chart() {
    let v = vm(&format!(r#","payoff":{PAYOFF}"#));
    let lines = dossier_text_lines(&v);
    let buf = render(80, 40, |f| {
        draw_dossier(f, f.area(), "Research", &lines, 0, &v)
    });
    let s = text(&buf);
    assert!(s.contains("Verification seal"));
    assert!(s.contains("Payoff at expiry"));
    assert!(has_braille(&s));
}

#[test]
fn short_area_falls_back_to_text_only() {
    let v = vm(&format!(r#","payoff":{PAYOFF}"#));
    let lines = dossier_text_lines(&v);
    let buf = render(80, 12, |f| {
        draw_dossier(f, f.area(), "Research", &lines, 0, &v)
    });
    let s = text(&buf);
    assert!(!s.contains("Verification seal"));
    assert!(!has_braille(&s));
}

fn fan_vm(points: usize) -> ResearchDossierViewModel {
    let mut v = vm("");
    let fan = (0..points)
        .map(|i| {
            let n = rust_decimal::Decimal::from(i as u32);
            tantra_ui_core::FanPointViewModel {
                date: format!("2026-{:02}-05", i + 1),
                contributed: n * rust_decimal::Decimal::from(1000),
                p10: Some(n * rust_decimal::Decimal::from(900)),
                p50: Some(n * rust_decimal::Decimal::from(1100)),
                p90: Some(n * rust_decimal::Decimal::from(1300)),
            }
        })
        .collect();
    v.sip = Some(tantra_ui_core::SipProjectionViewModel {
        metrics: vec![],
        installments: vec![],
        fan,
    });
    v
}

#[test]
fn fan_chart_draws_braille_paths() {
    let v = fan_vm(6);
    let buf = render(60, 14, |f| draw_dossier_fan(f, f.area(), &v));
    let s = text(&buf);
    assert!(s.contains("SIP projection fan"));
    assert!(has_braille(&s), "no braille cells:\n{s}");
    assert!(!s.contains(FAN_EMPTY_TEXT));
}

#[test]
fn fan_empty_state_is_honest() {
    let v = fan_vm(0);
    let buf = render(60, 6, |f| draw_dossier_fan(f, f.area(), &v));
    let s = text(&buf);
    assert!(s.contains(FAN_EMPTY_TEXT));
    assert!(!has_braille(&s));
}

#[test]
fn dossier_without_payoff_shows_fan() {
    let v = fan_vm(4);
    let lines = dossier_text_lines(&v);
    let buf = render(80, 40, |f| {
        draw_dossier(f, f.area(), "Research", &lines, 0, &v)
    });
    assert!(text(&buf).contains("SIP projection fan"));
}
