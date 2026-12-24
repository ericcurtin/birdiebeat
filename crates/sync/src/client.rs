// SPDX-License-Identifier: Apache-2.0
use crate::{parse, Round, SyncError};
use birdiebeat_core::Shot;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fmt, thread, time::Duration};
use ureq::{
    http::Response,
    tls::{RootCerts, TlsConfig, TlsProvider},
    Agent, Body,
};

const PORTAL: &str = "https://portal.gsprogolf.com";
const USER_AGENT: &str = concat!("BirdieBeat/", env!("CARGO_PKG_VERSION"));
const PAUSE: Duration = Duration::from_secs(3);
const MAX_REPLY: u64 = 64 * 1024 * 1024;

/// Every address this client may call. None of them changes or deletes anything.
#[derive(Clone, Copy)]
enum Endpoint {
    SignIn,
    RoundsPage,
    Rounds,
    Shots,
}

impl Endpoint {
    fn path(self) -> &'static str {
        match self {
            Endpoint::SignIn => "/Identity/Account/Login",
            Endpoint::RoundsPage => "/analytics/rounds",
            Endpoint::Rounds => "/analytics/rounds/LoadData",
            Endpoint::Shots => "/analytics/shots/LoadData",
        }
    }
}

/// A signed-in session. It never holds the password.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    cookies: BTreeMap<String, String>,
    player: String,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Session { .. }")
    }
}

pub struct Client {
    agent: Agent,
    base: String,
    pause: Duration,
}

impl Default for Client {
    fn default() -> Self {
        Client::at(PORTAL, PAUSE)
    }
}

impl Client {
    /// A client for another address, used by the tests with a local mock.
    pub fn at(base: &str, pause: Duration) -> Client {
        let tls = if cfg!(target_os = "android") {
            TlsConfig::builder().provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki)
        } else {
            TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier)
        };
        let agent = Agent::config_builder()
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .tls_config(tls.build())
            .build()
            .into();
        Client { agent, base: base.trim_end_matches('/').to_string(), pause }
    }

    pub fn rest(&self) {
        thread::sleep(self.pause);
    }

    pub fn sign_in(&self, email: &str, password: &str) -> Result<Session, SyncError> {
        let mut cookies = BTreeMap::new();
        let mut page = self.get(Endpoint::SignIn, &mut cookies)?;
        if page.status().as_u16() != 200 {
            return Err(SyncError::Unexpected);
        }
        let html = text(&mut page)?;
        let token = parse::form_token(&html).ok_or(SyncError::Unexpected)?;
        let form = [
            ("Input.Email", email),
            ("Input.Password", password),
            ("Input.RememberMe", "true"),
            ("__RequestVerificationToken", &token),
        ];
        let body = form.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&");
        self.rest();
        let reply = self
            .agent
            .post(self.url(Endpoint::SignIn))
            .header("Cookie", header(&cookies))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(body.as_str())
            .map_err(offline)?;
        let reply = accept(reply, &mut cookies)?;
        // A good sign-in redirects; a rejected one shows the form again.
        let target = location(&reply);
        if !reply.status().is_redirection() {
            return Err(SyncError::WrongPassword);
        }
        if target.contains("2fa") {
            return Err(SyncError::SecondFactor);
        }
        if target.contains("Lockout") {
            return Err(SyncError::WrongPassword);
        }
        self.rest();
        let mut page = self.get(Endpoint::RoundsPage, &mut cookies)?;
        if page.status().is_redirection() {
            return Err(SyncError::WrongPassword);
        }
        let player = parse::selected_player(&text(&mut page)?).ok_or(SyncError::Unexpected)?;
        Ok(Session { cookies, player })
    }

    pub fn rounds(&self, session: &Session) -> Result<Vec<Round>, SyncError> {
        let body = json!({
            "selectedPlayer": session.player,
            "analyticsType": "Rounds",
            "refreshCache": false,
        });
        parse::rounds(&self.load(Endpoint::Rounds, session, body)?)
    }

    pub fn shots(&self, session: &Session, round: &Round) -> Result<Vec<Shot>, SyncError> {
        let body = json!({
            "selectedPlayer": session.player,
            "analyticsType": "Shots",
            "refreshCache": false,
            "roundKeyPlayerKey": round.score.key,
        });
        parse::shots(&self.load(Endpoint::Shots, session, body)?)
    }

    fn load(&self, endpoint: Endpoint, session: &Session, body: Value) -> Result<Value, SyncError> {
        let reply = self
            .agent
            .post(self.url(endpoint))
            .header("Cookie", header(&session.cookies))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(offline)?;
        let mut reply = accept(reply, &mut BTreeMap::new())?;
        if reply.status().is_redirection() {
            return Err(SyncError::SignedOut);
        }
        let value: Value = serde_json::from_str(&text(&mut reply)?).map_err(|_| SyncError::SignedOut)?;
        if value.get("status").and_then(Value::as_str) == Some("cacheUnavailable") {
            return Err(SyncError::Unavailable);
        }
        Ok(value)
    }

    fn get(&self, endpoint: Endpoint, cookies: &mut BTreeMap<String, String>) -> Result<Response<Body>, SyncError> {
        let reply = self.agent.get(self.url(endpoint)).header("Cookie", header(cookies)).call().map_err(offline)?;
        accept(reply, cookies)
    }

    fn url(&self, endpoint: Endpoint) -> String {
        format!("{}{}", self.base, endpoint.path())
    }
}

fn offline(_: ureq::Error) -> SyncError {
    SyncError::Offline
}

/// Turns refusals into errors and collects cookies.
fn accept(reply: Response<Body>, cookies: &mut BTreeMap<String, String>) -> Result<Response<Body>, SyncError> {
    let retry = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(retry_minutes);
    match reply.status().as_u16() {
        429 => return Err(SyncError::SlowDown(retry.unwrap_or(crate::MIN_MINUTES_BETWEEN))),
        503 if retry.is_some() => return Err(SyncError::SlowDown(retry.unwrap_or_default())),
        401 => return Err(SyncError::SignedOut),
        code @ 400..=499 => return Err(SyncError::Refused(code)),
        500.. => return Err(SyncError::Unavailable),
        _ => {}
    }
    for value in reply.headers().get_all("set-cookie") {
        let Some((name, rest)) = value.to_str().ok().and_then(|v| v.split_once('=')) else { continue };
        let value = rest.split(';').next().unwrap_or_default();
        if value.is_empty() {
            cookies.remove(name.trim());
        } else {
            cookies.insert(name.trim().to_string(), value.to_string());
        }
    }
    Ok(reply)
}

/// `Retry-After` is either seconds or a date.
fn retry_minutes(value: &str) -> Option<i64> {
    let seconds = match value.trim().parse::<i64>() {
        Ok(s) => s,
        Err(_) => {
            let at = chrono::DateTime::parse_from_rfc2822(value.trim()).ok()?;
            (at.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_seconds()
        }
    };
    Some((seconds.max(0).saturating_add(59) / 60).clamp(1, crate::MAX_BREAK))
}

fn location(reply: &Response<Body>) -> String {
    reply.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
}

fn text(reply: &mut Response<Body>) -> Result<String, SyncError> {
    reply.body_mut().with_config().limit(MAX_REPLY).read_to_string().map_err(offline)
}

fn header(cookies: &BTreeMap<String, String>) -> String {
    cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
