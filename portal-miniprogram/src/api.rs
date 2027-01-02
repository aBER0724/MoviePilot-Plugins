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
pub const SEARCH_HISTORY_KEY: &str = "emby_portal_search_history";
pub const SUBS_HISTORY_SEEN_KEY: &str = "emby_portal_subs_history_seen";
pub const CALENDAR_MODE_KEY: &str = "emby_portal_cal_mode";
pub const CALENDAR_ONLY_MY_SUBS_KEY: &str = "emby_portal_cal_only_my_subs";

fn deserialize_i64_or_str<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Value::deserialize(deserializer)?;
    match val {
        Value::Number(n) => Ok(n.as_i64().unwrap_or(0)),
        Value::String(s) => Ok(s.trim().parse::<i64>().unwrap_or(0)),
        _ => Ok(0),
    }
}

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
    pub emby_bound: bool,
    pub emby_source: String,
    pub can_unbind_emby: bool,
    pub avatar: Option<String>,
    pub emby_servers: Vec<String>,
    pub emby_url: String,
    pub is_admin: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LoginData {
    pub token: String,
    pub user: User,
    pub emby_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RegisterEmbyData {
    pub user: User,
    pub emby_url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminUserStats {
    pub total: i64,
    pub active: i64,
    pub disabled: i64,
    pub admin: i64,
    pub linked: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminUser {
    pub id: String,
    pub username: String,
    pub server: String,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub last_activity: String,
    pub portal_linked: bool,
    pub wechat_linked: bool,
    pub openid: String,
    pub source: String,
    pub is_self: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminUsersData {
    pub server: String,
    pub servers: Vec<String>,
    pub stats: AdminUserStats,
    pub items: Vec<AdminUser>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminInviteStats {
    pub total: i64,
    pub unused: i64,
    pub used: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminInvite {
    pub code: String,
    pub status: String,
    pub source: String,
    pub created_at: i64,
    pub used_at: i64,
    pub used_by: String,
    pub server: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminInvitesData {
    pub stats: AdminInviteStats,
    pub items: Vec<AdminInvite>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminCreateInvitesData {
    pub codes: Vec<String>,
    pub count: i64,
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
    pub my_subscribed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SubscriptionsData {
    pub items: Vec<Subscription>,
    pub total: i64,
    pub scope: String,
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
    pub release_date: String,
    pub episode_label: String,
    pub subscribed: bool,
    pub my_subscribed: bool,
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
    pub has_more: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CalendarDay {
    pub weekday: i64,
    pub label: String,
    pub short_label: String,
    pub date: String,
    pub short_date: String,
    #[serde(deserialize_with = "deserialize_i64_or_str")]
    pub day_num: i64,
    pub is_today: bool,
    pub items: Vec<Candidate>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CalendarData {
    pub today_weekday: i64,
    pub today_date: String,
    pub month: String,
    pub month_label: String,
    pub year: i64,
    pub month_num: i64,
    pub first_weekday: i64,
    pub days_in_month: i64,
    pub days: Vec<CalendarDay>,
    pub month_days: Vec<CalendarDay>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SeasonInfo {
    pub season_number: i64,
    pub name: String,
    pub episode_count: Option<i64>,
    pub air_date: String,
    pub overview: String,
    pub poster: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CreditPerson {
    pub name: String,
    pub role: String,
    pub kind: String,
    pub avatar: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EpisodeInfo {
    pub episode_number: i64,
    pub name: String,
    pub still: Option<String>,
    pub air_date: String,
    pub runtime: Option<i64>,
    pub overview: String,
    pub vote: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MediaDetail {
    pub title: String,
    pub original_title: String,
    pub year: String,
    #[serde(rename = "type")]
    pub media_type: String,
    pub media_source: String,
    pub media_id: String,
    pub tmdb_id: Option<i64>,
    pub imdb_id: String,
    pub douban_id: String,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub vote: Option<f64>,
    pub vote_count: Option<i64>,
    pub overview: String,
    pub release_date: String,
    pub runtime: Option<i64>,
    pub status: String,
    pub tagline: String,
    pub original_language: String,
    pub languages: Vec<String>,
    pub studios: Vec<String>,
    pub genres: Vec<String>,
    pub countries: Vec<String>,
    pub actors: Vec<String>,
    pub directors: Vec<String>,
    pub crew: Vec<CreditPerson>,
    pub credits: Vec<CreditPerson>,
    pub in_library: bool,
    pub subscribed: bool,
    pub my_subscribed: bool,
    pub number_of_seasons: Option<i64>,
    pub number_of_episodes: Option<i64>,
    pub selected_season: Option<i64>,
    pub seasons: Vec<SeasonInfo>,
    pub episodes: Vec<EpisodeInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SubscribeData {
    pub added: bool,
    pub exists: bool,
    pub my_added: bool,
    pub already_mine: bool,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UnsubscribeData {
    pub removed: bool,
    pub subscribed: bool,
    pub my_subscribed: bool,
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
    pub count: Option<i64>,
    pub has_more: bool,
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
    if path == "/api/wechat/login" || path == "/api/emby/register" {
        // 仅微信登录与登录页直连注册请求由微信宿主补入一次性 js_code，标记不会发送到服务器。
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

pub async fn register_emby_login(
    invite_code: &str,
    username: &str,
    password: &str,
) -> Result<LoginData, ApiError> {
    request(
        None,
        "/api/emby/register",
        "POST",
        Some(json!({
            "invite_code": invite_code,
            "username": username,
            "password": password,
        })),
    )
    .await
}

pub async fn register_emby_me(
    token: &str,
    invite_code: &str,
    username: &str,
    password: &str,
) -> Result<RegisterEmbyData, ApiError> {
    request(
        Some(token),
        "/api/me/emby/register",
        "POST",
        Some(json!({
            "invite_code": invite_code,
            "username": username,
            "password": password,
        })),
    )
    .await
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

pub async fn me_refresh(token: &str) -> Result<User, ApiError> {
    request(Some(token), "/api/me?refresh=1", "GET", None).await
}

pub async fn bind_emby(
    token: &str,
    username: &str,
    password: &str,
    server: Option<&str>,
) -> Result<User, ApiError> {
    let mut payload = json!({
        "username": username,
        "password": password,
    });
    if let Some(srv) = server.map(str::trim).filter(|value| !value.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(Some(token), "/api/me/emby/bind", "POST", Some(payload)).await
}

pub async fn unbind_emby(token: &str) -> Result<User, ApiError> {
    request(Some(token), "/api/me/emby/unbind", "POST", Some(json!({}))).await
}

pub async fn admin_users(
    token: &str,
    query: Option<&str>,
    server: Option<&str>,
) -> Result<AdminUsersData, ApiError> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(q) = query.map(str::trim).filter(|v| !v.is_empty()) {
        parts.push(format!("q={}", url_encode(q)));
    }
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        parts.push(format!("server={}", url_encode(srv)));
    }
    let path = if parts.is_empty() {
        String::from("/api/admin/users")
    } else {
        format!("/api/admin/users?{}", parts.join("&"))
    };
    request(Some(token), &path, "GET", None).await
}

pub async fn admin_user_toggle(
    token: &str,
    user_id: &str,
    disabled: bool,
    server: Option<&str>,
) -> Result<Value, ApiError> {
    let mut payload = json!({
        "user_id": user_id,
        "disabled": disabled,
    });
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(Some(token), "/api/admin/users/toggle", "POST", Some(payload)).await
}

pub async fn admin_user_password(
    token: &str,
    user_id: &str,
    password: &str,
    server: Option<&str>,
) -> Result<Value, ApiError> {
    let mut payload = json!({
        "user_id": user_id,
        "password": password,
    });
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(
        Some(token),
        "/api/admin/users/password",
        "POST",
        Some(payload),
    )
    .await
}

pub async fn admin_user_delete(
    token: &str,
    user_id: &str,
    server: Option<&str>,
) -> Result<Value, ApiError> {
    let mut payload = json!({
        "user_id": user_id,
    });
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(Some(token), "/api/admin/users/delete", "POST", Some(payload)).await
}

pub async fn admin_user_unlink(
    token: &str,
    user_id: &str,
    username: &str,
    openid: &str,
    server: Option<&str>,
) -> Result<Value, ApiError> {
    let mut payload = json!({
        "user_id": user_id,
        "username": username,
        "openid": openid,
    });
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(Some(token), "/api/admin/users/unlink", "POST", Some(payload)).await
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdminBindUserData {
    pub bound: bool,
    pub cleared: bool,
    pub user_id: String,
    pub username: String,
    pub server: String,
    pub openid: String,
    pub wechat_linked: bool,
    pub migrated_wechat: bool,
}

pub async fn admin_user_bind(
    token: &str,
    user_id: &str,
    openid: &str,
    clear: bool,
    server: Option<&str>,
) -> Result<AdminBindUserData, ApiError> {
    let mut payload = json!({
        "user_id": user_id,
        "openid": openid,
        "clear": clear,
    });
    if let Some(srv) = server.map(str::trim).filter(|v| !v.is_empty()) {
        payload["server"] = json!(srv);
    }
    request(Some(token), "/api/admin/users/bind", "POST", Some(payload)).await
}

pub async fn admin_invites(token: &str) -> Result<AdminInvitesData, ApiError> {
    request(Some(token), "/api/admin/invites", "GET", None).await
}

pub async fn admin_invites_create(
    token: &str,
    count: i64,
) -> Result<AdminCreateInvitesData, ApiError> {
    request(
        Some(token),
        "/api/admin/invites/create",
        "POST",
        Some(json!({ "count": count })),
    )
    .await
}

pub async fn admin_invites_delete(
    token: &str,
    code: Option<&str>,
    clear_used: bool,
) -> Result<Value, ApiError> {
    let mut payload = json!({ "clear_used": clear_used });
    if let Some(c) = code.map(str::trim).filter(|v| !v.is_empty()) {
        payload["code"] = json!(c);
    }
    request(
        Some(token),
        "/api/admin/invites/delete",
        "POST",
        Some(payload),
    )
    .await
}

pub async fn fetch_subscriptions(
    token: &str,
    page: i64,
    count: i64,
    scope: &str,
) -> Result<SubscriptionsData, ApiError> {
    let scope = if scope == "all" { "all" } else { "mine" };
    let query = format!(
        "page={}&count={}&scope={scope}",
        page.max(1),
        count.clamp(1, 100)
    );
    request(
        Some(token),
        &format!("/api/subscriptions?{query}"),
        "GET",
        None,
    )
    .await
}

pub async fn fetch_subscription_history(
    token: &str,
    page: i64,
    count: i64,
    scope: &str,
) -> Result<SubscriptionsData, ApiError> {
    let scope = if scope == "all" { "all" } else { "mine" };
    let query = format!(
        "page={}&count={}&scope={scope}",
        page.max(1),
        count.clamp(1, 100)
    );
    request(
        Some(token),
        &format!("/api/subscriptions/history?{query}"),
        "GET",
        None,
    )
    .await
}

pub async fn fetch_trending(
    token: &str,
    category: &str,
    page: i64,
    refresh: bool,
) -> Result<TrendingData, ApiError> {
    let mut query = format!(
        "category={}&page={}",
        url_encode(category),
        page.clamp(1, 10)
    );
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

pub async fn fetch_calendar(
    token: &str,
    month: Option<&str>,
    refresh: bool,
) -> Result<CalendarData, ApiError> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(m) = month {
        let trimmed = m.trim();
        if !trimmed.is_empty() {
            parts.push(format!("month={}", url_encode(trimmed)));
        }
    }
    if refresh {
        parts.push(String::from("refresh=1"));
    }
    let path = if parts.is_empty() {
        String::from("/api/media/calendar")
    } else {
        format!("/api/media/calendar?{}", parts.join("&"))
    };
    request(Some(token), &path, "GET", None).await
}

pub async fn fetch_media_detail(
    token: &str,
    media_source: &str,
    media_id: &str,
    media_type: &str,
    title: &str,
    year: &str,
    season: Option<i64>,
) -> Result<MediaDetail, ApiError> {
    let mut parts: Vec<String> = Vec::new();
    if !media_source.trim().is_empty() {
        parts.push(format!("media_source={}", url_encode(media_source.trim())));
    }
    if !media_id.trim().is_empty() {
        parts.push(format!("media_id={}", url_encode(media_id.trim())));
    }
    if !media_type.trim().is_empty() {
        parts.push(format!("type={}", url_encode(media_type.trim())));
    }
    if !title.trim().is_empty() {
        parts.push(format!("title={}", url_encode(title.trim())));
    }
    if !year.trim().is_empty() {
        parts.push(format!("year={}", url_encode(year.trim())));
    }
    if let Some(season_num) = season.filter(|v| *v > 0) {
        parts.push(format!("season={season_num}"));
    }
    let query = parts.join("&");
    request(
        Some(token),
        &format!("/api/media/detail?{query}"),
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

pub async fn unsubscribe_media(
    token: &str,
    candidate: &Candidate,
    season: Option<i64>,
) -> Result<UnsubscribeData, ApiError> {
    let mut body = json!({
        "title": candidate.title,
        "year": candidate.year,
        "type": candidate.media_type,
        "media_source": candidate.media_source,
        "media_id": candidate.media_id,
        "subscribed": candidate.subscribed,
    });
    if let Some(season) = season {
        body["season"] = json!(season);
    }
    request(Some(token), "/api/media/unsubscribe", "POST", Some(body)).await
}

pub async fn fetch_emby_libraries(token: &str) -> Result<LibrariesData, ApiError> {
    request(Some(token), "/api/emby/libraries", "GET", None).await
}

pub async fn fetch_emby_latest(
    token: &str,
    server: Option<&str>,
    count: i64,
) -> Result<ListData, ApiError> {
    let mut query = format!("count={}", count.clamp(1, 100));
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
    start: i64,
    limit: i64,
) -> Result<ItemsData, ApiError> {
    let query = format!(
        "server={}&library_id={}&start={}&limit={}",
        url_encode(server),
        url_encode(library_id),
        start.max(0),
        limit.clamp(1, 100)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_day_accepts_int_and_legacy_string_day_num() {
        let json = r#"{
            "today_weekday": 5,
            "today_date": "2026-04-17",
            "month": "2026-04",
            "month_label": "2026年4月",
            "year": 2026,
            "month_num": 4,
            "first_weekday": 3,
            "days_in_month": 30,
            "days": [
                {"weekday": 5, "label": "周五", "short_label": "五", "date": "2026-04-17", "day_num": "17", "is_today": true, "items": []}
            ],
            "month_days": [
                {
                    "weekday": 5,
                    "label": "周五",
                    "short_label": "五",
                    "date": "2026-04-17",
                    "short_date": "04-17",
                    "day_num": 17,
                    "is_today": true,
                    "items": [{"title": "葬送的芙莉莲", "episode_label": "S1E08", "type": "电视剧"}]
                }
            ]
        }"#;
        let data: CalendarData = serde_json::from_str(json).expect("deserialize CalendarData");
        assert_eq!(data.days[0].day_num, 17);
        assert_eq!(data.month_days[0].day_num, 17);
        assert_eq!(data.month_days[0].short_date, "04-17");
        assert_eq!(data.month_days[0].items[0].episode_label, "S1E08");
        assert_eq!(data.first_weekday, 3);
        assert_eq!(data.days_in_month, 30);
    }
}
