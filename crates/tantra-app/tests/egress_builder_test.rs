//! Integration tests for Plan 0028 Phase E: egress HTTP client builder and
//! TUI session status rendering.

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use tantra_app::{build_blocking_http_client, local_runtime_egress};
use tantra_core::{EgressConfig, EgressError, SecretString};
use tantra_runtime_api::SessionStatusDto;

#[test]
fn local_runtime_egress_defaults_to_loopback_no_proxy_and_builds_client() {
    let cfg = local_runtime_egress();
    assert!(cfg.bind_addr.is_none());
    assert!(cfg.proxy_url.is_none());
    assert_eq!(
        cfg.no_proxy,
        vec![
            "127.0.0.1".to_string(),
            "localhost".to_string(),
            "::1".to_string(),
        ]
    );
    assert!(cfg.validate().is_ok());

    let client = build_blocking_http_client(&cfg, Duration::from_secs(5))
        .expect("loopback egress config should build a blocking HTTP client");
    drop(client);
}

#[test]
fn build_blocking_http_client_supports_explicit_bind_and_proxy() {
    let cfg = EgressConfig {
        bind_addr: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        proxy_url: Some(SecretString::new("http://127.0.0.1:8888")),
        no_proxy: vec!["127.0.0.1".to_string(), "localhost".to_string()],
    };
    let client = build_blocking_http_client(&cfg, Duration::from_secs(2))
        .expect("valid proxy + bind_addr should build a blocking HTTP client");
    drop(client);
}

#[test]
fn build_blocking_http_client_rejects_invalid_egress_config() {
    let bad_scheme = EgressConfig {
        bind_addr: None,
        proxy_url: Some(SecretString::new("ftp://proxy.internal:8080")),
        no_proxy: Vec::new(),
    };
    let err = build_blocking_http_client(&bad_scheme, Duration::from_secs(2))
        .expect_err("unsupported proxy scheme must be rejected");
    assert!(matches!(err, EgressError::InvalidConfig(_)));

    let empty_no_proxy = EgressConfig {
        bind_addr: None,
        proxy_url: None,
        no_proxy: vec!["   ".to_string()],
    };
    let err = build_blocking_http_client(&empty_no_proxy, Duration::from_secs(2))
        .expect_err("blank no_proxy entry must be rejected");
    assert!(matches!(err, EgressError::InvalidConfig(_)));
}

#[cfg(feature = "tui")]
#[test]
fn format_session_status_line_renders_none_active_and_held_by_other() {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use tantra_app::tui::{TuiApp, draw, format_session_status_line};

    assert_eq!(format_session_status_line(None), "session: paper");

    let active = SessionStatusDto {
        active: true,
        holder: Some("node-a".to_string()),
        epoch: Some(1),
        state: "active".to_string(),
        ticker_state: "active".to_string(),
        egress_ok: true,
        held_by_other: false,
    };
    assert_eq!(
        format_session_status_line(Some(&active)),
        "session: active (epoch 1)"
    );

    let held = SessionStatusDto {
        active: false,
        holder: Some("node-b".to_string()),
        epoch: Some(2),
        state: "held_by_other".to_string(),
        ticker_state: "inactive".to_string(),
        egress_ok: true,
        held_by_other: true,
    };
    assert_eq!(
        format_session_status_line(Some(&held)),
        "session: held_by_other"
    );

    let mut app = TuiApp::new();
    app.session_status = Some(active);
    let mut terminal = Terminal::new(TestBackend::new(120, 24)).unwrap();
    terminal.draw(|f| draw(f, &app)).unwrap();
    let buf = terminal.backend().buffer();
    let rendered: String = (0..24)
        .map(|y| (0..120).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(rendered.contains("session: active (epoch 1)"));
}
