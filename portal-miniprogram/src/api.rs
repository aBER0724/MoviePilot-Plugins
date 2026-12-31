//! Emby 门户小程序的后端 API 客户端。

use nsh_core::platform::HttpRequest;
use nsh_core::prelude::fetch;
use serde::Deserialize;
use serde_json::{json, Value};

pub const API_ORIGIN: &str = match option_env!("PORTAL_API_ORIGIN") {
    Some(value) => value,
    None => "https://mp.aberrrrrrr.space",
};
pub const API_BASE: &str = "/api/v1/plugin/WechatSubscribe/portal";
pub const TOKEN_KEY: &str = "emby_portal_token";
pub const SUBS_VIEW_KEY: &str = "emby_portal_subs_view";

#[derive(Clone, Debug)]
pub struct ApiError {
    pub unauthorized: bool,
    pub not_found: bool,
    pub message: String,
}

impl ApiError {
    fn other(message: impl Into<String>) -> Self {
        Self {
            unauthorized: false,
            not_found: false,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct User {
    pub username: String,
    pub server: String,
    pub wechat_linked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LoginData {
    pub token: String,
    pub user: User,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Subscription {
    pub id: Option<i64>,
    pub name: String,
    pub year: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub season: Option<i64>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub vote: Option<f64>,
    pub description: String,
    pub state: String,
    pub last_update: String,
    pub date: String,
    pub total_episode: Option<i64>,
    pub lack_episode: Option<i64>,
    pub media_source: Option<String>,
    pub media_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SubscriptionsData {
    pub items: Vec<Subscription>,
    pub total: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Candidate {
    pub title: String,
    pub year: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub media_source: String,
    pub media_id: String,
    pub number_of_seasons: Option<i64>,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub overview: String,
    pub vote: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SearchData {
    pub items: Vec<Candidate>,
    pub keyword: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TrendingData {
    pub items: Vec<Candidate>,
    pub category: String,
    pub page: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SubscribeData {
    pub added: bool,
    pub exists: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Library {
    pub server: String,
    pub id: String,
    pub item_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub item_count: Option<i64>,
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EmbyServer {
    pub name: String,
    #[serde(rename = "type")]
    pub server_type: String,
    pub libraries: Vec<Library>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LibrariesData {
    pub servers: Vec<EmbyServer>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EmbyCard {
    pub item_id: String,
    pub server: String,
    pub title: String,
    pub year: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub item_type: String,
    pub image: Option<String>,
    pub backdrop: Option<String>,
    pub overview: String,
    pub subtitle: String,
    pub rating: Option<f64>,
    pub played: Option<bool>,
    pub played_percentage: Option<f64>,
    pub season_number: Option<i64>,
    pub episode_number: Option<i64>,
    pub percent: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ItemsData {
    pub items: Vec<EmbyCard>,
    pub total_count: i64,
    pub has_more: bool,
    pub next_start_index: Option<i64>,
    pub server: String,
    pub library_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ListData {
    pub items: Vec<EmbyCard>,
    pub keyword: Option<String>,
}

pub fn image_url(path: Option<&str>) -> Option<String> {
    let value = path?.trim();
    if value.is_empty() {
        return None;
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        return Some(value.to_owned());
    }
    if value.starts_with('/') {
        return Some(format!("{API_ORIGIN}{value}"));
    }
    Some(value.to_owned())
}

async fn request<T: for<'de> Deserialize<'de>>(
    token: Option<&str>,
    path: &str,
    method: &str,
    body: Option<Value>,
) -> Result<T, ApiError> {
    let url = format!("{API_ORIGIN}{API_BASE}{path}");
    let mut req = HttpRequest::new(method, url).header("Accept", "application/json");
    if path == "/api/wechat/login" {
        // 仅此请求由微信宿主补入一次性 js_code，标记不会发送到服务器。
        req = req.header("X-NSH-Wx-Login", "1");
    }
    if let Some(token) = token {
        if !token.is_empty() {
            req = req.header("Authorization", format!("Bearer {token}"));
        }
    }
    if let Some(payload) = body {
        let text = serde_json::to_string(&payload)
            .map_err(|err| ApiError::other(format!("请求序列化失败：{err}")))?;
        req = req.header("Content-Type", "application/json").body(text);
    }
    let response = fetch(req)
        .await
        .map_err(|err| ApiError::other(format!("网络连接失败：{err}")))?;
    let status = response.status();
    let text = response.text();
    let envelope: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => {
            return Err(ApiError {
                unauthorized: status == 401,
                not_found: status == 404,
                message: format!("服务器返回异常（HTTP {status}）"),
            });
        }
    };
    let success = envelope
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !response.ok() || !success {
        let message = envelope
            .get("message")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("请求失败（HTTP {status}）"));
        return Err(ApiError {
            unauthorized: status == 401,
            not_found: status == 404,
            message,
        });
    }
    let data = envelope.get("data").cloned().unwrap_or(Value::Null);
    serde_json::from_value::<T>(data)
        .map_err(|err| ApiError::other(format!("数据解析失败：{err}")))
}

pub async fn login(code: &str) -> Result<LoginData, ApiError> {
    request(
        None,
        "/api/login",
        "POST",
        Some(json!({ "code": code })),
    )
    .await
}

pub async fn wechat_login(code: Option<&str>) -> Result<LoginData, ApiError> {
    let payload = match code {
        Some(code) => json!({ "code": code }),
        None => json!({}),
    };
    request(None, "/api/wechat/login", "POST", Some(payload)).await
}

pub async fn unlink(token: &str) -> Result<Value, ApiError> {
    request(Some(token), "/api/wechat/unlink", "POST", Some(json!({}))).await
}

pub async fn logout(token: &str) -> Result<Value, ApiError> {
    request(Some(token), "/api/logout", "POST", Some(json!({}))).await
}

pub async fn me(token: &str) -> Result<User, ApiError> {
    request(Some(token), "/api/me", "GET", None).await
}

pub async fn fetch_subscriptions(token: &str) -> Result<SubscriptionsData, ApiError> {
    request(
        Some(token),
        "/api/subscriptions?page=1&count=100",
        "GET",
        None,
    )
    .await
}

pub async fn fetch_trending(
    token: &str,
    category: &str,
    refresh: bool,
) -> Result<TrendingData, ApiError> {
    let mut query = format!("category={}&page=1", url_encode(category));
    if refresh {
        query.push_str("&refresh=1");
    }
    request(
        Some(token),
        &format!("/api/media/trending?{query}"),
        "GET",
        None,
    )
    .await
}

pub async fn search_media(token: &str, keyword: &str) -> Result<SearchData, ApiError> {
    request(
        Some(token),
        "/api/media/search",
        "POST",
        Some(json!({ "keyword": keyword })),
    )
    .await
}

pub async fn subscribe_media(
    token: &str,
    candidate: &Candidate,
    season: Option<i64>,
) -> Result<SubscribeData, ApiError> {
    let mut body = json!({
        "title": candidate.title,
        "year": candidate.year,
        "type": candidate.media_type,
        "media_source": candidate.media_source,
        "media_id": candidate.media_id,
    });
    if let Some(season) = season {
        body["season"] = json!(season);
    }
    request(Some(token), "/api/media/subscribe", "POST", Some(body)).await
}

pub async fn fetch_emby_libraries(token: &str) -> Result<LibrariesData, ApiError> {
    request(Some(token), "/api/emby/libraries", "GET", None).await
}

pub async fn fetch_emby_latest(
    token: &str,
    server: Option<&str>,
) -> Result<ListData, ApiError> {
    let mut query = String::from("count=24");
    if let Some(server) = server.filter(|value| !value.is_empty()) {
        query.push_str("&server=");
        query.push_str(&url_encode(server));
    }
    request(
        Some(token),
        &format!("/api/emby/latest?{query}"),
        "GET",
        None,
    )
    .await
}

pub async fn fetch_emby_items(
    token: &str,
    server: &str,
    library_id: &str,
) -> Result<ItemsData, ApiError> {
    let query = format!(
        "server={}&library_id={}&start=0&limit=30",
        url_encode(server),
        url_encode(library_id)
    );
    request(
        Some(token),
        &format!("/api/emby/items?{query}"),
        "GET",
        None,
    )
    .await
}

pub async fn search_emby(
    token: &str,
    keyword: &str,
    server: Option<&str>,
) -> Result<ListData, ApiError> {
    let mut query = format!("keyword={}", url_encode(keyword));
    if let Some(server) = server.filter(|value| !value.is_empty()) {
        query.push_str("&server=");
        query.push_str(&url_encode(server));
    }
    request(
        Some(token),
        &format!("/api/emby/search?{query}"),
        "GET",
        None,
    )
    .await
}

fn url_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
