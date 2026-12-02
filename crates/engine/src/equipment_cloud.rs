//! Native backend HTTP adapter. Credentials are read at runtime and never included in errors.
use serde_json::Value;

pub fn call(operation: &str, args: Value) -> Result<Value, String> {
    let (kind, path) = match operation {
        "list" => ("query", "equipment:list"),
        "sync" => ("mutation", "equipment:sync"),
        "update" => ("mutation", "equipment:update"),
        "delete" => ("mutation", "equipment:remove"),
        _ => return Err("Unknown equipment cloud operation".into()),
    };
    let token = crate::project_auth::token()?;
    request(kind, path, args, &token)
}

pub(crate) fn request(_kind: &str, path: &str, args: Value, token: &str) -> Result<Value, String> {
    let url = base_url()?;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().into();
    let mut response = agent
        .post(format!("{url}/api/rpc/{}", path.replace(':', "/")))
        .header("Authorization", format!("Bearer {token}"))
        .send_json(args)
        .map_err(|_| "Backend request failed. Check the deployment URL, authentication and network connection.".to_string())?;
    let result: Value = response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_json()
        .map_err(|_| "Backend returned an invalid or oversized response".to_string())?;
    if result["status"] != "success" {
        if path.starts_with("projects:") {
            return Err("Project access failed. Sign in again, register this project if it is new, or ask its owner for access.".into());
        }
        return Err("Backend refused the operation. Check authentication and the deployed equipment functions.".into());
    }
    Ok(result["value"].clone())
}

pub(crate) fn base_url() -> Result<String, String> {
    let value = std::env::var("MCCADCRAFT_API_URL").map_err(|_| "Set MCCADCRAFT_API_URL to connect to the Postgres backend")?;
    let url = url::Url::parse(&value).map_err(|_| "Invalid backend URL")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]" | "::1"));
    if !(url.scheme() == "https" || (url.scheme() == "http" && local))
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return Err("Use an HTTPS backend origin, or HTTP localhost for development".into());
    }
    Ok(url.as_str().trim_end_matches('/').into())
}
