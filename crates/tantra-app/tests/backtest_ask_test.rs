//! `tantra ask` backtest prompts (gap 0014): both explicit symbols and named universes run
//! through the runtime, nothing is ever fabricated.

use axum::{Json, Router, routing::get, routing::post};
use serde_json::{Value, json};
use tantra_app::args::OutputFormat;
use tantra_app::handle_backtest_query;
use tantra_app::runner::{CliError, CommandOutcome};

type Bodies = std::sync::Arc<std::sync::Mutex<Vec<Value>>>;

fn stub_server(fail: bool) -> (String, Bodies) {
    let bodies: Bodies = Default::default();
    let cap = bodies.clone();
    let done = move || {
        if fail {
            json!({"run_id":"r1","status":"failed","error":{"code":"not_found","message":"no bars for RELIANCE.NSE"}})
        } else {
            json!({
                "run_id":"r1","status":"completed",
                "metrics":{"trades":7,"net_pnl":"12345.67","sharpe":"1.2345","max_drawdown":"0.0812","total_return":"0.1234"},
                "assumptions":{"slippage":"stub-assumption-marker"}
            })
        }
    };
    let router = Router::new()
        .route(
            "/api/v2/backtests",
            post(move |Json(b): Json<Value>| async move {
                cap.lock().unwrap().push(b);
                Json::<Value>(json!({"data":{"run_id":"r1","status":"running"}}))
            }),
        )
        .route(
            "/api/v2/backtests/:id",
            get(move || async move { Json::<Value>(json!({"data": done()})) }),
        );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _enter = rt.enter();
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        drop(_enter);
        rt.block_on(axum::serve(listener, router).into_future())
            .unwrap();
    });
    (format!("http://{addr}"), bodies)
}

#[test]
fn named_universe_prompt_runs_via_runtime() {
    let prompt = "backtest a monthly-rebalanced NIFTY 30 portfolio with 5 lakh";
    match handle_backtest_query(prompt, OutputFormat::Text, true, None) {
        Some(Err(CliError::Execution(msg))) => {
            assert!(msg.contains("runtime"), "{msg}");
            assert!(msg.contains("--server"), "{msg}");
            assert!(!msg.contains("Sharpe"));
        }
        other => panic!("expected Some(Err(Execution)), got {other:?}"),
    }

    let (server, bodies) = stub_server(false);
    match handle_backtest_query(prompt, OutputFormat::Text, true, Some(&server)) {
        Some(Ok(CommandOutcome::Answer(out))) => {
            for needle in [
                "12345.67",
                "1.2345",
                "0.0812",
                "0.1234",
                "stub-assumption-marker",
            ] {
                assert!(out.contains(needle), "missing {needle}: {out}");
            }
            assert!(!out.contains("gap 0056"), "unexpected gap 0056: {out}");
        }
        other => panic!("expected Answer, got {other:?}"),
    }
    let b = bodies.lock().unwrap();
    let first = b.first().expect("submit body captured");
    assert_eq!(first["universe"], "nifty200_alpha30");
    assert_eq!(first["strategy"], "equal_weight_lot_sip");
    assert_eq!(first["params"]["lots"], 1);
    assert_eq!(first["params"]["ignore_unaffordable"], true);
    assert_eq!(first["params"]["sweep_residual"], true);
    assert!(first["cashflow_schedule"].is_object(), "{first}");
}

#[test]
fn explicit_symbols_without_server_require_runtime() {
    let prompt = "backtest 10L on RELIANCE.NSE, NSE:TCS";
    match handle_backtest_query(prompt, OutputFormat::Text, true, None) {
        Some(Err(CliError::Execution(msg))) => {
            assert!(msg.contains("runtime"), "{msg}");
            assert!(msg.contains("--server"), "{msg}");
        }
        other => panic!("expected Some(Err(Execution)), got {other:?}"),
    }
}

#[test]
fn explicit_symbols_with_stub_runtime_render_runtime_numbers() {
    let (server, bodies) = stub_server(false);
    let prompt = "backtest 10L on RELIANCE.NSE, NSE:TCS with monthly rebalancing";
    match handle_backtest_query(prompt, OutputFormat::Text, true, Some(&server)) {
        Some(Ok(CommandOutcome::Answer(out))) => {
            for needle in [
                "12345.67",
                "1.2345",
                "0.0812",
                "0.1234",
                "stub-assumption-marker",
            ] {
                assert!(out.contains(needle), "missing {needle}: {out}");
            }
            assert!(!out.contains("gap 0056"), "unexpected gap 0056: {out}");
        }
        other => panic!("expected Answer, got {other:?}"),
    }
    {
        let b = bodies.lock().unwrap();
        let first = b.first().expect("submit body captured");
        for k in ["start", "end"] {
            assert!(
                first[k].as_str().is_some_and(|v| !v.is_empty()),
                "{k}: {first}"
            );
        }
        assert_eq!(first["seed"], 42);
    }
    match handle_backtest_query(prompt, OutputFormat::Json, true, Some(&server)) {
        Some(Ok(CommandOutcome::Answer(out))) => {
            let v: Value = serde_json::from_str(&out).unwrap();
            assert_eq!(v["run_id"], "r1");
            assert_eq!(v["metrics"]["trades"], 7);
        }
        other => panic!("expected Answer, got {other:?}"),
    }
}

#[test]
fn failed_run_surfaces_runtime_error() {
    let (server, _) = stub_server(true);
    match handle_backtest_query(
        "backtest 10L on RELIANCE.NSE",
        OutputFormat::Text,
        true,
        Some(&server),
    ) {
        Some(Err(CliError::Execution(msg))) => {
            assert!(msg.contains("no bars for RELIANCE.NSE"), "{msg}")
        }
        other => panic!("expected Err, got {other:?}"),
    }
}

#[test]
fn non_backtest_prompt_returns_none() {
    assert!(handle_backtest_query("what is momentum?", OutputFormat::Text, true, None).is_none());
}

#[test]
fn window_is_derived_from_fixed_now_in_ist() {
    use chrono::TimeZone;
    let (server, bodies) = stub_server(false);
    let now = chrono::Utc.with_ymd_and_hms(2026, 12, 4, 20, 0, 0).unwrap();
    let r = tantra_app::backtest_gen::handle_backtest_query_at(
        "backtest 10L on RELIANCE.NSE",
        OutputFormat::Text,
        true,
        Some(&server),
        now,
    );
    assert!(matches!(r, Some(Ok(_))), "{r:?}");
    let b = bodies.lock().unwrap();
    assert_eq!(b[0]["end"], "2026-12-05");
    assert_eq!(b[0]["start"], "2026-03-30");
}
