//! Dossier view model tests (tantra-ui plan 0012 / gap 0012).
use rust_decimal::Decimal;
use std::str::FromStr;
use tantra_research::ResearchDossier;
use tantra_ui_core::{BadgeTone, ResearchDossierViewModel};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

const RECEIPT: &str = r#"{"receipt_id":"00000000-0000-4000-8000-000000000002","lakehouse_commit_sha":"abcdef1234567","as_of_ist":"2026-11-27T15:30:00+05:30","backtest_run_ids":["bt-001"],"fee_schedule_id":"zerodha-2026-10","status":"verified"}"#;
const IMPACT: &str = r#"{"total_equity_before":{"amount":"1000000.00","currency":"Inr"},"total_equity_after":{"amount":"1000000.00","currency":"Inr"},"hhi_before":"0.25","hhi_after":"0.26","effective_n_before":"4","effective_n_after":"3.85","max_single_weight_before":"0.4","max_single_weight_after":"0.4","sector_weights_before":[{"sector":"Information Technology","weight":"0.4"}],"sector_weights_after":[{"sector":"Information Technology","weight":"0.36"}],"marginal_correlations":[{"instrument":{"exchange":"NSE","symbol":"RELIANCE"},"correlation":"0.35"}],"single_point_accumulation_flags":[]}"#;
const PAYOFF: &str = r#"{"points":[{"underlying_price":"100","pnl":{"amount":"-500","currency":"Inr"}},{"underlying_price":"110","pnl":{"amount":"-500","currency":"Inr"}},{"underlying_price":"120","pnl":{"amount":"500","currency":"Inr"}},{"underlying_price":"130","pnl":{"amount":"1500","currency":"Inr"}}],"breakevens":["115"],"max_loss":{"amount":"500","currency":"Inr"}}"#;

fn plan() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tantra-core/crates/tantra-research/schema/golden/v10/TradePlan__long_signal.json"
    ))
    .unwrap()
}

fn m(a: &str) -> String {
    format!(r#"{{"amount":"{a}","currency":"Inr"}}"#)
}

fn parse(json: &str) -> ResearchDossierViewModel {
    let d: ResearchDossier = serde_json::from_str(json).unwrap();
    ResearchDossierViewModel::from_dossier(&d).unwrap()
}

fn deploy(extra_candidate: &str) -> String {
    format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"capital_deployment","question":"Where?","summary":"Add RELIANCE.","portfolio_impact":{IMPACT},"candidates":[{{"plan":{},"rationale":"Momentum breakout","target_weight":"0.05"{extra_candidate}}}],"receipt":{RECEIPT}}}"#,
        plan()
    )
}

#[test]
fn capital_deployment() {
    let vm = parse(&deploy(""));
    assert_eq!(vm.seal.badge.tone, BadgeTone::Positive);
    let c = vm.concentration.unwrap();
    assert_eq!(c.verdict.tone, BadgeTone::Warning);
    let bar = c
        .sector_bars
        .iter()
        .find(|b| b.label == "Information Technology")
        .unwrap();
    assert_eq!(
        (bar.before, bar.after, bar.delta),
        (dec("0.4"), dec("0.36"), dec("-0.04"))
    );
    assert_eq!(vm.candidates.len(), 1);
    assert_eq!(vm.candidates[0].target_weight, Some(dec("0.05")));
    assert!(!vm.candidates[0].symbol.is_empty());
    assert!(vm.candidates[0].payoff.is_none());
}

#[test]
fn candidate_payoff_geometry() {
    let vm = parse(&deploy(&format!(r#","payoff":{PAYOFF}"#)));
    let g = vm.candidates[0].payoff.as_ref().unwrap();
    assert_eq!(g.segments.len(), 2);
    assert_eq!(g.breakevens, vec![dec("115")]);
}

#[test]
fn options_refused() {
    let json = format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"options_suitability","question":"Q","summary":"S","options_check":{{"available_capital":{},"required_premium_or_margin":{},"round_trip_fees":{},"fee_drag_bps":"80","max_loss":{},"max_loss_pct_of_capital":"130","breakeven_move_pct":"1.2","iv_expected_move_1sigma_pct":"2.5","theta_per_day":{},"verdict":{{"verdict":"refused","reasons":[{{"code":"margin_exceeds_capital","detail":"x"}}]}}}},"candidates":[],"receipt":{RECEIPT}}}"#,
        m("100000"),
        m("150000"),
        m("200"),
        m("130000"),
        m("-50")
    );
    let vm = parse(&json);
    let o = vm.options.unwrap();
    assert_eq!(o.verdict.tone, BadgeTone::Negative);
    assert!(!o.reasons.is_empty());
    let fee = o.metrics.iter().find(|x| x.key == "fee_drag_bps").unwrap();
    assert_eq!(fee.value, dec("80"));
}

#[test]
fn sip_projection() {
    let json = format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"recurring_savings_plan","question":"Q","summary":"S","cash_flow":{{"schedule":{{"initial_capital":{},"periodic_amount":{},"cadence":{{"kind":"monthly_ist_day","day":5}},"installments":24,"start_date_ist":"2026-01-05"}},"total_contributed":{},"xirr":"0.12","max_drawdown_pct":"8.5"}},"candidates":[],"receipt":{RECEIPT}}}"#,
        m("0"),
        m("10000"),
        m("240000")
    );
    let vm = parse(&json);
    let s = vm.sip.unwrap();
    assert!(s.installments.len() == 24 || s.installments.len() == 25);
    assert_eq!(s.installments.last().unwrap().cumulative, dec("240000"));
    let x = s.metrics.iter().find(|x| x.key == "xirr_pct").unwrap();
    assert_eq!(x.value, dec("12"));
}

fn sip_json(path: &str) -> String {
    format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"recurring_savings_plan","question":"Q","summary":"S","cash_flow":{{"schedule":{{"initial_capital":{},"periodic_amount":{},"cadence":{{"kind":"monthly_ist_day","day":5}},"installments":24,"start_date_ist":"2026-01-05"}},"total_contributed":{},"path":{path}}},"candidates":[],"receipt":{RECEIPT}}}"#,
        m("0"),
        m("10000"),
        m("240000")
    )
}

#[test]
fn sip_fan_follows_projection_path() {
    let path = format!(
        r#"[{{"date_ist":"2026-01-05","contributed":{},"value_p10":{},"value_p50":{},"value_p90":{}}},{{"date_ist":"2026-02-05","contributed":{},"value_p50":{}}}]"#,
        m("10000"),
        m("9500.50"),
        m("10100"),
        m("10800"),
        m("20000"),
        m("20400.25")
    );
    let s = parse(&sip_json(&path)).sip.unwrap();
    assert_eq!(s.fan.len(), 2);
    assert_eq!(s.fan[0].date, "2026-01-05");
    assert_eq!(s.fan[0].contributed, dec("10000"));
    assert_eq!(s.fan[0].p10, Some(dec("9500.50")));
    assert_eq!(s.fan[0].p50, Some(dec("10100")));
    assert_eq!(s.fan[0].p90, Some(dec("10800")));
    assert_eq!(s.fan[1].date, "2026-02-05");
    assert_eq!(s.fan[1].p10, None);
    assert_eq!(s.fan[1].p50, Some(dec("20400.25")));
    assert_eq!(s.fan[1].p90, None);
}

#[test]
fn sip_fan_empty_without_path() {
    let s = parse(&sip_json("[]")).sip.unwrap();
    assert!(s.fan.is_empty());
}
