//! Request guards for the loopback bridge: `Host`/`Origin`
//! restrictions and per-route-class token authorization. Kept
//! separate from `http` so each file stays small and single-purpose.

/// Loopback-only: `Host` must name this machine, never a DNS name
/// that could be rebound by a web page.
pub(super) fn host_allowed(headers: &[&str]) -> bool {
    let Some(host) = headers.iter().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("host")
            .then(|| value.trim().to_owned())
    }) else {
        return false;
    };
    let host_only = if let Some(rest) = host.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host.split(':').next().unwrap_or("")
    };
    host_only == "127.0.0.1" || host_only == "localhost" || host_only == "::1"
}

/// CORS-style origin restriction: only the extension origin (or no
/// Origin header, e.g. curl) may call the bridge.
pub(super) fn origin_allowed(headers: &[&str]) -> bool {
    headers
        .iter()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("origin")
                .then(|| value.trim().to_owned())
        })
        .is_none_or(|origin| origin.starts_with("chrome-extension://"))
}

/// Bearer-token or `?token=` check, scoped per route class:
///
/// - `/health` is always allowed (liveness + public identity).
/// - `GET /state` accepts the read-only `state_token` *or* the
///   service token — the state-view credential alone can never
///   reach `/auth/*` or the handoff routes.
/// - `POST /submit/handoff` (create) and
///   `GET /submit/handoff/status` fall through to the service-token
///   default: only the `atc` process that owns the attempt may
///   register or poll it.
/// - `POST /submit/handoff/claim` and `/submit/handoff/ack` require
///   the `handoff_token` *only* — the browser-held capability from
///   the handoff URL fragment. The service token is deliberately
///   rejected here (least privilege: `bridge.json` alone must not
///   be able to fill an official form), and the handoff token is
///   rejected everywhere else (a leaked fragment can never read
///   state, sessions, or other trials).
/// - Everything else (`/auth/*`) requires the service token.
pub(super) fn authorized(
    path: &str,
    query: &str,
    headers: &[&str],
    service_token: &str,
    state_token: &str,
    handoff_token: &str,
) -> bool {
    if path == "/health" {
        return true;
    }
    let presented = headers
        .iter()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("authorization")
                .then(|| value.trim().strip_prefix("Bearer ").map(str::to_owned))
                .flatten()
        })
        .or_else(|| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("token=").map(str::to_owned))
        });
    let Some(t) = presented.filter(|t| !t.is_empty()) else {
        return false;
    };
    match path {
        "/state" => t == state_token || t == service_token,
        "/submit/handoff/claim" | "/submit/handoff/ack" => {
            !handoff_token.is_empty() && t == handoff_token
        }
        _ => t == service_token,
    }
}
