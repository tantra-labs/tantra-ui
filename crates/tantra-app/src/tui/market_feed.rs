//! TUI view of the shared runtime market feed (`crate::market_feed`) plus the
//! connection-aware target resolution that needs [`AgentConnection`].

use crate::market_feed::{DEFAULT_RUNTIME_BASE as DEFAULT_BASE, base_of as base_of_url};
use crate::tui::agent_link::AgentConnection;

pub use crate::market_feed::*;

/// REST base (`scheme://host[:port]`) for the connection.
pub fn runtime_base(conn: &AgentConnection) -> String {
    match conn {
        AgentConnection::Remote { url, .. } => base_of_url(url),
        _ => DEFAULT_BASE.to_string(),
    }
}

/// Resolve the REST base and bearer token. Precedence: explicit flags (`--server`,
/// `--token-file`, carried by a `Remote` connection), then the `tantra.jsonc` `runtime`
/// block `(url, token)`, then the default base with no token. A config token is only sent to
/// the config's own host, never to a different `--server`.
pub fn resolve_runtime_target(
    conn: &AgentConnection,
    cfg: Option<(&str, Option<&str>)>,
) -> (String, Option<String>) {
    match conn {
        AgentConnection::Remote { url, token } => {
            let base = base_of_url(url);
            let token = token.clone().or_else(|| {
                cfg.and_then(|(cu, ct)| if base_of_url(cu) == base { ct } else { None })
                    .map(str::to_string)
            });
            (base, token)
        }
        _ => match cfg {
            Some((url, token)) => (base_of_url(url), token.map(str::to_string)),
            None => (DEFAULT_BASE.to_string(), None),
        },
    }
}
