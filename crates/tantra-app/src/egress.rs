//! Outbound HTTP egress configuration for local runtime and CLI calls (Plan 0028 Phase E).
//!
//! Centralizes `reqwest::blocking::Client` construction so `tantra-app` enforces
//! [`tantra_core::EgressConfig`] (`bind_addr`, `proxy_url`, `no_proxy`) and never
//! silently inherits ambient proxy environment variables.

use std::time::Duration;

use tantra_core::{EgressConfig, EgressError};

/// Default [`EgressConfig`] for loopback calls to a local `tantra-runtime` instance.
///
/// Sets `no_proxy` to `["127.0.0.1", "localhost", "::1"]` so local runtime
/// traffic bypasses any configured outbound proxy.
pub fn local_runtime_egress() -> EgressConfig {
    EgressConfig {
        bind_addr: None,
        proxy_url: None,
        no_proxy: vec![
            "127.0.0.1".to_owned(),
            "localhost".to_owned(),
            "::1".to_owned(),
        ],
    }
}

/// Configure a [`reqwest::blocking::ClientBuilder`] enforcing [`EgressConfig`] and `timeout`.
pub fn blocking_http_client_builder(
    config: &EgressConfig,
    timeout: Duration,
) -> Result<reqwest::blocking::ClientBuilder, EgressError> {
    config.validate()?;

    let mut builder = reqwest::blocking::Client::builder().timeout(timeout);

    if let Some(addr) = config.bind_addr {
        builder = builder.local_address(addr);
    }

    if let Some(proxy_url) = &config.proxy_url {
        let mut proxy = reqwest::Proxy::all(proxy_url.expose_secret())
            .map_err(|e| EgressError::InvalidConfig(format!("invalid proxy_url: {e}")))?;
        if !config.no_proxy.is_empty() {
            let no_proxy = reqwest::NoProxy::from_string(&config.no_proxy.join(","));
            proxy = proxy.no_proxy(no_proxy);
        }
        builder = builder.proxy(proxy);
    } else {
        // Explicit EgressConfig is authoritative; ignore ambient HTTP_PROXY env vars.
        builder = builder.no_proxy();
    }

    Ok(builder)
}

/// Build a [`reqwest::blocking::Client`] enforcing [`EgressConfig`] and `timeout`.
pub fn build_blocking_http_client(
    config: &EgressConfig,
    timeout: Duration,
) -> Result<reqwest::blocking::Client, EgressError> {
    blocking_http_client_builder(config, timeout)?
        .build()
        .map_err(|e| EgressError::CheckFailed(format!("failed to build HTTP client: {e}")))
}
