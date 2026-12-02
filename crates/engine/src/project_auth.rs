//! Better Auth email/password sessions. Passwords never enter command parameters or persistent preferences.
use serde_json::{Value, json};
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Auth {
    generation: u64,
    token: Option<String>,
    user: Option<Value>,
}
static AUTH: LazyLock<Mutex<Auth>> = LazyLock::new(|| Mutex::new(Auth::default()));
fn lock() -> std::sync::MutexGuard<'static, Auth> {
    AUTH.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
pub fn token() -> Result<String, String> {
    lock().token.clone().ok_or_else(|| "Sign in before accessing project drawings".into())
}
pub fn status() -> Value {
    let a = lock();
    json!({"revision":a.generation,"signedIn":a.token.is_some(),"user":a.user})
}
pub fn sign_out() -> Result<Value, String> {
    let token = {
        let mut a = lock();
        a.generation = a.generation.wrapping_add(1);
        a.user = None;
        a.token.take()
    };
    if let Some(token) = token {
        request("sign-out", json!({}), Some(&token))
            .map_err(|_| "Signed out locally, but the server session could not be revoked. It remains valid until expiry.".to_string())?;
    }
    Ok(json!({"signedIn":false}))
}
pub fn authenticate(email: String, password: String, name: Option<String>) -> Result<Value, String> {
    let generation = {
        let mut a = lock();
        a.generation = a.generation.wrapping_add(1);
        a.token = None;
        a.user = None;
        a.generation
    };
    let signup = name.is_some();
    let mut body = json!({"email":email,"password":password});
    if let Some(name) = name {
        body["name"] = json!(name);
    }
    let (value, token) = request(if signup { "sign-up/email" } else { "sign-in/email" }, body, None)?;
    let token = token.ok_or("The authentication server did not return a bearer session")?;
    let user = crate::equipment_cloud::request("query", "projects:identity", json!({}), &token)?;
    let mut a = lock();
    if a.generation != generation {
        return Err("Sign-in was cancelled".into());
    }
    a.token = Some(token);
    a.user = Some(user);
    let _ = value;
    Ok(json!({"signedIn":true,"user":a.user}))
}
fn request(path: &str, body: Value, token: Option<&str>) -> Result<(Value, Option<String>), String> {
    let base = crate::equipment_cloud::base_url()?;
    let origin = url::Url::parse(&base).map_err(|_| "Invalid backend URL")?.origin().ascii_serialization();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().into();
    let mut request = agent.post(format!("{base}/api/auth/{path}")).header("Origin", origin);
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }
    let mut response = request
        .send_json(body)
        .map_err(|_| "Authentication failed. Check your email/password, account details, backend connection, or rate limit.".to_string())?;
    let token = response.headers().get("set-auth-token").and_then(|h| h.to_str().ok()).map(str::to_string);
    let value = response.body_mut().with_config().limit(128 * 1024).read_json().map_err(|_| "Invalid authentication response")?;
    Ok((value, token))
}
pub fn begin() -> Result<Value, String> {
    let email =
        std::env::var("MCCADCRAFT_EMAIL").map_err(|_| "Use the email/password sign-in dialog or configure MCCADCRAFT_EMAIL for automation")?;
    let password = std::env::var("MCCADCRAFT_PASSWORD").map_err(|_| "Configure MCCADCRAFT_PASSWORD through private credential entry")?;
    authenticate(email, password, None)
}
pub fn connect() -> Result<Value, String> {
    let token = std::env::var("MCCADCRAFT_SESSION_TOKEN").map_err(|_| "Configure a Better Auth session token through private credential entry")?;
    let generation = {
        let mut a = lock();
        a.generation = a.generation.wrapping_add(1);
        a.token = None;
        a.user = None;
        a.generation
    };
    let user = crate::equipment_cloud::request("query", "projects:identity", json!({}), &token)?;
    let mut a = lock();
    if a.generation != generation {
        return Err("Sign-in was cancelled".into());
    }
    a.token = Some(token);
    a.user = Some(user);
    Ok(json!({"signedIn":true,"user":a.user}))
}
