//! `tantra dossier` formatting and parse tests (tantra-ui plan 0012 / gap 0012).
use clap::Parser;
use tantra_app::args::{Cli, CliArgs};
use tantra_app::dossier::{format_dossier_list, format_dossier_show};
use tantra_app::{Command, DossierArgs, OutputFormat};
use tantra_runtime_api::{ResearchDossierResponse, ResearchDossiersListResponse};

const RECEIPT: &str = r#"{"receipt_id":"00000000-0000-4000-8000-000000000002","lakehouse_commit_sha":"abcdef1234567","as_of_ist":"2026-11-27T15:30:00+05:30","backtest_run_ids":["bt-001"],"fee_schedule_id":"zerodha-2026-10","status":"verified"}"#;
const IMPACT: &str = r#"{"total_equity_before":{"amount":"1000000.00","currency":"Inr"},"total_equity_after":{"amount":"1000000.00","currency":"Inr"},"hhi_before":"0.25","hhi_after":"0.26","effective_n_before":"4","effective_n_after":"3.85","max_single_weight_before":"0.4","max_single_weight_after":"0.4","sector_weights_before":[{"sector":"Information Technology","weight":"0.4"}],"sector_weights_after":[{"sector":"Information Technology","weight":"0.36"}],"marginal_correlations":[{"instrument":{"exchange":"NSE","symbol":"RELIANCE"},"correlation":"0.35"}],"single_point_accumulation_flags":[]}"#;

fn plan() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tantra-core/crates/tantra-research/schema/golden/v10/TradePlan__long_signal.json"
    ))
    .unwrap()
}

#[test]
fn list_empty_and_one() {
    let empty: ResearchDossiersListResponse = serde_json::from_str(r#"{"dossiers":[]}"#).unwrap();
    assert_eq!(format_dossier_list(&empty), "No research dossiers yet.");
    let one: ResearchDossiersListResponse = serde_json::from_str(
        r#"{"dossiers":[{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"capital_deployment","claimed_status":"verified","server_status":"partial_unavailable","question":"q","created_at":"2026-11-30T10:00:00Z"}]}"#,
    )
    .unwrap();
    let t = format_dossier_list(&one);
    assert!(t.contains("00000000-0000-4000-8000-000000000001"));
    assert!(t.contains("— q"));
    assert!(t.contains("server:partial_unavailable"));
}

#[test]
fn show_includes_server_check() {
    let json = format!(
        r#"{{"dossier":{{"dossier_id":"00000000-0000-4000-8000-000000000001","use_case":"capital_deployment","question":"Where?","summary":"Add.","portfolio_impact":{IMPACT},"candidates":[{{"plan":{},"rationale":"r","target_weight":"0.05"}}],"receipt":{RECEIPT}}},"server_check":{{"status":"partial_unavailable","checked":["bt-001"],"unverifiable":[]}},"created_at":"2026-11-30T10:00:00Z"}}"#,
        plan()
    );
    let resp: ResearchDossierResponse = serde_json::from_str(&json).unwrap();
    let t = format_dossier_show(&resp).unwrap();
    assert!(t.contains("Server check:"));
    assert!(t.contains("Where?"));
}

#[test]
fn parse_show() {
    let cli =
        Cli::try_parse_from(["tantra", "dossier", "show", "abc", "--format", "json"]).unwrap();
    let args: CliArgs = cli.into();
    assert!(matches!(
        args.command,
        Command::Dossier(DossierArgs::Show { ref id, format: OutputFormat::Json, .. }) if id == "abc"
    ));
}
