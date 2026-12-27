use gloo_net::http::{Request, Response};
use gloo_storage::{LocalStorage, Storage};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const BASE: &str = "http://localhost:3000"; // the Rust API; change at deployment time
const TOKEN_KEY: &str = "token";

// ---- shapes of the JSON we send/receive (must match the server's structs) ----

#[derive(Serialize)]
struct LoginReq<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LoginRes {
    pub token: String,
    pub role: String,
    pub name: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: String, // the server always answers errors with {"error": "..."}
}

// ---- token storage ----

pub fn token() -> Option<String> {
    LocalStorage::get(TOKEN_KEY).ok()
}

pub fn save_token(t: &str) {
    let _ = LocalStorage::set(TOKEN_KEY, t);
}

pub fn clear_token() {
    LocalStorage::delete(TOKEN_KEY);
}

// ---- requests ----

/// Turns a response into T, or into the server's error message.
async fn parse<T: DeserializeOwned>(resp: Response) -> Result<T, String> {
    if resp.ok() {
        resp.json::<T>().await.map_err(|e| e.to_string())
    } else {
        let status = resp.status();
        match resp.json::<ErrorBody>().await {
            Ok(body) => Err(body.error),
            Err(_) => Err(format!("request failed ({status})")),
        }
    }
}

pub async fn login(email: &str, password: &str) -> Result<LoginRes, String> {
    let resp = Request::post(&format!("{BASE}/auth/login"))
        .json(&LoginReq { email, password })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    parse(resp).await
}

/// Authenticated GET. T is whatever struct you expect back.
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    let resp = Request::get(&format!("{BASE}{path}"))
        .header("authorization", &format!("Bearer {}", token().unwrap_or_default()))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    parse(resp).await
}
