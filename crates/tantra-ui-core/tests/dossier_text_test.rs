//! Dossier plain-text renderer tests (tantra-ui plan 0012 / gap 0012).
use tantra_research::ResearchDossier;
use tantra_ui_core::{ResearchDossierViewModel, dossier_text_lines};

const RECEIPT: &str = r#"{"receipt_id":"00000000-0000-4000-8000-000000000002","lakehouse_commit_sha":"abcdef1234567","as_of_ist":"2026-11-27T15:30:00+05:30","backtest_run_ids":["bt-001"],"fee_schedule_id":"zerodha-2026-10","status":"verified"}"#;
const IMPACT: &str = r#"{"total_equity_before":{"amount":"1000000.00","currency":"Inr"},"total_equity_after":{"amount":"1000000.00","currency":"Inr"},"hhi_before":"0.25","hhi_after":"0.26","effective_n_before":"4","effective_n_after":"3.85","max_single_weight_before":"0.4","max_single_weight_after":"0.4","sector_weights_before":[{"sector":"Information Technology","weight":"0.4"}],"sector_weights_after":[{"sector":"Information Technology","weight":"0.36"}],"marginal_correlations":[{"instrument":{"exchange":"NSE","symbol":"RELIANCE"},"correlation":"0.35"}],"single_point_accumulation_flags":[]}"#;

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

fn lines(json: &str) -> Vec<String> {
    let d: ResearchDossier = serde_json::from_str(json).unwrap();
    dossier_text_lines(&ResearchDossierViewModel::from_dossier(&d).unwrap())
}

fn deploy() -> String {
    format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"capital_deployment","question":"Where?","summary":"Add RELIANCE.","portfolio_impact":{IMPACT},"candidates":[{{"plan":{},"rationale":"Momentum breakout","target_weight":"0.05"}}],"receipt":{RECEIPT}}}"#,
        plan()
    )
}

#[test]
fn capital_deployment_sections() {
    let l = lines(&deploy());
    assert!(l[0].ends_with("— Where?"));
    assert!(l.iter().any(|x| x.starts_with("Dossier 00000000-")));
    assert!(
        l.iter()
            .any(|x| x.starts_with("Seal: ") && x.contains("zerodha-2026-10"))
    );
    assert!(l.iter().any(|x| x.starts_with("Concentration — ")));
    assert!(l.contains(&"  Sector Information Technology: 0.4 → 0.36 (-0.04)".to_string()));
    assert!(l.contains(&"Candidates".to_string()));
    assert!(l.iter().any(|x| x == "    Momentum breakout"));
    assert!(l.iter().any(|x| x.contains("weight 0.05")));
}

#[test]
fn options_refused_section() {
    let json = format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"options_suitability","question":"Q","summary":"S","options_check":{{"available_capital":{},"required_premium_or_margin":{},"round_trip_fees":{},"fee_drag_bps":"80","max_loss":{},"max_loss_pct_of_capital":"130","breakeven_move_pct":"1.2","iv_expected_move_1sigma_pct":"2.5","theta_per_day":{},"verdict":{{"verdict":"refused","reasons":[{{"code":"margin_exceeds_capital","detail":"x"}}]}}}},"candidates":[],"receipt":{RECEIPT}}}"#,
        m("100000"),
        m("150000"),
        m("200"),
        m("130000"),
        m("-50")
    );
    let l = lines(&json);
    assert!(
        l.iter().any(|x| x.starts_with("Options — Refused")),
        "{l:?}"
    );
    assert!(l.iter().any(|x| x.starts_with("  • ")));
}

#[test]
fn deterministic() {
    assert_eq!(lines(&deploy()), lines(&deploy()));
}

#[test]
fn sip_table() {
    let json = format!(
        r#"{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"recurring_savings_plan","question":"Q","summary":"S","cash_flow":{{"schedule":{{"initial_capital":{},"periodic_amount":{},"cadence":{{"kind":"monthly_ist_day","day":5}},"installments":24,"start_date_ist":"2026-01-05"}},"total_contributed":{},"xirr":"0.12","max_drawdown_pct":"8.5"}},"candidates":[],"receipt":{RECEIPT}}}"#,
        m("0"),
        m("10000"),
        m("240000")
    );
    let l = lines(&json);
    assert!(l.contains(&"SIP plan".to_string()));
    assert!(l.contains(&"  Date        Amount      Cumulative".to_string()));
    assert!(l.last().unwrap().ends_with("240000"));
}
