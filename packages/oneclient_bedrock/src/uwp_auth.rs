//! Ephemeral loopback HTTP broker that supplies fresh XSTS tokens and Xbox Live identity
//! claims (`XboxUserId`, `Gamertag`, `AgeGroup`, `Privileges`) to Linux UWP `uwp_compat.dll`
//! using the user's already-signed-in OneClient Microsoft account (never passing OAuth
//! refresh tokens into the Wine process).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::{BedrockError, BedrockResult};

const XSTS_CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const DEFAULT_RELYING_PARTY: &str = "http://xboxlive.com";

#[derive(Debug, Clone)]
pub struct UwpXblAuthConfig {
    pub xbl_user_token: String,
    pub xsts_token: String,
    pub user_hash: String,
    pub xuid: String,
    pub gamertag: String,
    pub age_group: String,
    pub privileges: String,
}

#[derive(Debug, Clone)]
struct CachedXsts {
    token: String,
    uhs: String,
    xuid: String,
    gamertag: String,
    age_group: String,
    privileges: String,
    fetched_at: Instant,
}

pub struct UwpAuthBrokerHandle {
    pub url: String,
    pub token: String,
    shutdown_tx: watch::Sender<bool>,
}

impl UwpAuthBrokerHandle {
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }
}

impl Drop for UwpAuthBrokerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct BrokerState {
    auth_token: String,
    xbl_user_token: String,
    http: Client,
    fallback: CachedXsts,
    cache: Mutex<HashMap<String, CachedXsts>>,
}

pub async fn start_uwp_auth_broker(cfg: UwpXblAuthConfig) -> BedrockResult<UwpAuthBrokerHandle> {
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|e| BedrockError::Platform {
        code: "ERR_UWP_AUTH_BROKER".into(),
        message: format!("failed to bind UWP Xbox auth broker: {e}"),
    })?;
    let addr = listener.local_addr()?;
    let bearer = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

    let fallback = CachedXsts {
        token: cfg.xsts_token,
        uhs: cfg.user_hash,
        xuid: cfg.xuid,
        gamertag: cfg.gamertag,
        age_group: if cfg.age_group.trim().is_empty() {
            "Adult".to_string()
        } else {
            cfg.age_group
        },
        privileges: cfg.privileges,
        fetched_at: Instant::now(),
    };

    let mut initial_cache = HashMap::new();
    initial_cache.insert(DEFAULT_RELYING_PARTY.to_string(), fallback.clone());

    let http = Client::builder()
        .user_agent("OneClient-BedrockEngine/1.0")
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_default();

    let state = Arc::new(BrokerState {
        auth_token: bearer.clone(),
        xbl_user_token: cfg.xbl_user_token,
        http,
        fallback,
        cache: Mutex::new(initial_cache),
    });

    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                accepted = listener.accept() => {
                    let Ok((stream, _)) = accepted else {
                        break;
                    };
                    let st = Arc::clone(&state);
                    tokio::spawn(async move {
                        let _ = handle_connection(stream, st).await;
                    });
                }
            }
        }
    });

    Ok(UwpAuthBrokerHandle {
        url: format!("http://{addr}/xbl-token"),
        token: bearer,
        shutdown_tx,
    })
}

pub fn relying_party_for_url(raw_url: &str) -> String {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return DEFAULT_RELYING_PARTY.to_string();
    }
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return DEFAULT_RELYING_PARTY.to_string();
    };
    let Some(host) = parsed.host_str() else {
        return DEFAULT_RELYING_PARTY.to_string();
    };
    let lower_host = host.to_ascii_lowercase();
    if lower_host == "xboxlive.com" || lower_host.ends_with(".xboxlive.com") {
        return DEFAULT_RELYING_PARTY.to_string();
    }
    let scheme = parsed.scheme().to_ascii_lowercase();
    if matches!(scheme.as_str(), "http" | "https") {
        if let Some(port) = parsed.port() {
            return format!("{scheme}://{lower_host}:{port}/");
        }
        return format!("{scheme}://{lower_host}/");
    }
    DEFAULT_RELYING_PARTY.to_string()
}

fn sanitize_line_value(raw: &str) -> String {
    raw.chars().filter(|c| !matches!(c, '\r' | '\n')).collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn handle_connection(mut stream: TcpStream, state: Arc<BrokerState>) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let header_end = loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos;
        }
        if buf.len() > 16 * 1024 {
            write_http(&mut stream, 431, "request headers too large\n").await?;
            return Ok(());
        }
    };

    let header_text = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let path = parts.next().unwrap_or_default().to_string();

    let mut content_len = 0usize;
    let mut auth_header: Option<String> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0).min(8192);
            } else if k.eq_ignore_ascii_case("authorization") {
                auth_header = Some(v.trim().to_string());
            }
        }
    }

    let body_start = header_end + 4;
    while buf.len() < body_start + content_len {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body_end = (body_start + content_len).min(buf.len());
    let body_text = String::from_utf8_lossy(&buf[body_start..body_end]).to_string();

    if method != "POST" || path != "/xbl-token" {
        write_http(&mut stream, 404, "not found\n").await?;
        return Ok(());
    }

    let expected_auth = format!("Bearer {}", state.auth_token);
    let authorized = auth_header
        .as_deref()
        .is_some_and(|got| constant_time_eq(got.as_bytes(), expected_auth.as_bytes()));
    if !authorized {
        write_http(&mut stream, 401, "unauthorized\n").await?;
        return Ok(());
    }

    let mut target_url = String::new();
    for line in body_text.lines() {
        if let Some((k, v)) = line.split_once('=')
            && k.trim().eq_ignore_ascii_case("url")
        {
            target_url = v.trim().to_string();
            break;
        }
    }
    if target_url.is_empty() {
        for pair in body_text.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && k.trim().eq_ignore_ascii_case("url")
            {
                target_url = v.trim().to_string();
                break;
            }
        }
    }

    let rp = relying_party_for_url(&target_url);
    let creds = resolve_xsts_for_rp(&state, &rp).await;

    let payload = format!(
        "token=XBL3.0 x={};{}\nxuid={}\ngamertag={}\nage_group={}\nprivileges={}\nsandbox=RETAIL\nenvironment=prod\n",
        sanitize_line_value(&creds.uhs),
        sanitize_line_value(&creds.token),
        sanitize_line_value(&creds.xuid),
        sanitize_line_value(&creds.gamertag),
        sanitize_line_value(&creds.age_group),
        sanitize_line_value(&creds.privileges),
    );
    write_http(&mut stream, 200, &payload).await
}

async fn write_http(stream: &mut TcpStream, code: u16, body: &str) -> std::io::Result<()> {
    let reason = match code {
        200 => "OK",
        401 => "Unauthorized",
        404 => "Not Found",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.flush().await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XstsResp {
    #[serde(default)]
    #[serde(rename = "XErr")]
    x_err: u64,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    display_claims: Option<XstsDisplayClaims>,
}

#[derive(Debug, Deserialize)]
struct XstsDisplayClaims {
    #[serde(default)]
    xui: Vec<XstsXuiClaim>,
}

#[derive(Debug, Deserialize)]
struct XstsXuiClaim {
    uhs: String,
    #[serde(default)]
    xid: Option<String>,
    #[serde(default)]
    gtg: Option<String>,
    #[serde(default)]
    agg: Option<String>,
    #[serde(default)]
    prv: Option<String>,
}

async fn resolve_xsts_for_rp(state: &BrokerState, rp: &str) -> CachedXsts {
    {
        let cache = state.cache.lock().await;
        if let Some(entry) = cache.get(rp)
            && entry.fetched_at.elapsed() < XSTS_CACHE_TTL
        {
            return entry.clone();
        }
    }

    let req = state
        .http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .header("Accept", "application/json")
        .header("x-xbl-contract-version", "1")
        .json(&json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [&state.xbl_user_token],
            },
            "RelyingParty": rp,
            "TokenType": "JWT",
        }))
        .send()
        .await;

    if let Ok(resp) = req
        && resp.status().is_success()
        && let Ok(parsed) = resp.json::<XstsResp>().await
        && parsed.x_err == 0
        && let Some(token) = parsed.token
        && let Some(claim) = parsed.display_claims.and_then(|c| c.xui.into_iter().next())
    {
        let fresh = CachedXsts {
            token,
            uhs: claim.uhs,
            xuid: claim.xid.unwrap_or_else(|| state.fallback.xuid.clone()),
            gamertag: claim.gtg.unwrap_or_else(|| state.fallback.gamertag.clone()),
            age_group: claim.agg.unwrap_or_else(|| state.fallback.age_group.clone()),
            privileges: claim.prv.unwrap_or_else(|| state.fallback.privileges.clone()),
            fetched_at: Instant::now(),
        };
        state.cache.lock().await.insert(rp.to_string(), fresh.clone());
        return fresh;
    }

    state.fallback.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relying_party_maps_xboxlive_and_external_hosts() {
        assert_eq!(relying_party_for_url(""), "http://xboxlive.com");
        assert_eq!(
            relying_party_for_url("https://userpresence.xboxlive.com/users/xuid(123)"),
            "http://xboxlive.com"
        );
        assert_eq!(
            relying_party_for_url("https://xboxlive.com"),
            "http://xboxlive.com"
        );
        assert_eq!(
            relying_party_for_url("https://pocket.realms.minecraft.net/worlds"),
            "https://pocket.realms.minecraft.net/"
        );
    }

    #[tokio::test]
    async fn broker_rejects_unauthorized_and_serves_preseeded_xbl_token() {
        let handle = start_uwp_auth_broker(UwpXblAuthConfig {
            xbl_user_token: "xbl-user".into(),
            xsts_token: "xsts-tok".into(),
            user_hash: "123456".into(),
            xuid: "2535412345678".into(),
            gamertag: "ToasterTest".into(),
            age_group: "Adult".into(),
            privileges: "191 192".into(),
        })
        .await
        .expect("broker starts");

        let client = reqwest::Client::new();
        let unauth = client
            .post(&handle.url)
            .body("url=https://userpresence.xboxlive.com/")
            .send()
            .await
            .expect("http send");
        assert_eq!(unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

        let ok = client
            .post(&handle.url)
            .bearer_auth(&handle.token)
            .body("url=https://userpresence.xboxlive.com/users/xuid(1)")
            .send()
            .await
            .expect("http send");
        assert_eq!(ok.status(), reqwest::StatusCode::OK);
        let text = ok.text().await.expect("body");
        assert!(text.contains("token=XBL3.0 x=123456;xsts-tok\n"));
        assert!(text.contains("xuid=2535412345678\n"));
        assert!(text.contains("gamertag=ToasterTest\n"));
        assert!(text.contains("age_group=Adult\n"));
        assert!(text.contains("privileges=191 192\n"));
        assert!(text.contains("sandbox=RETAIL\n"));
        assert!(text.contains("environment=prod\n"));
        handle.shutdown();
    }
}
