//! Sync with the web hub (SPEC "Sync API") on a background thread. Token lives in the OS credential store.
use crate::model::PlannerData;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};

const SERVICE: &str = "app.planner.sync";

/// The hosted Planner website. Replace with your deployment's address before building a release.
pub const HUB_URL: &str = "https://daylit-website.vercel.app";
/// The hub every request goes to; `PLANNER_HUB_URL` overrides it for development and tests.
pub fn hub() -> String { std::env::var("PLANNER_HUB_URL").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| HUB_URL.to_string()) }

pub fn get_token() -> Option<String> { keyring::Entry::new(SERVICE, "token").ok()?.get_password().ok() }
pub fn set_token(v: &str) -> Result<(), String> {
    let e = keyring::Entry::new(SERVICE, "token").map_err(|e| e.to_string())?;
    if v.is_empty() { let _ = e.delete_credential(); Ok(()) } else { e.set_password(v).map_err(|e| e.to_string()) }
}

pub enum SyncResult {
    Ok { env: String, data: PlannerData, display_name: Option<String>, version: i64 },
    /// Cheap change check (SPEC "Smart sync"): has the hub's copy moved past our version?
    Changes { env: String, changed: bool },
    Assistant(Result<AssistantReply, String>),
    Err(String),
    SignedIn { server: String, token: String, username: String, display_name: String },
    AccountName(String),
    AuthErr(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AIModel { pub id: String, pub name: String, pub free: bool, pub preview: bool }
impl AIModel {
    pub fn label(&self) -> String { format!("{}{}", if self.name.is_empty() { &self.id } else { &self.name }, if self.free { " · free tier" } else if self.preview { " · preview" } else { "" }) }
}
pub fn provider_name(p: Option<&str>) -> &'static str { match p { Some("gemini") => "Gemini", Some("anthropic") => "Claude", _ => "AI" } }

pub enum AssistantReply {
    /// Assistant setup; `models` is present when the reply listed them (key saved, or /models).
    Status { enabled: bool, has_key: bool, provider: Option<String>, model: Option<String>, models: Option<Vec<AIModel>> },
    Chat { env: String, reply: String, data: Option<PlannerData> },
}

/// https only, except for a hub on this machine. Returns the trimmed base URL.
pub fn valid_base(server: &str) -> Result<String, String> {
    let base = server.trim().trim_end_matches('/').to_string();
    let lower = base.to_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    let host = rest.and_then(|r| r.split(['/', ':']).next()).unwrap_or("");
    if host.is_empty() || host.starts_with("your-planner") { return Err("This build has no Daylit website address yet (set HUB_URL in sync.rs, or PLANNER_HUB_URL).".into()); }
    if lower.starts_with("http://") && !matches!(host, "localhost" | "127.0.0.1") { return Err("Use https for remote servers".into()); }
    Ok(base)
}

fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).http_status_as_error(false).build().into() }

/// Sends JSON; returns status and parsed body (empty object when the body isn't JSON).
fn call(method: &str, url: &str, token: Option<&str>, body: &Value) -> Result<(u16, Value), String> {
    let a = agent();
    if matches!(method, "GET" | "DELETE") {
        let req = if method == "GET" { a.get(url) } else { a.delete(url) };
        let req = match token { Some(t) => req.header("Authorization", &format!("Bearer {t}")), None => req };
        let mut resp = req.call().map_err(|_| "Can't reach the website. Check your connection.".to_string())?;
        let code = resp.status().as_u16();
        return Ok((code, resp.body_mut().read_json::<Value>().unwrap_or(json!({}))));
    }
    let req = match method { "PUT" => a.put(url), _ => a.post(url) };
    let req = req.header("Content-Type", "application/json");
    let req = match token { Some(t) => req.header("Authorization", &format!("Bearer {t}")), None => req };
    let mut resp = req.send(body.to_string()).map_err(|_| "Can't reach the website. Check the address and your connection.".to_string())?;
    let code = resp.status().as_u16();
    Ok((code, resp.body_mut().read_json::<Value>().unwrap_or(json!({}))))
}
fn error_of(code: u16, v: &Value) -> String { v.get("error").and_then(|e| e.as_str()).map(String::from).unwrap_or_else(|| format!("Server error {code}")) }

pub struct Syncer { tx: Sender<SyncResult>, pub rx: Receiver<SyncResult>, pub running: bool, pub repaint: Option<egui::Context> }

/// Sends a result and wakes the UI (egui only redraws on input or a timer).
fn deliver(tx: &Sender<SyncResult>, repaint: &Option<egui::Context>, r: SyncResult) {
    let _ = tx.send(r);
    if let Some(c) = repaint { c.request_repaint(); }
}

impl Syncer {
    pub fn new() -> Self { let (tx, rx) = channel(); Self { tx, rx, running: false, repaint: None } }

    /// Validates settings synchronously (returns a status message on refusal), then posts on a thread.
    pub fn start(&mut self, server: &str, token: Option<String>, env: &str, device_id: &str, data: &PlannerData) -> Result<(), String> {
        if self.running { return Ok(()); }
        let base = valid_base(server)?;
        let token = token.filter(|t| !t.is_empty()).ok_or("Sign in to sync")?;
        let url = format!("{base}/api/v1/sync");
        let body = json!({ "env": env, "deviceId": device_id, "platform": "windows", "data": serde_json::to_value(data).unwrap_or(Value::Null) });
        let (tx, repaint) = (self.tx.clone(), self.repaint.clone());
        let env = env.to_string();
        self.running = true;
        std::thread::spawn(move || {
            let res = (|| -> Result<(PlannerData, Option<String>, i64), String> {
                let (code, v) = call("POST", &url, Some(&token), &body).map_err(|_| "Offline — will retry".to_string())?;
                match code {
                    200 => {}
                    401 => return Err("Signed out on the website — sign in again".into()),
                    c => return Err(format!("Server error {c} — will retry")),
                }
                let doc = v.get("data").ok_or("Unexpected server reply")?;
                let name = v.pointer("/account/displayName").and_then(|n| n.as_str()).map(String::from);
                let version = v.get("version").and_then(|n| n.as_i64()).unwrap_or(0);
                Ok((PlannerData::load(&doc.to_string())?, name, version))
            })();
            deliver(&tx, &repaint, match res { Ok((data, display_name, version)) => SyncResult::Ok { env, data, display_name, version }, Err(e) => SyncResult::Err(e) });
        });
        Ok(())
    }

    /// GET /api/v1/changes: one cheap read instead of a full sync when nothing changed elsewhere.
    pub fn check_changes(&mut self, server: &str, token: Option<String>, env: &str, since: i64) -> Result<(), String> {
        if self.running { return Ok(()); }
        let base = valid_base(server)?;
        let token = token.filter(|t| !t.is_empty()).ok_or("Sign in to sync")?;
        let url = format!("{base}/api/v1/changes?env={env}&since={since}");
        let (tx, repaint, env) = (self.tx.clone(), self.repaint.clone(), env.to_string());
        self.running = true;
        std::thread::spawn(move || {
            let r = match call("GET", &url, Some(&token), &Value::Null) {
                Ok((200, v)) => SyncResult::Changes { env, changed: v.get("changed").and_then(|c| c.as_bool()).unwrap_or(true) },
                Ok((401, _)) => SyncResult::Err("Signed out on the website — sign in again".into()),
                Ok((c, _)) => SyncResult::Err(format!("Server error {c} — will retry")),
                Err(_) => SyncResult::Err("Offline — will retry".into()),
            };
            deliver(&tx, &repaint, r);
        });
        Ok(())
    }

    /// Claude assistant (SPEC "Assistant"): status, save/remove the user's own key, chat. Replies arrive as SyncResult::Assistant.
    pub fn assistant(&self, server: &str, token: &str, method: &str, path: &str, body: Value, env: String) -> Result<(), String> {
        let base = valid_base(server)?;
        let (tx, repaint, token, path, method) = (self.tx.clone(), self.repaint.clone(), token.to_string(), path.to_string(), method.to_string());
        std::thread::spawn(move || {
            let r = call(&method, &format!("{base}/api/v1/assistant{path}"), Some(&token), &body).and_then(|(code, v)| {
                if code != 200 { return Err(error_of(code, &v)); }
                if path == "/chat" {
                    let data = match v.get("data") { Some(d) if !d.is_null() => Some(PlannerData::load(&d.to_string())?), _ => None };
                    return Ok(AssistantReply::Chat { env, reply: v.get("reply").and_then(|x| x.as_str()).unwrap_or_default().to_string(), data });
                }
                let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                let has_key = v.get("hasKey").and_then(|x| x.as_bool()).unwrap_or(path == "/models" || path == "/model");
                let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
                let models = v.get("models").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|m| Some(AIModel {
                    id: m.get("id")?.as_str()?.to_string(), name: m.get("name").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                    free: m.get("free").and_then(|x| x.as_bool()).unwrap_or(false), preview: m.get("preview").and_then(|x| x.as_bool()).unwrap_or(false),
                })).collect());
                Ok(AssistantReply::Status { enabled, has_key, provider: s("provider"), model: s("model"), models })
            });
            deliver(&tx, &repaint, SyncResult::Assistant(r));
        });
        Ok(())
    }

    /// Username + password → a device token (sent back as SignedIn). The password is not kept.
    pub fn sign_in(&self, server: &str, username: &str, password: &str) -> Result<(), String> {
        let base = valid_base(server)?;
        let body = json!({ "username": username.trim(), "password": password, "platform": "windows",
                           "deviceName": std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "Windows PC".into()) });
        let (tx, repaint, user) = (self.tx.clone(), self.repaint.clone(), username.trim().to_string());
        std::thread::spawn(move || {
            let r = call("POST", &format!("{base}/api/v1/login"), None, &body).and_then(|(code, v)| {
                if code != 200 { return Err(error_of(code, &v)); }
                let token = v.get("token").and_then(|t| t.as_str()).ok_or("Unexpected server reply")?.to_string();
                let username = v.get("username").and_then(|t| t.as_str()).unwrap_or(&user).to_string();
                let display_name = v.get("displayName").and_then(|t| t.as_str()).unwrap_or(&username).to_string();
                Ok(SyncResult::SignedIn { server: base, token, username, display_name })
            });
            deliver(&tx, &repaint, r.unwrap_or_else(SyncResult::AuthErr));
        });
        Ok(())
    }

    /// Account name: free text, shared by every device signed in to this account.
    pub fn set_account_name(&self, server: &str, token: &str, name: &str) -> Result<(), String> {
        let base = valid_base(server)?;
        let (tx, repaint, token, body) = (self.tx.clone(), self.repaint.clone(), token.to_string(), json!({ "displayName": name }));
        std::thread::spawn(move || {
            let r = call("PUT", &format!("{base}/api/v1/account"), Some(&token), &body).and_then(|(code, v)| {
                if code != 200 { return Err(error_of(code, &v)); }
                Ok(SyncResult::AccountName(v.get("displayName").and_then(|n| n.as_str()).unwrap_or_default().to_string()))
            });
            deliver(&tx, &repaint, r.unwrap_or_else(SyncResult::AuthErr));
        });
        Ok(())
    }

    /// Best effort: revoke this device's token on the hub.
    pub fn logout(server: &str, token: &str) {
        if let Ok(base) = valid_base(server) {
            let token = token.to_string();
            std::thread::spawn(move || { let _ = call("POST", &format!("{base}/api/v1/logout"), Some(&token), &json!({})); });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn round_trip_against_local_hub() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let remote = PlannerData { list: vec![crate::model::ListItem { title: "From phone".into(), ..Default::default() }], ..Default::default() };
        let reply = json!({ "data": remote, "serverTime": 0 }).to_string();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = vec![0u8; 65536]; let mut got = Vec::new();
            loop {
                let n = s.read(&mut buf).unwrap(); got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some(h) = text.find("\r\n\r\n") {
                    if text.to_lowercase().contains("transfer-encoding: chunked") { if text.ends_with("0\r\n\r\n") { break; } continue; }
                    let len: usize = text.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
                    if got.len() >= h + 4 + len { break; }
                }
            }
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.len(), reply).unwrap();
            String::from_utf8_lossy(&got).to_string()
        });
        let mut sy = Syncer::new();
        sy.start(&format!("http://127.0.0.1:{port}"), Some("secret".into()), "windows", "dev1", &PlannerData::default()).unwrap();
        let r = sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /api/v1/sync"));
        assert!(request.to_lowercase().contains("authorization: bearer secret"));
        assert!(request.contains("\"platform\":\"windows\""), "{request}");
        match r { SyncResult::Ok { env, data, .. } => { assert_eq!(env, "windows"); assert_eq!(data.list[0].title, "From phone"); } SyncResult::Err(e) => panic!("{e}"), _ => panic!("unexpected") }
    }

    #[test]
    fn refuses_plain_http_remote() {
        let mut sy = Syncer::new();
        assert_eq!(sy.start("http://evil.example", Some("t".into()), "windows", "d", &PlannerData::default()).unwrap_err(), "Use https for remote servers");
        assert!(sy.start("https://YOUR-PLANNER.vercel.app", Some("t".into()), "windows", "d", &PlannerData::default()).is_err(), "placeholder hub must be refused");
        assert_eq!(sy.start("", Some("t".into()), "windows", "d", &PlannerData::default()).unwrap_err(), "This build has no Daylit website address yet (set HUB_URL in sync.rs, or PLANNER_HUB_URL).");
    }

    /// One-shot HTTP server: replies `status` + `body` to the first request and returns the request text.
    fn serve_once(status: u16, body: &'static str) -> (u16, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        (port, std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut buf = vec![0u8; 65536]; let mut got = Vec::new();
            loop {
                let n = s.read(&mut buf).unwrap(); got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some(h) = text.find("\r\n\r\n") {
                    let len: usize = text.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap_or(0);
                    if got.len() >= h + 4 + len { break; }
                }
            }
            write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
            String::from_utf8_lossy(&got).to_string()
        }))
    }

    #[test]
    fn sign_in_success_and_failure() {
        let sy = Syncer::new();
        let (port, server) = serve_once(401, r#"{"error":"Wrong username or password"}"#);
        sy.sign_in(&format!("http://127.0.0.1:{port}"), "alex", "nope nope").unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() { SyncResult::AuthErr(e) => assert_eq!(e, "Wrong username or password"), _ => panic!("expected AuthErr") }
        server.join().unwrap();

        let (port, server) = serve_once(200, r#"{"token":"tok123","username":"alex","displayName":"Alex"}"#);
        sy.sign_in(&format!("http://127.0.0.1:{port}/"), " alex ", "correct horse").unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() {
            SyncResult::SignedIn { server: base, token, username, display_name } => {
                assert_eq!((token.as_str(), username.as_str(), display_name.as_str()), ("tok123", "alex", "Alex"));
                assert_eq!(base, format!("http://127.0.0.1:{port}"));
            }
            _ => panic!("expected SignedIn"),
        }
        let req = server.join().unwrap();
        assert!(req.starts_with("POST /api/v1/login"));
        assert!(req.contains("\"platform\":\"windows\"") && req.contains("\"username\":\"alex\""), "{req}");
        assert_eq!(sy.sign_in("ftp://x", "a", "b").unwrap_err(), "This build has no Daylit website address yet (set HUB_URL in sync.rs, or PLANNER_HUB_URL).");
    }

    #[test]
    fn rename_account() {
        let sy = Syncer::new();
        let (port, server) = serve_once(200, r#"{"username":"alex","displayName":"Alex P"}"#);
        sy.set_account_name(&format!("http://127.0.0.1:{port}"), "tok123", "Alex P").unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() { SyncResult::AccountName(n) => assert_eq!(n, "Alex P"), _ => panic!("expected AccountName") }
        let req = server.join().unwrap();
        assert!(req.starts_with("PUT /api/v1/account") && req.to_lowercase().contains("authorization: bearer tok123"), "{req}");
    }

    #[test]
    fn change_check_and_assistant_reply() {
        let mut sy = Syncer::new();
        let (port, server) = serve_once(200, r#"{"version":42,"changed":false}"#);
        sy.check_changes(&format!("http://127.0.0.1:{port}"), Some("tok".into()), "combined", 42).unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() { SyncResult::Changes { env, changed } => { assert_eq!(env, "combined"); assert!(!changed); } _ => panic!("expected Changes") }
        let req = server.join().unwrap();
        assert!(req.starts_with("GET /api/v1/changes?env=combined&since=42"), "{req}");
        sy.running = false;

        let (port, server) = serve_once(200, r#"{"reply":"Created Launch","changed":true,"version":43,"data":{"projects":[{"id":"p1","name":"Launch","tasks":[{"id":"t1","title":"Copy","status":"doing"},{"id":"t2","title":"Build","status":"done"}],"updatedAt":5}]}}"#);
        sy.assistant(&format!("http://127.0.0.1:{port}"), "tok", "POST", "/chat", json!({"env":"combined","messages":[{"role":"user","text":"hi"}]}), "combined".into()).unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() {
            SyncResult::Assistant(Ok(AssistantReply::Chat { reply, data: Some(d), .. })) => {
                assert_eq!(reply, "Created Launch");
                let p = &d.projects[0];
                assert_eq!((p.done(), p.current().map(|t| t.title.as_str()), p.progress()), (1, Some("Copy"), 0.5));
            }
            _ => panic!("expected chat reply with data"),
        }
        let req = server.join().unwrap();
        assert!(req.starts_with("POST /api/v1/assistant/chat") && req.contains("\"text\":\"hi\""), "{req}");

        let (port, server) = serve_once(200, r#"{"hasKey":true,"provider":"gemini","model":"gemini-2.5-flash","models":[{"id":"gemini-2.5-flash","name":"Gemini 2.5 Flash","free":true,"preview":false},{"id":"gemini-2.5-pro","name":"Gemini 2.5 Pro","free":false,"preview":false}]}"#);
        sy.assistant(&format!("http://127.0.0.1:{port}"), "tok", "PUT", "/key", json!({"apiKey":"AIzaTEST","provider":"gemini"}), "combined".into()).unwrap();
        match sy.rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap() {
            SyncResult::Assistant(Ok(AssistantReply::Status { has_key: true, provider: Some(p), model: Some(m), models: Some(ms), .. })) => {
                assert_eq!((p.as_str(), m.as_str(), ms.len()), ("gemini", "gemini-2.5-flash", 2));
                assert_eq!(ms[0].label(), "Gemini 2.5 Flash · free tier");
            }
            _ => panic!("expected gemini status"),
        }
        assert!(server.join().unwrap().contains("\"provider\":\"gemini\""));
    }
}
