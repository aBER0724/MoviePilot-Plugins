//! Emby 门户微信小程序（Native Shell Rust 前端）。

mod api;

use api::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::cell::Cell;
use std::rc::Rc;

const BG_TOP: u32 = 0xe8f0f8;
const BG_MID: u32 = 0xf3f6fa;
const BG_BOT: u32 = 0xe6f2ee;
const CARD: u32 = 0xffffff;
const TEXT: u32 = 0x0f172a;
const MUTED: u32 = 0x64748b;
const SUBTLE: u32 = 0x94a3b8;
const BORDER: u32 = 0xe2e8f0;
const ACCENT: u32 = 0x10b981;
const ACCENT_DARK: u32 = 0x047857;
const ACCENT_SOFT: u32 = 0xd1fae5;
const AMBER: u32 = 0xd97706;
const DANGER: u32 = 0xdc2626;
const APP_VERSION: &str = "1.11.1";
const SUBS_PAGE_SIZE: i64 = 20;
const EMBY_LATEST_STEP: i64 = 24;
const EMBY_ITEMS_PAGE_SIZE: i64 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Home,
    Subscriptions,
    Emby,
    Profile,
    Search,
    CategoryMore,
    Detail,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct DetailTarget {
    title: String,
    year: String,
    media_type: String,
    media_source: String,
    media_id: String,
    poster: Option<String>,
    backdrop: Option<String>,
    vote: Option<f64>,
    overview: String,
    release_date: String,
    number_of_seasons: Option<i64>,
    context_badge: String,
}

#[derive(Clone, Copy)]
struct State {
    token: Signal<String>,
    user: Signal<Option<User>>,
    booting: Signal<bool>,
    login_code: Signal<String>,
    show_bind_code: Signal<bool>,
    login_busy: Signal<bool>,
    login_error: Signal<String>,
    logout_busy: Signal<bool>,
    profile_loading: Signal<bool>,
    profile_error: Signal<String>,
    tab: Signal<Tab>,
    nav_stack: Signal<Vec<Tab>>,

    calendar_days: Signal<Vec<CalendarDay>>,
    calendar_month_days: Signal<Vec<CalendarDay>>,
    calendar_month: Signal<String>,
    calendar_month_label: Signal<String>,
    calendar_today_date: Signal<String>,
    calendar_first_weekday: Signal<i64>,
    calendar_selected_date: Signal<String>,
    calendar_mode: Signal<String>,
    calendar_timeline_full: Signal<bool>,
    calendar_month_cache: Signal<Vec<(String, Vec<CalendarDay>)>>,
    calendar_timeline_attempted: Signal<Vec<String>>,
    calendar_timeline_loading_more: Signal<bool>,
    calendar_timeline_visible_month: Signal<String>,
    calendar_weekday: Signal<i64>,
    calendar_req_seq: Signal<u64>,
    calendar_loading: Signal<bool>,
    calendar_loaded: Signal<bool>,

    home_all: Signal<Vec<Candidate>>,
    home_all_has_more: Signal<bool>,
    home_movie: Signal<Vec<Candidate>>,
    home_movie_has_more: Signal<bool>,
    home_tv: Signal<Vec<Candidate>>,
    home_tv_has_more: Signal<bool>,
    home_showing: Signal<Vec<Candidate>>,
    home_showing_has_more: Signal<bool>,
    home_loading: Signal<bool>,
    home_loaded: Signal<bool>,
    home_error: Signal<String>,
    home_unsupported: Signal<bool>,

    more_category: Signal<String>,
    more_items: Signal<Vec<Candidate>>,
    more_page: Signal<i64>,
    more_has_more: Signal<bool>,
    more_loading: Signal<bool>,
    more_error: Signal<String>,

    detail_target: Signal<Option<DetailTarget>>,
    detail_data: Signal<Option<MediaDetail>>,
    detail_loading: Signal<bool>,
    detail_error: Signal<String>,
    detail_req_seq: Signal<u64>,
    detail_season: Signal<i64>,
    detail_sub_busy: Signal<bool>,
    detail_sub_feedback: Signal<String>,
    detail_sub_ok: Signal<bool>,

    subs: Signal<Vec<Subscription>>,
    subs_scope: Signal<String>,
    subs_scope_unsupported: Signal<bool>,
    subs_req_seq: Signal<u64>,
    subs_history_req_seq: Signal<u64>,
    my_subs_total: Signal<i64>,
    subs_total: Signal<i64>,
    subs_page: Signal<i64>,
    subs_has_more: Signal<bool>,
    subs_loading_more: Signal<bool>,
    subs_grid: Signal<bool>,
    subs_loading: Signal<bool>,
    subs_error: Signal<String>,
    subs_tab: Signal<String>,
    subs_history: Signal<Vec<Subscription>>,
    subs_history_total: Signal<i64>,
    subs_history_page: Signal<i64>,
    subs_history_has_more: Signal<bool>,
    subs_history_loading: Signal<bool>,
    subs_history_loading_more: Signal<bool>,
    subs_history_error: Signal<String>,
    subs_history_unsupported: Signal<bool>,
    subs_history_unseen: Signal<i64>,

    emby_servers: Signal<Vec<EmbyServer>>,
    emby_libraries: Signal<Vec<Library>>,
    selected_server: Signal<String>,
    selected_library: Signal<String>,
    emby_items: Signal<Vec<EmbyCard>>,
    emby_total_count: Signal<i64>,
    emby_has_more: Signal<bool>,
    emby_next_start: Signal<Option<i64>>,
    emby_latest_count: Signal<i64>,
    emby_loading_more: Signal<bool>,
    emby_loading: Signal<bool>,
    emby_error: Signal<String>,
    emby_query: Signal<String>,
    emby_search_open: Signal<bool>,
    emby_search_mode: Signal<bool>,
    emby_search_keyword: Signal<String>,
    emby_loaded: Signal<bool>,

    search_query: Signal<String>,
    search_results: Signal<Vec<Candidate>>,
    search_searched: Signal<bool>,
    search_loading: Signal<bool>,
    search_error: Signal<String>,
    search_keyword: Signal<String>,
    search_filter: Signal<String>,
    search_history: Signal<Vec<String>>,
}

impl State {
    fn new() -> Self {
        let state = Self {
            token: signal(String::new()),
            user: signal(Option::<User>::None),
            booting: signal(true),
            login_code: signal(String::new()),
            show_bind_code: signal(false),
            login_busy: signal(false),
            login_error: signal(String::new()),
            logout_busy: signal(false),
            profile_loading: signal(false),
            profile_error: signal(String::new()),
            tab: signal(Tab::Home),
            nav_stack: signal(Vec::<Tab>::new()),
            calendar_days: signal(Vec::<CalendarDay>::new()),
            calendar_month_days: signal(Vec::<CalendarDay>::new()),
            calendar_month: signal(String::new()),
            calendar_month_label: signal(String::new()),
            calendar_today_date: signal(String::new()),
            calendar_first_weekday: signal(1_i64),
            calendar_selected_date: signal(String::new()),
            calendar_mode: signal(
                Storage::get_item(CALENDAR_MODE_KEY)
                    .filter(|v| v == "calendar" || v == "timeline")
                    .unwrap_or_else(|| String::from("calendar")),
            ),
            calendar_timeline_full: signal(false),
            calendar_month_cache: signal(Vec::<(String, Vec<CalendarDay>)>::new()),
            calendar_timeline_attempted: signal(Vec::<String>::new()),
            calendar_timeline_loading_more: signal(false),
            calendar_timeline_visible_month: signal(String::new()),
            calendar_weekday: signal(1_i64),
            calendar_req_seq: signal(0_u64),
            calendar_loading: signal(false),
            calendar_loaded: signal(false),
            home_all: signal(Vec::<Candidate>::new()),
            home_all_has_more: signal(false),
            home_movie: signal(Vec::<Candidate>::new()),
            home_movie_has_more: signal(false),
            home_tv: signal(Vec::<Candidate>::new()),
            home_tv_has_more: signal(false),
            home_showing: signal(Vec::<Candidate>::new()),
            home_showing_has_more: signal(false),
            home_loading: signal(false),
            home_loaded: signal(false),
            home_error: signal(String::new()),
            home_unsupported: signal(false),
            more_category: signal(String::from("all")),
            more_items: signal(Vec::<Candidate>::new()),
            more_page: signal(1_i64),
            more_has_more: signal(false),
            more_loading: signal(false),
            more_error: signal(String::new()),
            detail_target: signal(Option::<DetailTarget>::None),
            detail_data: signal(Option::<MediaDetail>::None),
            detail_loading: signal(false),
            detail_error: signal(String::new()),
            detail_req_seq: signal(0_u64),
            detail_season: signal(1_i64),
            detail_sub_busy: signal(false),
            detail_sub_feedback: signal(String::new()),
            detail_sub_ok: signal(true),
            subs: signal(Vec::<Subscription>::new()),
            subs_scope: signal(String::from("mine")),
            subs_scope_unsupported: signal(false),
            subs_req_seq: signal(0_u64),
            subs_history_req_seq: signal(0_u64),
            my_subs_total: signal(0_i64),
            subs_total: signal(0_i64),
            subs_page: signal(1_i64),
            subs_has_more: signal(false),
            subs_loading_more: signal(false),
            subs_grid: signal(
                Storage::get_item(SUBS_VIEW_KEY)
                    .map(|v| v.trim() != "list")
                    .unwrap_or(true),
            ),
            subs_loading: signal(false),
            subs_error: signal(String::new()),
            subs_tab: signal(String::from("active")),
            subs_history: signal(Vec::<Subscription>::new()),
            subs_history_total: signal(0_i64),
            subs_history_page: signal(1_i64),
            subs_history_has_more: signal(false),
            subs_history_loading: signal(false),
            subs_history_loading_more: signal(false),
            subs_history_error: signal(String::new()),
            subs_history_unsupported: signal(false),
            subs_history_unseen: signal(0_i64),
            emby_servers: signal(Vec::<EmbyServer>::new()),
            emby_libraries: signal(Vec::<Library>::new()),
            selected_server: signal(String::new()),
            selected_library: signal(String::from("latest")),
            emby_items: signal(Vec::<EmbyCard>::new()),
            emby_total_count: signal(0_i64),
            emby_has_more: signal(false),
            emby_next_start: signal(Option::<i64>::None),
            emby_latest_count: signal(EMBY_LATEST_STEP),
            emby_loading_more: signal(false),
            emby_loading: signal(false),
            emby_error: signal(String::new()),
            emby_query: signal(String::new()),
            emby_search_open: signal(false),
            emby_search_mode: signal(false),
            emby_search_keyword: signal(String::new()),
            emby_loaded: signal(false),
            search_query: signal(String::new()),
            search_results: signal(Vec::<Candidate>::new()),
            search_searched: signal(false),
            search_loading: signal(false),
            search_error: signal(String::new()),
            search_keyword: signal(String::new()),
            search_filter: signal(String::from("all")),
            search_history: signal(load_search_history()),
        };
        boot(state);
        state
    }
}

fn boot(s: State) {
    let saved = Storage::get_item(TOKEN_KEY).unwrap_or_default();
    let saved = saved.trim().to_owned();
    if saved.is_empty() {
        s.booting.set(false);
        return;
    }
    let _ = spawn(async move {
        match api::me(&saved).await {
            Ok(user) => {
                s.token.set(saved);
                s.user.set(Some(user));
                s.booting.set(false);
            }
            Err(err) => {
                if err.unauthorized {
                    Storage::remove_item(TOKEN_KEY);
                }
                s.login_error.set(err.message);
                s.booting.set(false);
            }
        }
    });
}

fn handle_unauthorized(s: State, err: ApiError) -> String {
    if err.unauthorized {
        clear_session(s);
        s.login_error.set(err.message.clone());
    }
    err.message
}

enum LoginMode {
    Wechat,
    Link,
    CodeOnly,
}

fn do_login(s: State, mode: LoginMode) {
    let is_wechat = matches!(mode, LoginMode::Wechat);
    let code = s.login_code.get();
    if !is_wechat && code.len() != 6 {
        s.login_error.set(String::from("请输入 6 位绑定码"));
        return;
    }
    if s.login_busy.get() {
        return;
    }
    s.login_busy.set(true);
    s.login_error.set(String::new());
    let _ = spawn(async move {
        let result = match mode {
            LoginMode::Wechat => api::wechat_login(None).await,
            LoginMode::Link => api::wechat_login(Some(&code)).await,
            LoginMode::CodeOnly => api::login(&code).await,
        };
        s.login_busy.set(false);
        match result {
            Ok(data) if !data.token.is_empty() => {
                let _ = Storage::set_item(TOKEN_KEY, data.token.clone());
                s.token.set(data.token);
                s.tab.set(Tab::Home);
                s.login_code.set(String::new());
                s.show_bind_code.set(false);
                s.user.set(Some(data.user));
            }
            Ok(_) => s.login_error.set("未收到登录凭证，请重试".into()),
            Err(err) => {
                if is_wechat {
                    s.show_bind_code.set(true);
                }
                s.login_error.set(err.message);
            }
        }
    });
}

fn do_logout(s: State) {
    if s.logout_busy.get() {
        return;
    }
    let token = s.token.get();
    s.logout_busy.set(true);
    let _ = spawn(async move {
        if !token.is_empty() {
            let _ = api::logout(&token).await;
        }
        clear_session(s);
    });
}

// 退出、解绑和认证过期走同一清理流程，防止下一位用户看到上次浏览内容。
fn clear_session(s: State) {
    Storage::remove_item(TOKEN_KEY);
    s.token.set(String::new());
    s.user.set(None);
    s.login_code.set(String::new());
    s.show_bind_code.set(false);
    s.login_error.set(String::new());
    s.login_busy.set(false);
    s.profile_loading.set(false);
    s.profile_error.set(String::new());
    s.tab.set(Tab::Home);
    s.nav_stack.set(Vec::new());
    s.calendar_days.set(Vec::new());
    s.calendar_month_days.set(Vec::new());
    s.calendar_month.set(String::new());
    s.calendar_month_label.set(String::new());
    s.calendar_today_date.set(String::new());
    s.calendar_first_weekday.set(1);
    s.calendar_selected_date.set(String::new());
    s.calendar_timeline_full.set(false);
    s.calendar_month_cache.set(Vec::new());
    s.calendar_timeline_attempted.set(Vec::new());
    s.calendar_timeline_loading_more.set(false);
    s.calendar_timeline_visible_month.set(String::new());
    s.calendar_weekday.set(1);
    s.calendar_req_seq.set(s.calendar_req_seq.get().wrapping_add(1));
    s.calendar_loading.set(false);
    s.calendar_loaded.set(false);
    s.home_all.set(Vec::new());
    s.home_all_has_more.set(false);
    s.home_movie.set(Vec::new());
    s.home_movie_has_more.set(false);
    s.home_tv.set(Vec::new());
    s.home_tv_has_more.set(false);
    s.home_showing.set(Vec::new());
    s.home_showing_has_more.set(false);
    s.home_loading.set(false);
    s.home_loaded.set(false);
    s.home_error.set(String::new());
    s.home_unsupported.set(false);
    s.more_category.set(String::from("all"));
    s.more_items.set(Vec::new());
    s.more_page.set(1);
    s.more_has_more.set(false);
    s.more_loading.set(false);
    s.more_error.set(String::new());
    s.detail_target.set(None);
    s.detail_data.set(None);
    s.detail_loading.set(false);
    s.detail_error.set(String::new());
    s.detail_req_seq.set(0);
    s.detail_season.set(1);
    s.detail_sub_busy.set(false);
    s.detail_sub_feedback.set(String::new());
    s.detail_sub_ok.set(true);
    s.subs.set(Vec::new());
    s.subs_scope.set(String::from("mine"));
    s.subs_scope_unsupported.set(false);
    s.subs_req_seq.set(s.subs_req_seq.get().wrapping_add(1));
    s.subs_history_req_seq
        .set(s.subs_history_req_seq.get().wrapping_add(1));
    s.my_subs_total.set(0);
    s.subs_total.set(0);
    s.subs_page.set(1);
    s.subs_has_more.set(false);
    s.subs_loading_more.set(false);
    s.subs_loading.set(false);
    s.subs_error.set(String::new());
    s.subs_tab.set(String::from("active"));
    s.subs_history.set(Vec::new());
    s.subs_history_total.set(0);
    s.subs_history_page.set(1);
    s.subs_history_has_more.set(false);
    s.subs_history_loading.set(false);
    s.subs_history_loading_more.set(false);
    s.subs_history_error.set(String::new());
    s.subs_history_unsupported.set(false);
    s.subs_history_unseen.set(0);
    s.emby_servers.set(Vec::new());
    s.emby_libraries.set(Vec::new());
    s.emby_items.set(Vec::new());
    s.emby_total_count.set(0);
    s.emby_has_more.set(false);
    s.emby_next_start.set(None);
    s.emby_latest_count.set(EMBY_LATEST_STEP);
    s.emby_loading_more.set(false);
    s.emby_loaded.set(false);
    s.emby_loading.set(false);
    s.selected_server.set(String::new());
    s.selected_library.set("latest".into());
    s.emby_query.set(String::new());
    s.emby_search_open.set(false);
    s.emby_search_mode.set(false);
    s.emby_search_keyword.set(String::new());
    s.emby_error.set(String::new());
    s.search_results.set(Vec::new());
    s.search_loading.set(false);
    s.search_query.set(String::new());
    s.search_keyword.set(String::new());
    s.search_searched.set(false);
    s.search_error.set(String::new());
    s.search_filter.set(String::from("all"));
    s.logout_busy.set(false);
}

fn switch_main_tab(s: State, target: Tab) {
    if s.tab.get() == target && s.nav_stack.get().is_empty() {
        return;
    }
    if !s.nav_stack.get().is_empty() {
        s.nav_stack.set(Vec::new());
    }
    s.tab.set(target);
}

fn push_subpage(s: State, target: Tab) {
    let current = s.tab.get();
    if current == target {
        return;
    }
    let mut stack = s.nav_stack.get();
    stack.push(current);
    s.nav_stack.set(stack);
    s.tab.set(target);
}

fn pop_subpage(s: State) {
    let mut stack = s.nav_stack.get();
    if let Some(prev) = stack.pop() {
        s.nav_stack.set(stack);
        s.tab.set(prev);
    } else {
        s.tab.set(Tab::Home);
    }
}

fn active_main_tab(s: State) -> Tab {
    let stack = s.nav_stack.get();
    let root = stack.first().copied().unwrap_or_else(|| s.tab.get());
    match root {
        Tab::Home | Tab::Subscriptions | Tab::Emby | Tab::Profile => root,
        _ => Tab::Home,
    }
}

fn rail_signals(s: State, category: &str) -> (Signal<Vec<Candidate>>, Signal<bool>) {
    match category {
        "movie" => (s.home_movie, s.home_movie_has_more),
        "tv" => (s.home_tv, s.home_tv_has_more),
        "showing" => (s.home_showing, s.home_showing_has_more),
        _ => (s.home_all, s.home_all_has_more),
    }
}

fn shift_month_str(ym: &str, delta: i64) -> Option<String> {
    let mut parts = ym.trim().split('-');
    let year = parts.next()?.parse::<i64>().ok()?;
    let month = parts.next()?.parse::<i64>().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let total = year * 12 + (month - 1) + delta;
    if total < 2000 * 12 || total > 2100 * 12 + 11 {
        return None;
    }
    let ny = total / 12;
    let nm = (total % 12) + 1;
    Some(format!("{ny:04}-{nm:02}"))
}

fn format_month_label(ym: &str) -> String {
    let mut parts = ym.trim().split('-');
    if let (Some(y), Some(m)) = (parts.next(), parts.next()) {
        if let (Ok(yi), Ok(mi)) = (y.parse::<i64>(), m.parse::<i64>()) {
            return format!("{yi}年{mi}月");
        }
    }
    String::from("本月排期")
}

fn parse_ymd(raw: &str) -> Option<(i64, i64, i64)> {
    let trimmed = raw.trim();
    if trimmed.len() < 10 {
        return None;
    }
    let y = trimmed.get(0..4)?.parse::<i64>().ok()?;
    let m = trimmed.get(5..7)?.parse::<i64>().ok()?;
    let d = trimmed.get(8..10)?.parse::<i64>().ok()?;
    if (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some((y, m, d))
    } else {
        None
    }
}

fn parse_md(raw: &str) -> Option<(i64, i64)> {
    let trimmed = raw.trim();
    if let Some((_, m, d)) = parse_ymd(trimmed) {
        return Some((m, d));
    }
    let mut parts = trimmed.split('-');
    let m = parts.next()?.parse::<i64>().ok()?;
    let d = parts.next()?.parse::<i64>().ok()?;
    if parts.next().is_none() && (1..=12).contains(&m) && (1..=31).contains(&d) {
        Some((m, d))
    } else {
        None
    }
}

fn calc_iso_weekday(year: i64, month: i64, day: i64) -> i64 {
    let t = [0_i64, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let dow0 = (y + y / 4 - y / 100 + y / 400 + t[(month - 1) as usize] + day).rem_euclid(7);
    if dow0 == 0 {
        7
    } else {
        dow0
    }
}

fn infer_year_for_md_weekday(month: i64, day: i64, weekday: i64) -> i64 {
    let target_wd = weekday.clamp(1, 7);
    for candidate in [2026_i64, 2027, 2025, 2028, 2029, 2030, 2024] {
        if day <= days_in_month_calc(candidate, month)
            && calc_iso_weekday(candidate, month, day) == target_wd
        {
            return candidate;
        }
    }
    2026
}

fn days_in_month_calc(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn filter_recent_calendar_items(items: Vec<Candidate>, target_year: i64) -> Vec<Candidate> {
    if target_year <= 0 {
        return items;
    }
    let min_year = target_year - 1;
    items
        .into_iter()
        .filter(|item| {
            if item.my_subscribed || !item.episode_label.trim().is_empty() {
                return true;
            }
            let year_ok = item
                .year
                .trim()
                .get(0..4)
                .and_then(|s| s.parse::<i64>().ok())
                .map(|y| y >= min_year)
                .unwrap_or(true);
            let rel_ok = item
                .release_date
                .trim()
                .get(0..4)
                .and_then(|s| s.parse::<i64>().ok())
                .map(|y| y >= min_year)
                .unwrap_or(true);
            year_ok && rel_ok
        })
        .collect()
}

fn normalize_calendar_payload(
    mut data: CalendarData,
) -> (Vec<CalendarDay>, Vec<CalendarDay>, String, String, String, i64) {
    let labels = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
    let shorts = ["一", "二", "三", "四", "五", "六", "日"];

    // 推断参考年份：兼容 v1.0.10（YYYY-MM-DD / year）以及 v1.0.9（仅 MM-DD + weekday）
    let legacy_ref = data
        .days
        .iter()
        .find(|d| d.is_today && (parse_ymd(&d.date).is_some() || parse_md(&d.date).is_some()))
        .or_else(|| {
            data.days
                .iter()
                .find(|d| parse_ymd(&d.date).is_some() || parse_md(&d.date).is_some())
        });
    let inferred_legacy_ymd = legacy_ref.and_then(|rd| {
        if let Some((y, m, d)) = parse_ymd(&rd.date) {
            Some((y, m, d, rd.weekday.clamp(1, 7)))
        } else if let Some((m, d)) = parse_md(&rd.date) {
            let wd = rd.weekday.clamp(1, 7);
            let y = infer_year_for_md_weekday(m, d, wd);
            Some((y, m, d, wd))
        } else {
            None
        }
    });

    let ref_year = if data.year > 0 {
        data.year
    } else if let Some((y, _, _)) = data
        .month_days
        .iter()
        .chain(data.days.iter())
        .find_map(|d| parse_ymd(&d.date))
    {
        y
    } else if let Some((y, _, _, _)) = inferred_legacy_ymd {
        y
    } else {
        0
    };

    for d in &mut data.days {
        d.items = filter_recent_calendar_items(std::mem::take(&mut d.items), ref_year);
    }
    for d in &mut data.month_days {
        d.items = filter_recent_calendar_items(std::mem::take(&mut d.items), ref_year);
    }

    if !data.month_days.is_empty() {
        let month = if !data.month.trim().is_empty() {
            data.month.clone()
        } else if let Some((y, m, _)) = data.month_days.first().and_then(|d| parse_ymd(&d.date)) {
            format!("{y:04}-{m:02}")
        } else {
            String::new()
        };
        let month_label = if !data.month_label.trim().is_empty() {
            data.month_label.clone()
        } else {
            format_month_label(&month)
        };
        let today_date = if !data.today_date.trim().is_empty() {
            data.today_date.clone()
        } else {
            data.month_days
                .iter()
                .find(|d| d.is_today)
                .map(|d| d.date.clone())
                .unwrap_or_default()
        };
        let first_wd = if (1..=7).contains(&data.first_weekday) {
            data.first_weekday
        } else {
            data.month_days
                .first()
                .map(|d| d.weekday)
                .filter(|w| (1..=7).contains(w))
                .unwrap_or(1)
        };
        return (
            data.days,
            data.month_days,
            month,
            month_label,
            today_date,
            first_wd,
        );
    }

    // 兼容旧版服务端（仅返回 7 天 days，且 date 可能是 MM-DD）：自动补全完整整月格子（28-31天）
    if let Some((y, m, day_num, ref_wd)) = inferred_legacy_ymd {
        let first_wd = ((ref_wd - 1) - (day_num - 1)).rem_euclid(7) + 1;
        let total_days = days_in_month_calc(y, m);
        let today_date = format!("{y:04}-{m:02}-{day_num:02}");
        let mut month_days: Vec<CalendarDay> = Vec::with_capacity(total_days as usize);
        for d in 1..=total_days {
            let wd = ((first_wd - 1) + (d - 1)) % 7 + 1;
            let date_str = format!("{y:04}-{m:02}-{d:02}");
            let short_md = format!("{m:02}-{d:02}");
            let items = data
                .days
                .iter()
                .find(|orig| orig.date.trim() == date_str || orig.date.trim() == short_md)
                .map(|orig| orig.items.clone())
                .unwrap_or_default();
            month_days.push(CalendarDay {
                weekday: wd,
                label: String::from(labels[(wd - 1) as usize]),
                short_label: String::from(shorts[(wd - 1) as usize]),
                date: date_str.clone(),
                short_date: short_md,
                day_num: d,
                is_today: date_str == today_date,
                items,
            });
        }
        let month = format!("{y:04}-{m:02}");
        let month_label = format!("{y}年{m}月");
        return (
            data.days,
            month_days,
            month,
            month_label,
            today_date,
            first_wd,
        );
    }

    (
        data.days,
        Vec::new(),
        data.month,
        String::from("本月排期"),
        data.today_date,
        1,
    )
}

fn upsert_calendar_month_cache(s: State, ym: &str, days: &[CalendarDay]) {
    let key = ym.trim();
    if key.len() != 7 || days.is_empty() {
        return;
    }
    let mut cache = s.calendar_month_cache.get();
    if let Some(slot) = cache.iter_mut().find(|(m, _)| m == key) {
        slot.1 = days.to_vec();
    } else {
        cache.push((key.to_string(), days.to_vec()));
        cache.sort_by(|a, b| a.0.cmp(&b.0));
    }
    s.calendar_month_cache.set(cache);
}

fn parse_ym_year_month(ym: &str) -> Option<(i64, i64)> {
    let mut parts = ym.trim().split('-');
    let y = parts.next()?.parse::<i64>().ok()?;
    let m = parts.next()?.parse::<i64>().ok()?;
    if (1..=12).contains(&m) {
        Some((y, m))
    } else {
        None
    }
}

fn month_short_cn(ym: &str) -> String {
    if let Some((_, m)) = parse_ym_year_month(ym) {
        format!("{m}月")
    } else {
        String::from("上月")
    }
}

fn is_month_within_calendar_bounds(s: State, ym: &str) -> bool {
    let Some((y, _)) = parse_ym_year_month(ym) else {
        return false;
    };
    let base_year = parse_ym_year_month(&s.calendar_today_date.get())
        .or_else(|| parse_ym_year_month(&s.calendar_month.get()))
        .map(|(by, _)| by);
    match base_year {
        Some(by) => y >= by - 1 && y <= by + 1,
        None => true,
    }
}

fn calendar_timeline_tail_month(s: State) -> Option<String> {
    let anchor = s.calendar_month.get();
    if anchor.trim().len() != 7 {
        return None;
    }
    let cache = s.calendar_month_cache.get();
    let mut tail = anchor;
    while let Some(next) = shift_month_str(&tail, 1) {
        if cache.iter().any(|(m, days)| m == &next && !days.is_empty()) {
            tail = next;
        } else {
            break;
        }
    }
    Some(tail)
}

fn calendar_timeline_next_month(s: State) -> Option<String> {
    let tail = calendar_timeline_tail_month(s)?;
    let next = shift_month_str(&tail, 1)?;
    if is_month_within_calendar_bounds(s, &next) {
        Some(next)
    } else {
        None
    }
}

fn load_timeline_month_into_cache(s: State, target_ym: String, explicit: bool) {
    let token = s.token.get();
    if token.is_empty()
        || target_ym.trim().len() != 7
        || s.calendar_timeline_loading_more.get()
        || !is_month_within_calendar_bounds(s, &target_ym)
    {
        return;
    }
    if s.calendar_month_cache
        .get()
        .iter()
        .any(|(m, days)| m == &target_ym && !days.is_empty())
    {
        return;
    }
    let mut attempted = s.calendar_timeline_attempted.get();
    if !explicit && attempted.iter().any(|m| m == &target_ym) {
        return;
    }
    if !attempted.iter().any(|m| m == &target_ym) {
        attempted.push(target_ym.clone());
        s.calendar_timeline_attempted.set(attempted);
    }
    s.calendar_timeline_loading_more.set(true);
    let _ = spawn(async move {
        if let Ok(data) = api::fetch_calendar(&token, Some(target_ym.as_str()), false).await {
            let (days, month_days, month, _label, _today_date, _first_wd) =
                normalize_calendar_payload(data);
            let effective: &[CalendarDay] = if !month_days.is_empty() {
                &month_days
            } else {
                &days
            };
            // Only append when the backend honored ?month= (older v1.0.9 servers ignore it).
            if month == target_ym && !effective.is_empty() {
                upsert_calendar_month_cache(s, &month, effective);
            }
        }
        s.calendar_timeline_loading_more.set(false);
    });
}

fn ensure_timeline_next_month(s: State) {
    let cur = s.calendar_month.get();
    if let Some(next_ym) = shift_month_str(&cur, 1) {
        load_timeline_month_into_cache(s, next_ym, false);
    }
}

fn load_timeline_next_month(s: State, explicit: bool) {
    if let Some(next_ym) = calendar_timeline_next_month(s) {
        load_timeline_month_into_cache(s, next_ym, explicit);
    }
}

fn set_calendar_mode(s: State, mode: &'static str) {
    let value = if mode == "timeline" {
        "timeline"
    } else {
        "calendar"
    };
    s.calendar_mode.set(String::from(value));
    s.calendar_timeline_visible_month.set(String::new());
    let _ = Storage::set_item(CALENDAR_MODE_KEY, value);
    if value == "timeline" {
        ensure_timeline_next_month(s);
    }
}

fn load_home_calendar_month(s: State, target_month: Option<String>, force_refresh: bool) {
    load_home_calendar_month_with_date(s, target_month, None, force_refresh);
}

fn load_home_calendar_month_with_date(
    s: State,
    target_month: Option<String>,
    preferred_date: Option<String>,
    force_refresh: bool,
) {
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    if force_refresh {
        s.calendar_timeline_attempted.set(Vec::new());
    }
    let req_seq = s.calendar_req_seq.get().wrapping_add(1);
    s.calendar_req_seq.set(req_seq);
    s.calendar_loading.set(true);
    let _ = spawn(async move {
        let month_arg = target_month
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty());
        match api::fetch_calendar(&token, month_arg, force_refresh).await {
            Ok(data) => {
                if s.calendar_req_seq.get() != req_seq {
                    return;
                }
                let today_weekday_hint = data.today_weekday;
                let (days, month_days, month, month_label, today_date, first_wd) =
                    normalize_calendar_payload(data);
                let effective: &[CalendarDay] = if !month_days.is_empty() {
                    &month_days
                } else {
                    &days
                };
                upsert_calendar_month_cache(s, &month, effective);
                let prev_date = s.calendar_selected_date.get();
                let prev_month = s.calendar_month.get();
                let month_changed = !month.is_empty() && month != prev_month;
                let pref = preferred_date
                    .as_deref()
                    .map(str::trim)
                    .filter(|d| !d.is_empty() && effective.iter().any(|day| day.date == *d))
                    .map(str::to_string);
                let keep_prev = !month_changed
                    && !prev_date.is_empty()
                    && effective.iter().any(|d| d.date == prev_date);
                let target_date = if let Some(d) = pref {
                    d
                } else if keep_prev {
                    prev_date
                } else if let Some(today_day) = effective.iter().find(|d| d.is_today) {
                    today_day.date.clone()
                } else if let Some(first_non_empty) =
                    effective.iter().find(|d| !d.items.is_empty())
                {
                    first_non_empty.date.clone()
                } else {
                    effective
                        .first()
                        .map(|d| d.date.clone())
                        .unwrap_or_default()
                };
                let target_wd = effective
                    .iter()
                    .find(|d| d.date == target_date)
                    .map(|d| d.weekday)
                    .filter(|w| (1..=7).contains(w))
                    .unwrap_or_else(|| {
                        if (1..=7).contains(&today_weekday_hint) {
                            today_weekday_hint
                        } else {
                            1
                        }
                    });
                if month_changed {
                    s.calendar_timeline_full.set(false);
                }
                s.calendar_timeline_visible_month.set(String::new());
                s.calendar_days.set(days);
                s.calendar_month_days.set(month_days);
                s.calendar_month.set(month);
                s.calendar_month_label.set(month_label);
                if !today_date.trim().is_empty() {
                    s.calendar_today_date.set(today_date);
                }
                s.calendar_first_weekday.set(first_wd);
                s.calendar_selected_date.set(target_date);
                s.calendar_weekday.set(target_wd);
                s.calendar_loaded.set(true);
                if s.calendar_mode.get() == "timeline" {
                    ensure_timeline_next_month(s);
                }
            }
            Err(err) => {
                if s.calendar_req_seq.get() != req_seq {
                    return;
                }
                if err.unauthorized {
                    handle_unauthorized(s, err);
                }
                s.calendar_loaded.set(true);
            }
        }
        if s.calendar_req_seq.get() == req_seq {
            s.calendar_loading.set(false);
        }
    });
}

fn load_home_calendar(s: State, force_refresh: bool) {
    let cur = s.calendar_month.get();
    let target = if cur.trim().is_empty() {
        None
    } else {
        Some(cur)
    };
    load_home_calendar_month(s, target, force_refresh);
}

fn load_home_rail(s: State, category: &'static str, force_refresh: bool) {
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    let (items_sig, has_more_sig) = rail_signals(s, category);
    let is_primary = category == "all";
    if is_primary {
        s.home_loading.set(true);
        s.home_error.set(String::new());
        s.home_unsupported.set(false);
    }
    let _ = spawn(async move {
        match api::fetch_trending(&token, category, 1, force_refresh).await {
            Ok(data) => {
                let has_more = data.has_more || data.items.len() >= 20;
                items_sig.set(data.items);
                has_more_sig.set(has_more);
                if is_primary {
                    s.home_loaded.set(true);
                    s.home_error.set(String::new());
                    s.home_unsupported.set(false);
                }
            }
            Err(err) if err.not_found => {
                items_sig.set(Vec::new());
                has_more_sig.set(false);
                if is_primary {
                    s.home_loaded.set(true);
                    s.home_unsupported.set(true);
                    s.home_error.set(String::new());
                }
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                if is_primary {
                    s.home_error.set(message);
                    s.home_loaded.set(true);
                }
            }
        }
        if is_primary {
            s.home_loading.set(false);
        }
    });
}

fn load_home_all(s: State, force_refresh: bool) {
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    load_home_calendar(s, force_refresh);
    load_home_rail(s, "all", force_refresh);
    load_home_rail(s, "movie", force_refresh);
    load_home_rail(s, "tv", force_refresh);
    load_home_rail(s, "showing", force_refresh);
}

fn candidate_dedup_key(item: &Candidate) -> String {
    if !item.media_id.trim().is_empty() {
        format!("{}|{}", item.media_source.trim(), item.media_id.trim())
    } else {
        format!("{}|{}", item.title.trim(), item.year.trim())
    }
}

fn open_category_more(s: State, category: &'static str) {
    let (rail_items, rail_has_more) = rail_signals(s, category);
    let initial = rail_items.get();
    let has_more = rail_has_more.get();
    s.more_category.set(String::from(category));
    s.more_items.set(initial.clone());
    s.more_page.set(1);
    s.more_has_more.set(has_more);
    s.more_error.set(String::new());
    s.more_loading.set(false);
    push_subpage(s, Tab::CategoryMore);
    if initial.is_empty() {
        load_category_more_page(s, String::from(category), 1, false, false);
    }
}

fn load_category_more_page(
    s: State,
    category: String,
    page: i64,
    append: bool,
    force_refresh: bool,
) {
    let token = s.token.get();
    if token.is_empty() || s.more_loading.get() {
        return;
    }
    s.more_loading.set(true);
    s.more_error.set(String::new());
    let _ = spawn(async move {
        match api::fetch_trending(&token, &category, page, force_refresh).await {
            Ok(data) => {
                if append {
                    let mut existing = s.more_items.get();
                    let mut seen: Vec<String> =
                        existing.iter().map(candidate_dedup_key).collect();
                    let mut added = 0_usize;
                    for item in data.items {
                        let key = candidate_dedup_key(&item);
                        if !seen.contains(&key) {
                            seen.push(key);
                            existing.push(item);
                            added += 1;
                        }
                    }
                    s.more_items.set(existing);
                    s.more_page.set(page);
                    s.more_has_more.set(data.has_more && added > 0);
                } else {
                    s.more_items.set(data.items);
                    s.more_page.set(page);
                    s.more_has_more.set(data.has_more);
                }
                s.more_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.more_error.set(message);
            }
        }
        s.more_loading.set(false);
    });
}

fn open_detail(s: State, target: DetailTarget) {
    let next_seq = s.detail_req_seq.get().wrapping_add(1);
    s.detail_req_seq.set(next_seq);
    s.detail_target.set(Some(target.clone()));
    s.detail_data.set(None);
    s.detail_error.set(String::new());
    s.detail_season.set(1);
    s.detail_sub_busy.set(false);
    s.detail_sub_feedback.set(String::new());
    s.detail_sub_ok.set(true);
    push_subpage(s, Tab::Detail);
    fetch_detail_for_current(s, target, next_seq, None);
}

fn fetch_detail_for_current(
    s: State,
    target: DetailTarget,
    seq: u64,
    season: Option<i64>,
) {
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    s.detail_loading.set(true);
    s.detail_error.set(String::new());
    let _ = spawn(async move {
        let res = api::fetch_media_detail(
            &token,
            &target.media_source,
            &target.media_id,
            &target.media_type,
            &target.title,
            &target.year,
            season,
        )
        .await;
        if s.detail_req_seq.get() != seq {
            return;
        }
        match res {
            Ok(detail) => {
                if let Some(req_season) = season.filter(|v| *v > 0) {
                    s.detail_season.set(req_season);
                } else if let Some(sel) = detail.selected_season.filter(|v| *v > 0) {
                    s.detail_season.set(sel);
                } else if let Some(first_season) = detail
                    .seasons
                    .iter()
                    .find(|item| item.season_number > 0)
                    .map(|item| item.season_number)
                {
                    s.detail_season.set(first_season);
                }
                sync_candidate_from_detail(s, &target, &detail);
                s.detail_data.set(Some(detail));
                s.detail_error.set(String::new());
            }
            Err(err) if err.not_found => {
                // 服务端尚未升级到 v1.0.6 时仍展示已有基础信息，同时明确提示升级插件以拉取主创/演职员与完整资料。
                s.detail_error.set(String::from(
                    "服务端插件尚未更新到 v1.0.6，暂无法拉取主创团队与完整资料",
                ));
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.detail_error.set(message);
            }
        }
        s.detail_loading.set(false);
    });
}

fn apply_detail_to_candidate(
    cand: &mut Candidate,
    target: &DetailTarget,
    detail: &MediaDetail,
) -> bool {
    let id_match = (!target.media_id.trim().is_empty()
        && cand.media_id.trim() == target.media_id.trim()
        && (target.media_source.trim().is_empty()
            || cand.media_source.trim().is_empty()
            || cand.media_source.trim() == target.media_source.trim()))
        || (!detail.media_id.trim().is_empty()
            && cand.media_id.trim() == detail.media_id.trim()
            && (detail.media_source.trim().is_empty()
                || cand.media_source.trim().is_empty()
                || cand.media_source.trim() == detail.media_source.trim()));
    let title_match = !target.title.trim().is_empty()
        && cand.title.trim() == target.title.trim()
        && (target.year.trim().is_empty() || cand.year.trim() == target.year.trim());
    if !id_match && !title_match {
        return false;
    }
    let mut changed = false;
    let new_title = detail.title.trim();
    if !new_title.is_empty() && cand.title.trim() != new_title {
        cand.title = new_title.to_string();
        changed = true;
    }
    if cand.poster.is_none() && detail.poster.is_some() {
        cand.poster = detail.poster.clone();
        changed = true;
    }
    if cand.vote.is_none() && detail.vote.is_some() {
        cand.vote = detail.vote;
        changed = true;
    }
    if cand.year.trim().is_empty() && !detail.year.trim().is_empty() {
        cand.year = detail.year.clone();
        changed = true;
    }
    if cand.overview.trim().is_empty() && !detail.overview.trim().is_empty() {
        cand.overview = detail.overview.clone();
        changed = true;
    }
    changed
}

fn sync_candidate_list_from_detail(
    sig: Signal<Vec<Candidate>>,
    target: &DetailTarget,
    detail: &MediaDetail,
) {
    let mut list = sig.get();
    let mut any_changed = false;
    for cand in &mut list {
        if apply_detail_to_candidate(cand, target, detail) {
            any_changed = true;
        }
    }
    if any_changed {
        sig.set(list);
    }
}

fn sync_calendar_days_from_detail(
    sig: Signal<Vec<CalendarDay>>,
    target: &DetailTarget,
    detail: &MediaDetail,
) {
    let mut days = sig.get();
    let mut any_changed = false;
    for day in &mut days {
        for cand in &mut day.items {
            if apply_detail_to_candidate(cand, target, detail) {
                any_changed = true;
            }
        }
    }
    if any_changed {
        sig.set(days);
    }
}

fn sync_candidate_from_detail(s: State, target: &DetailTarget, detail: &MediaDetail) {
    if detail.title.trim().is_empty() {
        return;
    }
    sync_candidate_list_from_detail(s.home_all, target, detail);
    sync_candidate_list_from_detail(s.home_movie, target, detail);
    sync_candidate_list_from_detail(s.home_tv, target, detail);
    sync_candidate_list_from_detail(s.home_showing, target, detail);
    sync_candidate_list_from_detail(s.more_items, target, detail);
    sync_candidate_list_from_detail(s.search_results, target, detail);
    sync_calendar_days_from_detail(s.calendar_days, target, detail);
    sync_calendar_days_from_detail(s.calendar_month_days, target, detail);
    let mut cache = s.calendar_month_cache.get();
    let mut cache_changed = false;
    for (_, days) in &mut cache {
        for day in days {
            for item in &mut day.items {
                if apply_detail_to_candidate(item, target, detail) {
                    cache_changed = true;
                }
            }
        }
    }
    if cache_changed {
        s.calendar_month_cache.set(cache);
    }
}

fn open_candidate_detail(s: State, candidate: Candidate) {
    open_detail(
        s,
        DetailTarget {
            title: candidate.title,
            year: candidate.year,
            media_type: candidate.media_type,
            media_source: candidate.media_source,
            media_id: candidate.media_id,
            poster: candidate.poster,
            backdrop: candidate.backdrop,
            vote: candidate.vote,
            overview: candidate.overview,
            release_date: candidate.release_date,
            number_of_seasons: candidate.number_of_seasons,
            context_badge: String::new(),
        },
    );
}

fn open_subscription_detail(s: State, sub: Subscription) {
    let is_completed = sub.state.trim().eq_ignore_ascii_case("C")
        || sub.state.trim().eq_ignore_ascii_case("COMPLETED")
        || sub.state.trim().eq_ignore_ascii_case("DONE");
    let mut parts: Vec<String> = Vec::new();
    if is_completed {
        parts.push(String::from("已入库"));
        if !sub.date.trim().is_empty() {
            parts.push(format!("入库于 {}", short_date_text(&sub.date)));
        }
    } else {
        if let Some((label, _, _)) = format_subscription_state(&sub.state) {
            parts.push(format!("订阅状态：{label}"));
        }
        if let (Some(total), Some(lack)) = (sub.total_episode, sub.lack_episode) {
            if total > 0 {
                parts.push(format!("已入库 {}/{} 集", (total - lack).max(0), total));
            }
        }
    }
    open_detail(
        s,
        DetailTarget {
            title: if sub.name.trim().is_empty() {
                String::from("未命名订阅")
            } else {
                sub.name
            },
            year: sub.year,
            media_type: sub.media_type,
            media_source: sub.media_source.unwrap_or_default(),
            media_id: sub.media_id.unwrap_or_default(),
            poster: sub.poster,
            backdrop: sub.backdrop,
            vote: sub.vote,
            overview: sub.description,
            release_date: String::new(),
            number_of_seasons: sub.season,
            context_badge: parts.join(" · "),
        },
    );
}

fn open_emby_detail(s: State, item: EmbyCard) {
    let media_type = match item.media_type.trim() {
        "Movie" | "movie" => String::from("电影"),
        "Series" | "series" | "Episode" | "episode" | "Season" | "season" => {
            String::from("电视剧")
        }
        other => other.to_owned(),
    };
    let mut parts: Vec<String> = Vec::new();
    if !item.server.trim().is_empty() {
        parts.push(format!("媒体库：{}", item.server.trim()));
    }
    if let Some(pct) = item
        .played_percentage
        .or(item.percent)
        .filter(|value| *value > 0.0)
    {
        parts.push(format!("已看 {}%", pct.round() as i64));
    }
    open_detail(
        s,
        DetailTarget {
            title: item.title,
            year: item.year,
            media_type,
            media_source: String::new(),
            media_id: String::new(),
            poster: item.image,
            backdrop: item.backdrop,
            vote: item.rating,
            overview: item.overview,
            release_date: String::new(),
            number_of_seasons: item.season_number,
            context_badge: parts.join(" · "),
        },
    );
}

fn open_search(s: State) {
    push_subpage(s, Tab::Search);
}

fn close_search(s: State) {
    pop_subpage(s);
}

fn open_in_search(s: State, title: String) {
    let keyword = title.trim().to_owned();
    if keyword.is_empty() {
        return;
    }
    open_search(s);
    s.search_query.set(keyword.clone());
    run_search(s, keyword);
}

fn toggle_subs_view(s: State) {
    let next = !s.subs_grid.get();
    s.subs_grid.set(next);
    let _ = Storage::set_item(SUBS_VIEW_KEY, if next { "grid" } else { "list" });
}

fn switch_subs_scope(s: State, scope: &'static str) {
    let next_scope = if scope == "all" { "all" } else { "mine" };
    if s.subs_scope.get() == next_scope {
        return;
    }
    s.subs_scope.set(String::from(next_scope));
    s.subs_req_seq.set(s.subs_req_seq.get().wrapping_add(1));
    s.subs_history_req_seq
        .set(s.subs_history_req_seq.get().wrapping_add(1));
    s.subs.set(Vec::new());
    s.subs_total.set(0);
    s.subs_page.set(1);
    s.subs_has_more.set(false);
    s.subs_loading.set(false);
    s.subs_loading_more.set(false);
    s.subs_error.set(String::new());
    s.subs_history.set(Vec::new());
    s.subs_history_total.set(0);
    s.subs_history_page.set(1);
    s.subs_history_has_more.set(false);
    s.subs_history_loading.set(false);
    s.subs_history_loading_more.set(false);
    s.subs_history_error.set(String::new());
    refresh_all_subscriptions(s);
}

fn load_subscriptions(s: State) {
    let token = s.token.get();
    if token.is_empty() || s.subs_loading.get() {
        return;
    }
    let _ = spawn(async move {
        load_subscriptions_inner(s, &token).await;
    });
}

async fn load_subscriptions_inner(s: State, token: &str) {
    if token.is_empty() {
        return;
    }
    let req_scope = s.subs_scope.get();
    let seq = s.subs_req_seq.get().wrapping_add(1);
    s.subs_req_seq.set(seq);
    s.subs_loading.set(true);
    match api::fetch_subscriptions(token, 1, SUBS_PAGE_SIZE, &req_scope).await {
        Ok(data) => {
            if s.subs_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                return;
            }
            let scope_unsupported = req_scope == "mine" && data.scope.trim() != "mine";
            s.subs_scope_unsupported.set(scope_unsupported);
            let loaded = data.items.len() as i64;
            let total = data.total.max(loaded);
            s.subs.set(data.items);
            s.subs_total.set(total);
            if req_scope == "mine" {
                s.my_subs_total.set(total);
            }
            s.subs_page.set(1);
            s.subs_has_more.set(loaded < total && loaded > 0);
            s.subs_error.set(String::new());
        }
        Err(err) => {
            if s.subs_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                return;
            }
            let message = handle_unauthorized(s, err);
            s.subs_error.set(message);
        }
    }
    if s.subs_req_seq.get() == seq {
        s.subs_loading.set(false);
    }
}

fn short_date_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 10 {
        trimmed.chars().take(10).collect()
    } else {
        trimmed.to_owned()
    }
}

fn max_history_id(items: &[Subscription]) -> Option<i64> {
    items.iter().filter_map(|item| item.id).max()
}

fn read_seen_history_id() -> Option<i64> {
    Storage::get_item(SUBS_HISTORY_SEEN_KEY)
        .and_then(|v| v.trim().parse::<i64>().ok())
}

fn mark_subs_history_seen(s: State) {
    if s.subs_scope.get() != "mine" {
        return;
    }
    if let Some(max_id) = max_history_id(&s.subs_history.get()) {
        let _ = Storage::set_item(SUBS_HISTORY_SEEN_KEY, max_id.to_string());
    }
    if s.subs_history_unseen.get() != 0 {
        s.subs_history_unseen.set(0);
    }
}

fn switch_subs_tab(s: State, tab: &'static str) {
    s.subs_tab.set(String::from(tab));
    if tab == "completed" {
        mark_subs_history_seen(s);
        if s.subs_history.get().is_empty()
            && !s.subs_history_loading.get()
            && !s.subs_history_unsupported.get()
        {
            load_subscription_history(s);
        }
    }
}

fn refresh_all_subscriptions(s: State) {
    load_subscriptions(s);
    load_subscription_history(s);
}

fn load_subscription_history(s: State) {
    let token = s.token.get();
    if token.is_empty() || s.subs_history_loading.get() {
        return;
    }
    let _ = spawn(async move {
        load_subscription_history_inner(s, &token).await;
    });
}

async fn load_subscription_history_inner(s: State, token: &str) {
    if token.is_empty() {
        return;
    }
    let req_scope = s.subs_scope.get();
    let seq = s.subs_history_req_seq.get().wrapping_add(1);
    s.subs_history_req_seq.set(seq);
    s.subs_history_loading.set(true);
    match api::fetch_subscription_history(token, 1, SUBS_PAGE_SIZE, &req_scope).await {
        Ok(data) => {
            if s.subs_history_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                return;
            }
            let loaded = data.items.len() as i64;
            let total = data.total.max(loaded);
            if req_scope == "mine" {
                let latest_id = max_history_id(&data.items);
                let unseen = match read_seen_history_id() {
                    None => {
                        if let Some(max_id) = latest_id {
                            let _ = Storage::set_item(SUBS_HISTORY_SEEN_KEY, max_id.to_string());
                        }
                        0
                    }
                    Some(_)
                        if s.tab.get() == Tab::Subscriptions
                            && s.subs_tab.get() == "completed" =>
                    {
                        if let Some(max_id) = latest_id {
                            let _ = Storage::set_item(SUBS_HISTORY_SEEN_KEY, max_id.to_string());
                        }
                        0
                    }
                    Some(seen) => data
                        .items
                        .iter()
                        .filter(|item| item.id.unwrap_or(0) > seen)
                        .count() as i64,
                };
                s.subs_history_unseen.set(unseen);
            }
            s.subs_history.set(data.items);
            s.subs_history_total.set(total);
            s.subs_history_page.set(1);
            s.subs_history_has_more.set(loaded < total && loaded > 0);
            s.subs_history_error.set(String::new());
            s.subs_history_unsupported.set(false);
        }
        Err(err) => {
            if s.subs_history_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                return;
            }
            if err.not_found {
                s.subs_history_unsupported.set(true);
                s.subs_history_error.set(String::new());
            } else {
                let message = handle_unauthorized(s, err);
                s.subs_history_error.set(message);
            }
        }
    }
    if s.subs_history_req_seq.get() == seq {
        s.subs_history_loading.set(false);
    }
}

fn load_more_subscription_history(s: State) {
    let token = s.token.get();
    if token.is_empty()
        || s.subs_history_loading.get()
        || s.subs_history_loading_more.get()
        || !s.subs_history_has_more.get()
    {
        return;
    }
    let next_page = s.subs_history_page.get() + 1;
    let req_scope = s.subs_scope.get();
    let seq = s.subs_history_req_seq.get();
    s.subs_history_loading_more.set(true);
    let _ = spawn(async move {
        match api::fetch_subscription_history(&token, next_page, SUBS_PAGE_SIZE, &req_scope).await {
            Ok(data) => {
                if s.subs_history_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                    return;
                }
                let mut merged = s.subs_history.get();
                let prev_len = merged.len();
                for item in data.items {
                    let exists = item.id.is_some() && merged.iter().any(|old| old.id == item.id);
                    if !exists {
                        merged.push(item);
                    }
                }
                let added = merged.len() > prev_len;
                let total = data.total.max(merged.len() as i64);
                s.subs_history.set(merged);
                s.subs_history_total.set(total);
                s.subs_history_page.set(next_page);
                s.subs_history_has_more
                    .set(added && (s.subs_history.get().len() as i64) < total);
                s.subs_history_error.set(String::new());
            }
            Err(err) => {
                if s.subs_history_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                    return;
                }
                let message = handle_unauthorized(s, err);
                s.subs_history_error.set(message);
            }
        }
        if s.subs_history_req_seq.get() == seq {
            s.subs_history_loading_more.set(false);
        }
    });
}

fn load_more_subscriptions(s: State) {
    let token = s.token.get();
    if token.is_empty()
        || s.subs_loading.get()
        || s.subs_loading_more.get()
        || !s.subs_has_more.get()
    {
        return;
    }
    let next_page = s.subs_page.get() + 1;
    let req_scope = s.subs_scope.get();
    let seq = s.subs_req_seq.get();
    s.subs_loading_more.set(true);
    let _ = spawn(async move {
        match api::fetch_subscriptions(&token, next_page, SUBS_PAGE_SIZE, &req_scope).await {
            Ok(data) => {
                if s.subs_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                    return;
                }
                let mut existing = s.subs.get();
                let mut added = 0_usize;
                for item in data.items {
                    let dup = existing.iter().any(|cur| {
                        (cur.id.is_some() && cur.id == item.id)
                            || (cur.id.is_none()
                                && cur.name == item.name
                                && cur.season == item.season)
                    });
                    if !dup {
                        existing.push(item);
                        added += 1;
                    }
                }
                let loaded = existing.len() as i64;
                let total = data.total.max(loaded);
                s.subs.set(existing);
                s.subs_total.set(total);
                if req_scope == "mine" {
                    s.my_subs_total.set(total);
                }
                s.subs_page.set(next_page);
                s.subs_has_more.set(loaded < total && added > 0);
                s.subs_error.set(String::new());
            }
            Err(err) => {
                if s.subs_req_seq.get() != seq || s.subs_scope.get() != req_scope {
                    return;
                }
                let message = handle_unauthorized(s, err);
                s.subs_error.set(message);
            }
        }
        if s.subs_req_seq.get() == seq {
            s.subs_loading_more.set(false);
        }
    });
}

fn load_emby_initial(s: State) {
    let token = s.token.get();
    if token.is_empty() || s.emby_loading.get() {
        return;
    }
    s.emby_loading.set(true);
    let _ = spawn(async move {
        match api::fetch_emby_libraries(&token).await {
            Ok(data) => {
                let servers = data.servers;
                let previous = s.selected_server.get();
                let next_server = servers
                    .iter()
                    .find(|server| server.name == previous)
                    .map(|server| server.name.clone())
                    .or_else(|| servers.first().map(|server| server.name.clone()))
                    .unwrap_or_default();
                let next_libs = servers
                    .iter()
                    .find(|server| server.name == next_server)
                    .map(|server| server.libraries.clone())
                    .unwrap_or_default();
                s.emby_servers.set(servers.clone());
                s.emby_libraries.set(next_libs);
                s.selected_server.set(next_server.clone());
                s.emby_loaded.set(true);
                if next_server.is_empty() {
                    s.emby_items.set(Vec::new());
                    s.emby_error.set(String::new());
                    s.emby_loading.set(false);
                    return;
                }
                let previous_lib = s.selected_library.get();
                let valid = servers
                    .iter()
                    .find(|server| server.name == next_server)
                    .map(|server| {
                        previous_lib == "latest"
                            || server.libraries.iter().any(|lib| lib.id == previous_lib)
                    })
                    .unwrap_or(false);
                let next_lib = if valid {
                    previous_lib
                } else {
                    String::from("latest")
                };
                s.selected_library.set(next_lib.clone());
                load_emby_content_inner(s, &token, &next_server, &next_lib).await;
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_loading.set(false);
            }
        }
    });
}

async fn load_emby_content_inner(s: State, token: &str, server: &str, library: &str) {
    s.emby_loading.set(true);
    s.emby_loading_more.set(false);
    if library == "latest" {
        match api::fetch_emby_latest(token, Some(server), EMBY_LATEST_STEP).await {
            Ok(data) => {
                let loaded = data.items.len() as i64;
                s.emby_items.set(data.items);
                s.emby_total_count.set(loaded);
                s.emby_latest_count.set(EMBY_LATEST_STEP);
                s.emby_next_start.set(None);
                s.emby_has_more.set(data.has_more);
                s.emby_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_items.set(Vec::new());
                s.emby_has_more.set(false);
            }
        }
    } else {
        match api::fetch_emby_items(token, server, library, 0, EMBY_ITEMS_PAGE_SIZE).await {
            Ok(data) => {
                let loaded = data.items.len() as i64;
                s.emby_items.set(data.items);
                s.emby_total_count.set(data.total_count.max(loaded));
                s.emby_next_start.set(data.next_start_index);
                s.emby_has_more.set(data.has_more);
                s.emby_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_items.set(Vec::new());
                s.emby_has_more.set(false);
                s.emby_next_start.set(None);
            }
        }
    }
    s.emby_loading.set(false);
}

fn load_emby_content(s: State, server: String, library: String) {
    let token = s.token.get();
    if token.is_empty() || server.is_empty() {
        return;
    }
    let _ = spawn(async move {
        load_emby_content_inner(s, &token, &server, &library).await;
    });
}

fn load_more_emby(s: State) {
    let token = s.token.get();
    let server = s.selected_server.get();
    let library = s.selected_library.get();
    if token.is_empty()
        || server.is_empty()
        || s.emby_search_mode.get()
        || s.emby_loading.get()
        || s.emby_loading_more.get()
        || !s.emby_has_more.get()
    {
        return;
    }
    s.emby_loading_more.set(true);
    let _ = spawn(async move {
        if library == "latest" {
            let next_count = (s.emby_latest_count.get() + EMBY_LATEST_STEP).min(100);
            match api::fetch_emby_latest(&token, Some(&server), next_count).await {
                Ok(data) => {
                    let prev_len = s.emby_items.get().len();
                    let new_len = data.items.len();
                    s.emby_items.set(data.items);
                    s.emby_total_count.set(new_len as i64);
                    s.emby_latest_count.set(next_count);
                    s.emby_has_more.set(data.has_more && new_len > prev_len && next_count < 100);
                    s.emby_error.set(String::new());
                }
                Err(err) => {
                    let message = handle_unauthorized(s, err);
                    s.emby_error.set(message);
                }
            }
        } else {
            let start = s
                .emby_next_start
                .get()
                .unwrap_or_else(|| s.emby_items.get().len() as i64);
            match api::fetch_emby_items(&token, &server, &library, start, EMBY_ITEMS_PAGE_SIZE)
                .await
            {
                Ok(data) => {
                    let mut existing = s.emby_items.get();
                    let mut added = 0_usize;
                    for item in data.items {
                        let dup = existing
                            .iter()
                            .any(|cur| cur.item_id == item.item_id && cur.server == item.server);
                        if !dup {
                            existing.push(item);
                            added += 1;
                        }
                    }
                    let loaded = existing.len() as i64;
                    s.emby_items.set(existing);
                    s.emby_total_count.set(data.total_count.max(loaded));
                    s.emby_next_start.set(data.next_start_index);
                    s.emby_has_more.set(data.has_more && added > 0);
                    s.emby_error.set(String::new());
                }
                Err(err) => {
                    let message = handle_unauthorized(s, err);
                    s.emby_error.set(message);
                }
            }
        }
        s.emby_loading_more.set(false);
    });
}

fn run_emby_search(s: State, keyword: String) {
    let keyword = keyword.trim().to_owned();
    if keyword.is_empty() || s.emby_loading.get() {
        return;
    }
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    s.emby_loading.set(true);
    let server = s.selected_server.get();
    let _ = spawn(async move {
        let server_opt = if server.is_empty() { None } else { Some(server.as_str()) };
        match api::search_emby(&token, &keyword, server_opt).await {
            Ok(data) => {
                s.emby_items.set(data.items);
                s.emby_has_more.set(false);
                s.emby_next_start.set(None);
                s.emby_search_mode.set(true);
                s.emby_search_keyword.set(keyword);
                s.emby_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_items.set(Vec::new());
                s.emby_has_more.set(false);
            }
        }
        s.emby_loading.set(false);
    });
}

fn clear_emby_search(s: State) {
    s.emby_query.set(String::new());
    s.emby_search_open.set(false);
    let server = s.selected_server.get();
    let library = s.selected_library.get();
    let token = s.token.get();
    if server.is_empty() || token.is_empty() {
        s.emby_search_keyword.set(String::new());
        s.emby_search_mode.set(false);
        return;
    }
    if s.emby_loading.get() {
        return;
    }
    let _ = spawn(async move {
        load_emby_content_inner(s, &token, &server, &library).await;
        s.emby_search_keyword.set(String::new());
        s.emby_search_mode.set(false);
    });
}

fn load_search_history() -> Vec<String> {
    Storage::get_item(SEARCH_HISTORY_KEY)
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .take(8)
        .collect()
}

fn record_search_history(s: State, keyword: &str) {
    let trimmed = keyword.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut items = s.search_history.get();
    items.retain(|existing| existing != trimmed);
    items.insert(0, trimmed.to_owned());
    items.truncate(8);
    let serialized = items.join("\n");
    s.search_history.set(items);
    let _ = Storage::set_item(SEARCH_HISTORY_KEY, serialized);
}

fn clear_search_history(s: State) {
    s.search_history.set(Vec::new());
    Storage::remove_item(SEARCH_HISTORY_KEY);
}

fn reset_search_input(s: State) {
    s.search_query.set(String::new());
    s.search_keyword.set(String::new());
    s.search_results.set(Vec::new());
    s.search_searched.set(false);
    s.search_error.set(String::new());
    s.search_filter.set(String::from("all"));
}

fn run_search(s: State, keyword: String) {
    let keyword = keyword.trim().to_owned();
    if keyword.is_empty() {
        s.search_error.set(String::from("请输入要搜索的片名"));
        return;
    }
    if s.search_loading.get() {
        return;
    }
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    record_search_history(s, &keyword);
    s.search_filter.set(String::from("all"));
    s.search_loading.set(true);
    let _ = spawn(async move {
        match api::search_media(&token, &keyword).await {
            Ok(data) => {
                s.search_results.set(data.items);
                s.search_searched.set(true);
                s.search_keyword.set(keyword);
                s.search_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.search_error.set(message);
                s.search_results.set(Vec::new());
                s.search_searched.set(true);
            }
        }
        s.search_loading.set(false);
    });
}

fn apply_emby_library(s: State, server: String, library: String) {
    s.selected_server.set(server.clone());
    s.selected_library.set(library.clone());
    s.emby_query.set(String::new());
    s.emby_search_keyword.set(String::new());
    s.emby_search_open.set(false);
    s.emby_search_mode.set(false);
    load_emby_content(s, server, library);
}
fn select_emby_server(s: State, name: String) {
    if s.selected_server.get() == name {
        return;
    }
    let server = s
        .emby_servers
        .get()
        .into_iter()
        .find(|server| server.name == name);
    if let Some(server) = server {
        s.emby_libraries.set(server.libraries.clone());
        apply_emby_library(s, server.name, String::from("latest"));
    }
}

fn refresh_emby(s: State) {
    if s.emby_search_mode.get() && !s.emby_search_keyword.get().is_empty() {
        run_emby_search(s, s.emby_search_keyword.get());
    } else if !s.emby_loaded.get() {
        load_emby_initial(s);
    } else if !s.selected_server.get().is_empty() {
        load_emby_content(s, s.selected_server.get(), s.selected_library.get());
    } else {
        load_emby_initial(s);
    }
}

fn refresh_profile(s: State) {
    let token = s.token.get();
    if token.is_empty() || s.profile_loading.get() {
        return;
    }
    s.profile_loading.set(true);
    s.profile_error.set(String::new());
    let _ = spawn(async move {
        match api::me(&token).await {
            Ok(user) => {
                s.user.set(Some(user));
                s.profile_error.set(String::new());
                load_subscriptions_inner(s, &token).await;
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.profile_error.set(message);
            }
        }
        s.profile_loading.set(false);
    });
}

fn subscribe_candidate(
    s: State,
    candidate: Candidate,
    season: Option<i64>,
    busy: Signal<bool>,
    feedback: Signal<String>,
    feedback_ok: Signal<bool>,
) {
    if busy.get() {
        return;
    }
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    busy.set(true);
    feedback.set(String::new());
    let _ = spawn(async move {
        match api::subscribe_media(&token, &candidate, season).await {
            Ok(data) => {
                let ok = data.added || data.exists || data.my_added || data.already_mine;
                let message = if !data.message.trim().is_empty() {
                    data.message
                } else if data.my_added && data.exists {
                    String::from("已加入我的订阅（全站追更中）")
                } else if data.already_mine {
                    String::from("已在我的订阅列表中")
                } else if data.added {
                    String::from("已添加订阅")
                } else if data.exists {
                    String::from("已在订阅列表中")
                } else {
                    String::from("操作完成")
                };
                feedback_ok.set(ok);
                feedback.set(message);
                if ok {
                    let cand_id = candidate.media_id.trim();
                    let cand_title = candidate.title.trim();
                    if let Some(mut cur_detail) = s.detail_data.get() {
                        let matched = (!cand_id.is_empty()
                            && cur_detail.media_id.trim() == cand_id)
                            || (!cand_title.is_empty()
                                && cur_detail.title.trim() == cand_title);
                        if matched {
                            cur_detail.subscribed = true;
                            cur_detail.my_subscribed = true;
                            s.detail_data.set(Some(cur_detail));
                        }
                    }
                    let mut search_list = s.search_results.get();
                    let mut search_changed = false;
                    for item in &mut search_list {
                        let matched = (!cand_id.is_empty() && item.media_id.trim() == cand_id)
                            || (!cand_title.is_empty() && item.title.trim() == cand_title);
                        if matched && (!item.subscribed || !item.my_subscribed) {
                            item.subscribed = true;
                            item.my_subscribed = true;
                            search_changed = true;
                        }
                    }
                    if search_changed {
                        s.search_results.set(search_list);
                    }
                }
                load_subscriptions_inner(s, &token).await;
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                feedback_ok.set(false);
                feedback.set(message);
            }
        }
        busy.set(false);
    });
}

// ---------- Unified Liquid Glass Design System ----------

fn glass_canvas<T: Styled>(el: T) -> T {
    el.bg(rgb(0xf4f6f9))
}

fn glass_surface<T: Styled>(el: T) -> T {
    el.border_1()
        .border_color(rgba(0x0f172a10))
        .bg(rgb(CARD))
        .shadow_xs()
}

/// Lightweight card surface for repeating list rows so scrolling stays 60fps.
fn glass_list_card<T: Styled>(el: T) -> T {
    el.border_1()
        .border_color(rgba(0x0f172a10))
        .bg(rgb(CARD))
}

fn glass_input_surface<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .border_1()
        .border_color(rgba(0x0f172a1a))
        .bg(rgb(CARD))
        .shadow_xs()
}

fn glass_primary_pill<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .bg(rgb(0x059669))
        .shadow_sm()
}

fn glass_secondary_pill<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .border_1()
        .border_color(rgba(0x0f172a16))
        .bg(rgb(CARD))
        .shadow_xs()
}

fn glass_accent_pill<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .border_1()
        .border_color(rgba(0x10b98138))
        .bg(rgba(0x10b9811a))
}

fn glass_danger_pill<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .border_1()
        .border_color(rgba(0xef444438))
        .bg(rgba(0xef444414))
}

fn glass_dark_pill<T: Styled>(el: T) -> T {
    el.rounded(px(999.0))
        .border_1()
        .border_color(rgba(0xffffff28))
        .bg(rgba(0xffffff18))
}

fn glass_dark_card<T: Styled>(el: T) -> T {
    el.border_1()
        .border_color(rgba(0xffffff1a))
        .bg(rgba(0xffffff0f))
}

fn choice_chip(
    label: String,
    selected: Signal<String>,
    value: String,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let border_value = value.clone();
    let bg_value = value.clone();
    let text_value = value;
    view()
        .flex_shrink_0()
        .h(px(34.0))
        .px(px(14.0))
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border_1()
        .border_color(move || {
            if selected.get() == border_value {
                rgb(0x059669)
            } else {
                rgba(0x0f172a14)
            }
        })
        .bg(move || {
            if selected.get() == bg_value {
                rgb(0x059669)
            } else {
                rgb(CARD)
            }
        })
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if selected.get() == text_value {
                        rgb(0xffffff)
                    } else {
                        rgb(TEXT)
                    }
                }),
        )
}

// ---------- Shared UI helpers ----------

fn login_button(
    label: &'static str,
    primary: bool,
    busy: Signal<bool>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let base = view()
        .w_full()
        .h(px(46.0))
        .items_center()
        .justify_center();
    let styled = if primary {
        glass_primary_pill(base)
    } else {
        glass_accent_pill(base)
    };
    styled
        .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
        .active(|style| style.opacity(0.8))
        .on_press(move || {
            if !busy.get() {
                on_press();
            }
        })
        .child(
            text(label)
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if primary { rgb(0xffffff) } else { rgb(ACCENT_DARK) }),
        )
}

fn text_link(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    glass_secondary_pill(
        view()
            .h(px(32.0))
            .px(px(14.0))
            .items_center()
            .justify_center(),
    )
    .active(|style| style.opacity(0.7))
    .on_press(on_press)
    .child(
        text(label)
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ACCENT_DARK)),
    )
}

fn icon_img(asset_uri: &'static str, size: f32) -> impl IntoElement {
    image(asset_uri)
        .w(px(size))
        .h(px(size))
        .object_fit(ResizeMode::Contain)
}

fn header_icon_button(asset_uri: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    glass_secondary_pill(
        view()
            .w(px(36.0))
            .h(px(36.0))
            .flex_shrink_0()
            .items_center()
            .justify_center(),
    )
    .active(|style| style.opacity(0.7))
    .on_press(on_press)
    .child(icon_img(asset_uri, 18.0))
}

fn search_icon_button(on_press: impl Fn() + 'static) -> impl IntoElement {
    header_icon_button("asset:/icons/search.png", on_press)
}

fn refresh_icon_button(on_press: impl Fn() + 'static) -> impl IntoElement {
    header_icon_button("asset:/icons/refresh.png", on_press)
}

fn chevron_pill(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    glass_secondary_pill(
        view()
            .h(px(30.0))
            .pl(px(12.0))
            .pr(px(9.0))
            .flex_shrink_0()
            .flex_row()
            .items_center()
            .gap(px(2.0)),
    )
    .active(|style| style.opacity(0.7))
    .on_press(on_press)
    .child(
        text(label)
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT)),
    )
    .child(icon_img("asset:/icons/chevron-right.png", 13.0))
}

fn page_header(
    s: State,
    title: &'static str,
    subtitle: impl IntoReactive<SharedString> + 'static,
    on_refresh: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(18.0))
        .pt(px(16.0))
        .pb(px(10.0))
        .child(
            view()
                .flex_1()
                .gap(px(3.0))
                .child(
                    text(title)
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(TEXT)),
                )
                .child(
                    text(subtitle)
                        .number_of_lines(1u32)
                        .text_size(px(12.0))
                        .text_color(rgb(MUTED)),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(refresh_icon_button(on_refresh))
                .child(search_icon_button(move || open_search(s))),
        )
}

/// Isolates a dynamic `when(...)` slot inside its own container so mounting or
/// unmounting it never forces sibling `scroll()` / `each()` subtrees to re-serialize.
fn isolated(child: impl IntoElement) -> impl IntoElement {
    view().child(child)
}

fn error_banner(message: Signal<String>, on_retry: impl Fn() + 'static) -> impl IntoElement {
    let on_retry: Rc<dyn Fn()> = Rc::new(on_retry);
    view().child(when(
        move || !message.get().trim().is_empty(),
        move || {
            let retry = on_retry.clone();
            view()
                .mx(px(18.0))
                .mb(px(10.0))
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .rounded(px(18.0))
                .border_1()
                .border_color(rgba(0xef444438))
                .bg(rgb(0xfef2f2))
                .px(px(14.0))
                .py(px(10.0))
                .child(
                    text(move || message.get())
                        .flex_1()
                        .text_size(px(12.0))
                        .text_color(rgb(0xb91c1c)),
                )
                .child(
                    glass_danger_pill(
                        view()
                            .h(px(28.0))
                            .px(px(12.0))
                            .items_center()
                            .justify_center(),
                    )
                    .active(|style| style.opacity(0.7))
                    .on_press(move || retry())
                    .child(
                        text("重试")
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(DANGER)),
                    ),
                )
        },
    ))
}

fn loading_hint(message: &'static str) -> impl IntoElement {
    view()
        .items_center()
        .justify_center()
        .py(px(32.0))
        .child(text(message).text_size(px(13.0)).text_color(rgb(MUTED)))
}

fn empty_state(icon: &'static str, title: &'static str, hint: &'static str) -> impl IntoElement {
    view()
        .items_center()
        .gap(px(6.0))
        .px(px(24.0))
        .py(px(56.0))
        .child(text(icon).text_size(px(38.0)))
        .child(
            text(title)
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT)),
        )
        .child(
            text(hint)
                .text_size(px(12.0))
                .text_color(rgb(MUTED))
                .text_center(),
        )
}

fn three_col_rows<T>(items: Vec<T>) -> Vec<(T, Option<T>, Option<T>)> {
    let mut rows = Vec::with_capacity(items.len().div_ceil(3));
    let mut iter = items.into_iter();
    while let Some(first) = iter.next() {
        let second = iter.next();
        let third = iter.next();
        rows.push((first, second, third));
    }
    rows
}

fn three_col_key<T>(row: &(T, Option<T>, Option<T>), key_fn: impl Fn(&T) -> String) -> String {
    let mut out = key_fn(&row.0);
    if let Some(second) = row.1.as_ref() {
        out.push_str("##");
        out.push_str(&key_fn(second));
    }
    if let Some(third) = row.2.as_ref() {
        out.push_str("##");
        out.push_str(&key_fn(third));
    }
    out
}

fn poster_score_badge(score: String) -> impl IntoElement {
    view()
        .absolute()
        .right(px(5.0))
        .bottom(px(5.0))
        .px(px(5.0))
        .py(px(2.0))
        .rounded(px(5.0))
        .bg(rgba(0x000000ba))
        .child(
            text(score)
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xffffff)),
        )
}

fn grid_poster(src: Option<&str>, fallback_title: &str) -> impl IntoElement {
    let mut poster = view()
        .w_full()
        .aspect_ratio(2.0 / 3.0)
        .rounded(px(10.0))
        .overflow_hidden()
        .bg(rgb(0xe5e7eb))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(src) {
        poster = poster.child(
            image(url)
                .w_full()
                .h_full()
                .object_fit(ResizeMode::Cover),
        );
    } else {
        poster = poster.child(
            text(fallback_title.to_owned())
                .number_of_lines(3u32)
                .px(px(8.0))
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_center()
                .text_color(rgb(MUTED)),
        );
    }
    poster
}

fn poster_box(src: Option<&str>, width: f32, height: f32) -> impl IntoElement + use<> {
    let mut frame = view()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(12.0))
        .overflow_hidden()
        .bg(rgb(0xe5e7eb))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(src) {
        frame = frame.child(
            image(url)
                .w(px(width))
                .h(px(height))
                .object_fit(ResizeMode::Cover),
        );
    } else {
        frame = frame.child(text("🎬").text_size(px(22.0)));
    }
    frame
}

fn vote_text(vote: Option<f64>) -> String {
    match vote {
        Some(value) if value > 0.0 => format!("★ {:.1}", value),
        _ => String::new(),
    }
}

fn vote_short(vote: Option<f64>) -> String {
    match vote {
        Some(value) if value > 0.0 => format!("{:.1}", value),
        _ => String::new(),
    }
}

fn is_near_scroll_bottom(ev: &ScrollEvent) -> bool {
    let content_h = ev.content_size.height.0;
    let view_h = ev.size.height.0;
    let offset_y = ev.offset.y.0;
    content_h > 0.0 && offset_y + view_h + 240.0 >= content_h
}

fn load_more_footer(
    has_more: Signal<bool>,
    busy: Signal<bool>,
    count: impl Fn() -> usize + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let on_press: Rc<dyn Fn()> = Rc::new(on_press);
    view()
        .pt(px(6.0))
        .pb(px(8.0))
        .child(when(
            move || has_more.get(),
            move || {
                let on_press = on_press.clone();
                glass_accent_pill(
                    view()
                        .h(px(44.0))
                        .w_full()
                        .items_center()
                        .justify_center(),
                )
                .opacity(move || if busy.get() { 0.6_f32 } else { 1.0_f32 })
                .active(|style| style.opacity(0.78))
                .on_press(move || {
                    if !busy.get() {
                        on_press();
                    }
                })
                .child(
                    text(move || {
                        if busy.get() {
                            String::from("正在加载更多…")
                        } else {
                            String::from("加载更多")
                        }
                    })
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(ACCENT_DARK)),
                )
            },
        ))
        .child(when(
            move || !has_more.get() && count() > 0,
            move || {
                view().items_center().py(px(6.0)).child(
                    text(move || format!("已展示全部 {} 项", count()))
                        .text_size(px(11.0))
                        .text_color(rgb(SUBTLE)),
                )
            },
        ))
}

// ---------- App ----------

#[native_module("emby-portal-mp/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// 应用根组件。
#[component]
pub fn App() -> impl IntoElement {
    let state = State::new();
    glass_canvas(view().flex_1())
        .child(when(
            move || state.booting.get(),
            move || boot_screen(),
        ))
        .child(when(
            move || !state.booting.get() && state.user.get().is_none(),
            move || login_screen(state),
        ))
        .child(when(
            move || !state.booting.get() && state.user.get().is_some(),
            move || main_screen(state),
        ))
}

fn boot_screen() -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(12.0))
        .child(
            view()
                .h(px(58.0))
                .w(px(58.0))
                .items_center()
                .justify_center()
                .rounded(px(18.0))
                .border_1()
                .border_color(rgba(0x6ee7b799))
                .bg_linear_to_b()
                .gradient_from(rgba(0x10b981f0))
                .gradient_to(rgba(0x047857fa))
                .shadow_md()
                .child(
                    text("E")
                        .text_size(px(26.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                ),
        )
        .child(text("正在加载 Emby 门户…").text_size(px(13.0)).text_color(rgb(MUTED)))
}

fn login_screen(s: State) -> impl IntoElement {
    scroll()
        .flex_1()
        .bg_linear_to_b()
        .gradient_from(rgb(BG_TOP))
        .gradient_via(rgb(BG_MID))
        .gradient_to(rgb(BG_BOT))
        .child(
        view()
            .px(px(24.0))
            .pt(px(52.0))
            .pb(px(36.0))
            .gap(px(22.0))
            .child(
                view()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        view()
                            .h(px(64.0))
                            .w(px(64.0))
                            .items_center()
                            .justify_center()
                            .rounded(px(20.0))
                            .border_1()
                            .border_color(rgba(0x6ee7b799))
                            .bg_linear_to_b()
                            .gradient_from(rgba(0x10b981f0))
                            .gradient_to(rgba(0x047857fa))
                            .shadow_md()
                            .child(
                                text("E")
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff)),
                            ),
                    )
                    .child(
                        text("Emby 门户")
                            .text_size(px(24.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT)),
                    )
                    .child(
                        text("订阅追更 · 媒体库浏览")
                            .text_size(px(13.0))
                            .text_color(rgb(MUTED)),
                    ),
            )
            .child(
                view()
                    .gap(px(12.0))
                    .rounded(px(24.0))
                    .border_1()
                    .border_color(rgba(0xffffffe8))
                    .bg(rgba(0xffffffd9))
                    .backdrop_blur(px(16.0))
                    .backdrop_saturate(1.4)
                    .shadow_md()
                    .px(px(18.0))
                    .py(px(22.0))
                    .child(
                        login_button("微信一键登录", true, s.login_busy, move || {
                            do_login(s, LoginMode::Wechat)
                        }),
                    )
                    .child(when(
                        move || !s.login_error.get().trim().is_empty(),
                        move || {
                            text(move || s.login_error.get())
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .text_color(rgb(DANGER))
                        },
                    ))
                    .child(when(move || s.login_busy.get(), move || {
                        text("正在验证身份…")
                            .text_sm()
                            .text_center()
                            .text_color(rgb(MUTED))
                    }))
                    .child(when(
                        move || !s.show_bind_code.get(),
                        move || {
                            view().items_center().pt(px(2.0)).child(text_link(
                                "使用绑定码登录",
                                move || s.show_bind_code.set(true),
                            ))
                        },
                    ))
                    .child(when(
                        move || s.show_bind_code.get(),
                        move || {
                            view()
                                .gap(px(12.0))
                                .pt(px(4.0))
                                .child(view().h(px(1.0)).w_full().bg(rgba(0x0f172a12)))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            text("使用绑定码登录")
                                                .text_size(px(15.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(TEXT)),
                                        )
                                        .child(text_link("收起", move || {
                                            s.show_bind_code.set(false);
                                        })),
                                )
                                .child(
                                    text("首次使用请在公众号发送「绑定」，输入 6 位绑定码关联当前微信，之后可直接一键登录。")
                                        .text_size(px(12.0))
                                        .line_height(px(18.0))
                                        .text_color(rgb(MUTED)),
                                )
                                .child(
                                    glass_input_surface(
                                        input()
                                            .value(s.login_code)
                                            .on_change(move |text: &str| {
                                                let digits: String = text
                                                    .chars()
                                                    .filter(|ch| ch.is_ascii_digit())
                                                    .take(6)
                                                    .collect();
                                                s.login_code.set(digits);
                                            })
                                            .placeholder("输入 6 位绑定码")
                                            .max_length(6u32)
                                            .placeholder_color(rgb(SUBTLE))
                                            .caret_color(rgb(ACCENT_DARK))
                                            .text_color(rgb(TEXT))
                                            .text_size(px(20.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .w_full()
                                            .h(px(50.0))
                                            .px(px(18.0))
                                            .text_center(),
                                    ),
                                )
                                .child(login_button(
                                    "绑定微信并登录",
                                    false,
                                    s.login_busy,
                                    move || do_login(s, LoginMode::Link),
                                ))
                                .child(
                                    view().items_center().child(text_link(
                                        "仅用绑定码登录",
                                        move || do_login(s, LoginMode::CodeOnly),
                                    )),
                                )
                        },
                    )),
            )
            .child(
                view().items_center().child(
                    text("支持公众号白名单，或在公众号发送「/emby」注册后登录")
                        .text_size(px(11.0))
                        .line_height(px(17.0))
                        .text_color(rgb(SUBTLE))
                        .text_center(),
                ),
            ),
    )
}

fn keep_alive_tab<E: IntoElement + 'static>(
    s: State,
    tab: Tab,
    initial: bool,
    build: impl Fn() -> E + 'static,
) -> impl IntoElement {
    let mounted = Rc::new(Cell::new(initial));
    view()
        .absolute()
        .inset(px(0.0))
        .style_when(move || s.tab.get() != tab, |st| st.invisible())
        .child(when(
            move || {
                if mounted.get() {
                    return true;
                }
                if s.tab.get() == tab {
                    mounted.set(true);
                    return true;
                }
                false
            },
            build,
        ))
}

fn main_screen(s: State) -> impl IntoElement {
    // 请求属于登录后的页面，不随登录表单卸载而取消。
    load_home_all(s, false);
    load_subscriptions(s);
    load_subscription_history(s);
    view()
        .relative()
        .flex_1()
        .overflow_hidden()
        .child(keep_alive_tab(s, Tab::Home, true, move || home_screen(s)))
        .child(keep_alive_tab(s, Tab::Subscriptions, false, move || {
            subscriptions_screen(s)
        }))
        .child(keep_alive_tab(s, Tab::Emby, false, move || emby_screen(s)))
        .child(keep_alive_tab(s, Tab::Profile, false, move || {
            profile_screen(s)
        }))
        .child(
            // 在分类列表页进入详情页时保持列表挂载，返回时完整保留滚动位置。
            view()
                .absolute()
                .inset(px(0.0))
                .style_when(
                    move || s.tab.get() != Tab::CategoryMore,
                    |st| st.invisible(),
                )
                .child(when(
                    move || {
                        s.tab.get() == Tab::CategoryMore
                            || s.nav_stack.get().contains(&Tab::CategoryMore)
                    },
                    move || category_more_screen(s),
                )),
        )
        .child(
            // 在搜索页进入详情页时保持搜索结果与滚动位置。
            view()
                .absolute()
                .inset(px(0.0))
                .style_when(move || s.tab.get() != Tab::Search, |st| st.invisible())
                .child(when(
                    move || {
                        s.tab.get() == Tab::Search
                            || s.nav_stack.get().contains(&Tab::Search)
                    },
                    move || search_screen(s),
                )),
        )
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .style_when(move || s.tab.get() != Tab::Detail, |st| st.invisible())
                .child(when(
                    move || s.tab.get() == Tab::Detail,
                    move || detail_screen(s),
                )),
        )
        .child(bottom_nav(s))
}

fn bottom_nav(s: State) -> impl IntoElement {
    let is_dark = move || s.tab.get() == Tab::Detail;
    view()
        .absolute()
        .left(px(16.0))
        .right(px(16.0))
        .bottom(px(16.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(move || {
            if is_dark() {
                rgba(0xffffff26)
            } else {
                rgba(0x0f172a14)
            }
        })
        .bg(move || {
            if is_dark() {
                rgba(0x161b26d4)
            } else {
                rgba(0xffffffd6)
            }
        })
        .backdrop_blur(px(14.0))
        .backdrop_saturate(1.5)
        .shadow_md()
        .p(px(5.0))
        .child(
            view()
                .relative()
                .w_full()
                .flex_row()
                .child(
                    view()
                        .absolute()
                        .top(px(0.0))
                        .bottom(px(0.0))
                        .left(px(0.0))
                        .w(relative(0.25))
                        .rounded(px(999.0))
                        .border_1()
                        .border_color(move || {
                            if is_dark() {
                                rgba(0xffffff30)
                            } else {
                                rgba(0x10b98132)
                            }
                        })
                        .bg(move || {
                            if is_dark() {
                                rgba(0xffffff22)
                            } else {
                                rgba(0x10b9811f)
                            }
                        })
                        .shadow_xs()
                        .translate_x(move || {
                            let idx = match active_main_tab(s) {
                                Tab::Home => 0.0_f32,
                                Tab::Subscriptions => 1.0_f32,
                                Tab::Emby => 2.0_f32,
                                Tab::Profile => 3.0_f32,
                                _ => 0.0_f32,
                            };
                            relative(idx)
                        })
                        .transition_transform()
                        .duration(260.0)
                        .ease_out(),
                )
                .child(nav_item(
                    s,
                    "首页",
                    "asset:/icons/home-active.png",
                    "asset:/icons/home-line.png",
                    move || active_main_tab(s) == Tab::Home,
                    || false,
                    move || {
                        switch_main_tab(s, Tab::Home);
                        if !s.home_loaded.get() {
                            load_home_all(s, false);
                        }
                    },
                ))
                .child(nav_item(
                    s,
                    "订阅",
                    "asset:/icons/bookmark-active.png",
                    "asset:/icons/bookmark-line.png",
                    move || active_main_tab(s) == Tab::Subscriptions,
                    move || s.subs_history_unseen.get() > 0,
                    move || {
                        switch_main_tab(s, Tab::Subscriptions);
                        if s.subs_tab.get() == "completed" {
                            mark_subs_history_seen(s);
                        }
                    },
                ))
                .child(nav_item(
                    s,
                    "媒体库",
                    "asset:/icons/film-active.png",
                    "asset:/icons/film-line.png",
                    move || active_main_tab(s) == Tab::Emby,
                    || false,
                    move || {
                        switch_main_tab(s, Tab::Emby);
                        if !s.emby_loaded.get() {
                            load_emby_initial(s);
                        }
                    },
                ))
                .child(nav_item(
                    s,
                    "我的",
                    "asset:/icons/user-active.png",
                    "asset:/icons/user-line.png",
                    move || active_main_tab(s) == Tab::Profile,
                    || false,
                    move || switch_main_tab(s, Tab::Profile),
                )),
        )
}

fn nav_item(
    s: State,
    label: &'static str,
    active_icon: &'static str,
    inactive_icon: &'static str,
    active: impl Fn() -> bool + Clone + 'static,
    show_dot: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active_on = active.clone();
    let active_off = active.clone();
    view()
        .relative()
        .flex_1()
        .items_center()
        .gap(px(2.0))
        .py(px(6.0))
        .rounded(px(999.0))
        .on_press(on_press)
        .child(
            view()
                .relative()
                .w(px(21.0))
                .h(px(21.0))
                .child(
                    view()
                        .absolute()
                        .inset(px(0.0))
                        .items_center()
                        .justify_center()
                        .style_when(move || !active_on(), |st| st.invisible())
                        .child(icon_img(active_icon, 20.0)),
                )
                .child(
                    view()
                        .absolute()
                        .inset(px(0.0))
                        .items_center()
                        .justify_center()
                        .style_when(move || active_off(), |st| st.invisible())
                        .child(icon_img(inactive_icon, 20.0)),
                )
                .child(when(
                    show_dot,
                    move || {
                        view()
                            .absolute()
                            .top(px(-2.0))
                            .right(px(-3.0))
                            .w(px(7.0))
                            .h(px(7.0))
                            .rounded(px(999.0))
                            .bg(rgb(0xef4444))
                    },
                )),
        )
        .child(
            text(label)
                .text_size(px(10.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active() {
                        if s.tab.get() == Tab::Detail {
                            rgb(0x6ee7b7)
                        } else {
                            rgb(ACCENT_DARK)
                        }
                    } else if s.tab.get() == Tab::Detail {
                        rgba(0xffffffa6)
                    } else {
                        rgb(MUTED)
                    }
                }),
        )
}

// ---------- Home screen (TV Calendar + Horizontal Category Rails) ----------

fn trending_category_label(category: &str) -> &'static str {
    match category {
        "movie" => "热门电影",
        "tv" => "热门剧集",
        "showing" => "正在热映",
        _ => "流行趋势",
    }
}

fn is_media_subscribed(s: State, media_id: &str, title: &str) -> bool {
    let subs = s.subs.get();
    let is_mine_scope = s.subs_scope.get() != "all";
    let cand_id = media_id.trim();
    let cand_title = title.trim();
    subs.iter().any(|sub| {
        if !is_mine_scope && !sub.my_subscribed {
            return false;
        }
        if !cand_id.is_empty() {
            if let Some(sub_id) = sub.media_id.as_deref() {
                if sub_id.trim() == cand_id {
                    return true;
                }
            }
        }
        !cand_title.is_empty() && sub.name.trim() == cand_title
    })
}

fn is_candidate_subscribed(s: State, candidate: &Candidate) -> bool {
    candidate.my_subscribed || is_media_subscribed(s, &candidate.media_id, &candidate.title)
}

fn candidate_key(item: &Candidate) -> String {
    format!(
        "{}|{}|{}|{}|{:?}",
        item.media_source, item.media_id, item.title, item.year, item.poster
    )
}

fn rail_poster_card(s: State, candidate: Candidate) -> impl IntoElement {
    let score = vote_short(candidate.vote);
    let subtitle = if !candidate.episode_label.trim().is_empty() {
        if !candidate.year.trim().is_empty() {
            format!("{} · {}", candidate.episode_label.trim(), candidate.year.trim())
        } else {
            candidate.episode_label.trim().to_string()
        }
    } else if !candidate.year.trim().is_empty() {
        candidate.year.clone()
    } else if !candidate.release_date.trim().is_empty() {
        candidate.release_date.chars().take(10).collect()
    } else {
        localize_media_type(&candidate.media_type)
    };
    let cand_for_press = candidate.clone();
    let cand_for_sub = candidate.clone();

    let mut poster = view()
        .relative()
        .w(px(108.0))
        .h(px(162.0))
        .rounded(px(10.0))
        .overflow_hidden()
        .bg(rgb(0xe5e7eb))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(candidate.poster.as_deref()) {
        poster = poster.child(
            image(url)
                .w(px(108.0))
                .h(px(162.0))
                .object_fit(ResizeMode::Cover),
        );
    } else {
        poster = poster.child(
            text(candidate.title.clone())
                .number_of_lines(3u32)
                .px(px(8.0))
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_center()
                .text_color(rgb(MUTED)),
        );
    }
    poster = poster.child(when(
        move || is_candidate_subscribed(s, &cand_for_sub),
        move || {
            view()
                .absolute()
                .top(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgb(ACCENT))
                .child(
                    text("已订")
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                )
        },
    ));
    if !candidate.episode_label.trim().is_empty() {
        poster = poster.child(
            view()
                .absolute()
                .bottom(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgba(0x0f172acc))
                .child(
                    text(candidate.episode_label.trim().to_string())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x6ee7b7)),
                ),
        );
    }
    if !score.is_empty() {
        poster = poster.child(poster_score_badge(score));
    }

    view()
        .w(px(108.0))
        .flex_shrink_0()
        .gap(px(5.0))
        .active(|style| style.opacity(0.82))
        .on_press(move || open_candidate_detail(s, cand_for_press.clone()))
        .child(poster)
        .child(
            view()
                .gap(px(2.0))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(1u32)
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT)),
                )
                .child(
                    text(subtitle)
                        .number_of_lines(1u32)
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .text_color(rgb(MUTED)),
                ),
        )
}

fn calendar_effective_days(s: State) -> Vec<CalendarDay> {
    let monthly = s.calendar_month_days.get();
    if !monthly.is_empty() {
        monthly
    } else {
        s.calendar_days.get()
    }
}

fn calendar_selected_day(s: State) -> Option<CalendarDay> {
    let days = calendar_effective_days(s);
    if days.is_empty() {
        return None;
    }
    let selected_date = s.calendar_selected_date.get();
    if !selected_date.is_empty() {
        if let Some(found) = days.iter().find(|d| d.date == selected_date) {
            return Some(found.clone());
        }
    }
    let wd = s.calendar_weekday.get();
    days.iter()
        .find(|d| d.is_today)
        .or_else(|| days.iter().find(|d| d.weekday == wd))
        .or_else(|| days.first())
        .cloned()
}

fn calendar_day_short_date(day: &CalendarDay) -> String {
    if let Some((m, d)) = parse_md(&day.date).or_else(|| parse_md(&day.short_date)) {
        return format!("{m}月{d}日");
    }
    if day.day_num > 0 {
        return format!("{}日", day.day_num);
    }
    day.label.clone()
}

#[derive(Clone, Debug, PartialEq)]
enum CalendarGridCell {
    Current(CalendarDay),
    Adjacent {
        month: String,
        date: String,
        day_num: i64,
    },
}

fn build_month_weeks_with_adjacent(
    monthly: Vec<CalendarDay>,
    first_weekday: i64,
    month_ym: &str,
) -> Vec<Vec<CalendarGridCell>> {
    if monthly.is_empty() {
        return Vec::new();
    }
    let lead = (first_weekday.clamp(1, 7) - 1) as usize;
    let cur_ym = if !month_ym.trim().is_empty() {
        Some(month_ym.trim().to_string())
    } else {
        monthly
            .first()
            .and_then(|d| parse_ymd(&d.date))
            .map(|(y, m, _)| format!("{y:04}-{m:02}"))
    };
    let prev_info = cur_ym
        .as_deref()
        .and_then(|ym| shift_month_str(ym, -1))
        .and_then(|prev_ym| {
            let mut parts = prev_ym.split('-');
            let py = parts.next()?.parse::<i64>().ok()?;
            let pm = parts.next()?.parse::<i64>().ok()?;
            Some((prev_ym, py, pm, days_in_month_calc(py, pm)))
        });
    let next_info = cur_ym
        .as_deref()
        .and_then(|ym| shift_month_str(ym, 1))
        .and_then(|next_ym| {
            let mut parts = next_ym.split('-');
            let ny = parts.next()?.parse::<i64>().ok()?;
            let nm = parts.next()?.parse::<i64>().ok()?;
            Some((next_ym, ny, nm))
        });

    let mut cells: Vec<CalendarGridCell> = Vec::with_capacity(lead + monthly.len() + 6);
    if lead > 0 {
        if let Some((prev_ym, py, pm, prev_total)) = prev_info {
            let start = prev_total - (lead as i64) + 1;
            for d in start..=prev_total {
                cells.push(CalendarGridCell::Adjacent {
                    month: prev_ym.clone(),
                    date: format!("{py:04}-{pm:02}-{d:02}"),
                    day_num: d,
                });
            }
        }
    }
    for d in monthly {
        cells.push(CalendarGridCell::Current(d));
    }
    let mut next_d = 1_i64;
    while cells.len() % 7 != 0 {
        if let Some((ref next_ym, ny, nm)) = next_info {
            cells.push(CalendarGridCell::Adjacent {
                month: next_ym.clone(),
                date: format!("{ny:04}-{nm:02}-{next_d:02}"),
                day_num: next_d,
            });
        } else {
            cells.push(CalendarGridCell::Adjacent {
                month: String::new(),
                date: String::new(),
                day_num: next_d,
            });
        }
        next_d += 1;
    }
    cells.chunks(7).map(|chunk| chunk.to_vec()).collect()
}

fn calendar_month_weeks(s: State) -> Vec<Vec<CalendarGridCell>> {
    let monthly = s.calendar_month_days.get();
    if monthly.is_empty() {
        let weekly = s.calendar_days.get();
        if weekly.is_empty() {
            return Vec::new();
        }
        return vec![weekly.into_iter().map(CalendarGridCell::Current).collect()];
    }
    build_month_weeks_with_adjacent(monthly, s.calendar_first_weekday.get(), &s.calendar_month.get())
}

fn build_timeline_columns(
    anchor_month: &str,
    current_days: Vec<CalendarDay>,
    month_cache: &[(String, Vec<CalendarDay>)],
    timeline_full: bool,
) -> (Vec<CalendarDay>, bool) {
    if current_days.is_empty() {
        return (Vec::new(), false);
    }
    let (mut result, has_earlier) = if let Some(today) = current_days.iter().find(|d| d.is_today) {
        let week_start = (today.day_num - (today.weekday.clamp(1, 7) - 1)).max(1);
        let earlier = current_days.iter().any(|d| d.day_num < week_start);
        if earlier && !timeline_full {
            let trimmed: Vec<CalendarDay> = current_days
                .into_iter()
                .filter(|d| d.day_num >= week_start)
                .collect();
            (trimmed, true)
        } else {
            (current_days, earlier)
        }
    } else {
        (current_days, false)
    };

    if anchor_month.trim().len() == 7 {
        let mut cursor = anchor_month.trim().to_string();
        while let Some(next_ym) = shift_month_str(&cursor, 1) {
            let Some((_, next_days)) = month_cache
                .iter()
                .find(|(m, days)| m == &next_ym && !days.is_empty())
            else {
                break;
            };
            for day in next_days {
                if !result.iter().any(|existing| existing.date == day.date) {
                    result.push(day.clone());
                }
            }
            cursor = next_ym;
        }
    }

    (result, has_earlier)
}

fn calendar_timeline_columns(s: State) -> (Vec<CalendarDay>, bool) {
    let days = calendar_effective_days(s);
    let anchor_month = s.calendar_month.get();
    let cache = s.calendar_month_cache.get();
    build_timeline_columns(&anchor_month, days, &cache, s.calendar_timeline_full.get())
}

fn calendar_cell_view(s: State, cell_data: CalendarGridCell) -> impl IntoElement {
    let day = match cell_data {
        CalendarGridCell::Current(d) => d,
        CalendarGridCell::Adjacent {
            month,
            date,
            day_num,
        } => {
            let target_month = month.clone();
            let target_date = date.clone();
            return view()
                .flex_1()
                .min_w(px(0.0))
                .h(px(64.0))
                .p(px(3.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(rgba(0x0f172a08))
                .bg(rgba(0xf8fafc66))
                .active(|style| style.opacity(0.72))
                .on_press(move || {
                    if !target_month.is_empty() {
                        load_home_calendar_month_with_date(
                            s,
                            Some(target_month.clone()),
                            if target_date.is_empty() {
                                None
                            } else {
                                Some(target_date.clone())
                            },
                            false,
                        );
                    }
                })
                .child(
                    view().px(px(2.0)).child(
                        text(day_num.to_string())
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xcbd5e1)),
                    ),
                );
        }
    };
    let day_date = day.date.clone();
    let day_wd = day.weekday;
    let day_num_text = if day.day_num > 0 {
        day.day_num.to_string()
    } else {
        String::from("-")
    };
    let is_today = day.is_today;
    let total_items = day.items.len();
    let first_item = day.items.first().cloned();
    let second_item = if total_items == 2 {
        day.items.get(1).cloned()
    } else {
        None
    };
    let overflow_count = total_items.saturating_sub(1);
    let has_sub = day
        .items
        .iter()
        .any(|it| is_candidate_subscribed(s, it));

    let date_for_border = day_date.clone();
    let date_for_bg = day_date.clone();
    let date_for_press = day_date.clone();
    let date_for_num = day_date.clone();
    let date_for_dot = day_date.clone();

    let mut cell = view()
        .flex_1()
        .min_w(px(0.0))
        .h(px(64.0))
        .p(px(3.0))
        .gap(px(2.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(move || {
            if s.calendar_selected_date.get() == date_for_border {
                rgb(0x059669)
            } else if is_today {
                rgba(0x10b98166)
            } else if total_items > 0 {
                rgba(0x0f172a14)
            } else {
                rgba(0x0f172a08)
            }
        })
        .bg(move || {
            if s.calendar_selected_date.get() == date_for_bg {
                rgb(0x059669)
            } else if is_today {
                rgba(0x10b98118)
            } else if total_items > 0 {
                rgba(0xffffffd8)
            } else {
                rgba(0xf8fafca8)
            }
        })
        .active(|style| style.opacity(0.8))
        .on_press(move || {
            s.calendar_selected_date.set(date_for_press.clone());
            s.calendar_weekday.set(day_wd);
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(2.0))
                .child(
                    text(day_num_text)
                        .text_size(px(11.0))
                        .line_height(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || {
                            if s.calendar_selected_date.get() == date_for_num {
                                rgb(0xffffff)
                            } else if is_today {
                                rgb(ACCENT_DARK)
                            } else if total_items > 0 {
                                rgb(TEXT)
                            } else {
                                rgb(SUBTLE)
                            }
                        }),
                )
                .child(when(
                    move || has_sub,
                    move || {
                        let date_dot_inner = date_for_dot.clone();
                        view()
                            .w(px(5.0))
                            .h(px(5.0))
                            .rounded(px(3.0))
                            .bg(move || {
                                if s.calendar_selected_date.get() == date_dot_inner {
                                    rgb(0xa7f3d0)
                                } else {
                                    rgb(ACCENT)
                                }
                            })
                    },
                )),
        );

    if let Some(item1) = first_item {
        let sub1 = is_candidate_subscribed(s, &item1);
        let d1_bg = day_date.clone();
        let d1_tx = day_date.clone();
        cell = cell.child(
            view()
                .w_full()
                .px(px(3.0))
                .py(px(1.5))
                .rounded(px(4.0))
                .bg(move || {
                    if s.calendar_selected_date.get() == d1_bg {
                        rgba(0xffffff28)
                    } else if sub1 {
                        rgba(0x10b98126)
                    } else {
                        rgba(0x0f172a0e)
                    }
                })
                .child(
                    text(item1.title)
                        .number_of_lines(1u32)
                        .text_size(px(9.0))
                        .line_height(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if s.calendar_selected_date.get() == d1_tx {
                                rgb(0xffffff)
                            } else if sub1 {
                                rgb(ACCENT_DARK)
                            } else {
                                rgb(0x334155)
                            }
                        }),
                ),
        );
    }

    if let Some(item2) = second_item {
        let sub2 = is_candidate_subscribed(s, &item2);
        let d2_bg = day_date.clone();
        let d2_tx = day_date.clone();
        cell = cell.child(
            view()
                .w_full()
                .px(px(3.0))
                .py(px(1.5))
                .rounded(px(4.0))
                .bg(move || {
                    if s.calendar_selected_date.get() == d2_bg {
                        rgba(0xffffff22)
                    } else if sub2 {
                        rgba(0x10b98122)
                    } else {
                        rgba(0x0f172a0c)
                    }
                })
                .child(
                    text(item2.title)
                        .number_of_lines(1u32)
                        .text_size(px(9.0))
                        .line_height(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if s.calendar_selected_date.get() == d2_tx {
                                rgb(0xffffff)
                            } else if sub2 {
                                rgb(ACCENT_DARK)
                            } else {
                                rgb(0x475569)
                            }
                        }),
                ),
        );
    } else if total_items > 2 {
        let d_more_tx = day_date.clone();
        cell = cell.child(
            view().px(px(2.0)).child(
                text(format!("+{overflow_count}部"))
                    .number_of_lines(1u32)
                    .text_size(px(9.0))
                    .line_height(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        if s.calendar_selected_date.get() == d_more_tx {
                            rgb(0xd1fae5)
                        } else {
                            rgb(ACCENT_DARK)
                        }
                    }),
            ),
        );
    }

    cell
}

fn timeline_item_row(s: State, candidate: Candidate) -> impl IntoElement {
    let score = vote_short(candidate.vote);
    let ep = candidate.episode_label.trim().to_string();
    let kind_label = if !ep.is_empty() {
        ep
    } else {
        localize_media_type(&candidate.media_type)
    };
    let is_ep = !candidate.episode_label.trim().is_empty();
    let cand_press = candidate.clone();
    let cand_sub = candidate.clone();

    let mut thumb = view()
        .w(px(36.0))
        .h(px(50.0))
        .flex_shrink_0()
        .rounded(px(7.0))
        .overflow_hidden()
        .bg(rgb(0xe5e7eb))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(candidate.poster.as_deref()) {
        thumb = thumb.child(
            image(url)
                .w(px(36.0))
                .h(px(50.0))
                .object_fit(ResizeMode::Cover),
        );
    } else {
        thumb = thumb.child(
            text(candidate.title.chars().take(2).collect::<String>())
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(MUTED)),
        );
    }

    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .p(px(6.0))
        .rounded(px(10.0))
        .bg(rgba(0xffffffe6))
        .border_1()
        .border_color(rgba(0x0f172a0e))
        .active(|style| style.opacity(0.78))
        .on_press(move || open_candidate_detail(s, cand_press.clone()))
        .child(thumb)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(2u32)
                        .text_size(px(12.0))
                        .line_height(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT)),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            view()
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(if is_ep {
                                    rgba(0x10b98120)
                                } else {
                                    rgba(0x0f172a0d)
                                })
                                .child(
                                    text(kind_label)
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if is_ep {
                                            rgb(ACCENT_DARK)
                                        } else {
                                            rgb(MUTED)
                                        }),
                                ),
                        )
                        .child(when(
                            move || !score.is_empty(),
                            move || {
                                text(format!("★{}", vote_short(candidate.vote)))
                                    .text_size(px(9.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(AMBER))
                            },
                        ))
                        .child(when(
                            move || is_candidate_subscribed(s, &cand_sub),
                            move || {
                                view()
                                    .px(px(4.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(ACCENT))
                                    .child(
                                        text("已订")
                                            .text_size(px(9.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xffffff)),
                                    )
                            },
                        )),
                ),
        )
}

const TIMELINE_COLUMN_WIDTH: f32 = 164.0;
const TIMELINE_COLUMN_GAP: f32 = 10.0;
const TIMELINE_COLUMN_HEIGHT: f32 = 368.0;
const TIMELINE_EDGE_CARD_WIDTH: f32 = 58.0;

fn calendar_timeline_column(s: State, day: CalendarDay) -> impl IntoElement {
    let short_date = calendar_day_short_date(&day);
    let wd_label = if !day.label.trim().is_empty() {
        day.label.clone()
    } else {
        day.short_label.clone()
    };
    let is_today = day.is_today;
    let day_ym: String = day.date.chars().take(7).collect();
    let is_cross_month_start =
        day.day_num == 1 && !day_ym.is_empty() && day_ym != s.calendar_month.get();
    let cross_month_tag = if is_cross_month_start {
        month_short_cn(&day_ym)
    } else {
        String::new()
    };
    let total = day.items.len();
    let visible_items: Vec<Candidate> = day.items.iter().take(4).cloned().collect();
    let overflow = total.saturating_sub(visible_items.len());
    let day_date_for_more = day.date.clone();
    let day_wd_for_more = day.weekday;

    let mut col = view()
        .w(px(TIMELINE_COLUMN_WIDTH))
        .h(px(TIMELINE_COLUMN_HEIGHT))
        .flex_shrink_0()
        .p(px(10.0))
        .gap(px(7.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(if is_today {
            rgba(0x10b98166)
        } else if is_cross_month_start {
            rgba(0x10b98144)
        } else {
            rgba(0x0f172a14)
        })
        .bg(if is_today {
            rgba(0xecfdf5ee)
        } else {
            rgba(0xffffffdc)
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .pb(px(4.0))
                .border_b_1()
                .border_color(if is_today || is_cross_month_start {
                    rgba(0x10b98133)
                } else {
                    rgba(0x0f172a10)
                })
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            text(short_date)
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_today || is_cross_month_start {
                                    rgb(ACCENT_DARK)
                                } else {
                                    rgb(TEXT)
                                }),
                        )
                        .child(
                            text(wd_label)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_today {
                                    rgb(ACCENT_DARK)
                                } else {
                                    rgb(MUTED)
                                }),
                        )
                        .child(when(
                            move || is_today,
                            move || {
                                view()
                                    .px(px(5.0))
                                    .py(px(1.5))
                                    .rounded(px(6.0))
                                    .bg(rgb(ACCENT))
                                    .child(
                                        text("今天")
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0xffffff)),
                                    )
                            },
                        ))
                        .child(when(
                            move || !is_today && is_cross_month_start,
                            move || {
                                view()
                                    .px(px(5.0))
                                    .py(px(1.5))
                                    .rounded(px(6.0))
                                    .bg(rgba(0x10b9811c))
                                    .child(
                                        text(cross_month_tag.clone())
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(ACCENT_DARK)),
                                    )
                            },
                        )),
                )
                .child(when(
                    move || total > 0,
                    move || {
                        text(format!("{total}部"))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_today {
                                rgb(ACCENT_DARK)
                            } else {
                                rgb(MUTED)
                            })
                    },
                )),
        );

    if visible_items.is_empty() {
        col = col.child(
            view().flex_1().items_center().justify_center().child(
                text("当天无更新")
                    .text_size(px(12.0))
                    .text_color(rgb(SUBTLE)),
            ),
        );
    } else {
        let mut body = view().flex_1().gap(px(7.0));
        for item in visible_items {
            body = body.child(timeline_item_row(s, item));
        }
        col = col.child(body);
    }

    if overflow > 0 {
        col = col.child(
            view()
                .w_full()
                .py(px(5.0))
                .rounded(px(8.0))
                .bg(rgba(0x10b98118))
                .items_center()
                .active(|style| style.opacity(0.75))
                .on_press(move || {
                    let target_ym: String = day_date_for_more.chars().take(7).collect();
                    if !target_ym.is_empty() && target_ym != s.calendar_month.get() {
                        load_home_calendar_month_with_date(
                            s,
                            Some(target_ym),
                            Some(day_date_for_more.clone()),
                            false,
                        );
                    } else {
                        s.calendar_selected_date.set(day_date_for_more.clone());
                        s.calendar_weekday.set(day_wd_for_more);
                    }
                    set_calendar_mode(s, "calendar");
                })
                .child(
                    text(format!("查看全部 {total} 部 →"))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ACCENT_DARK)),
                ),
        );
    }

    col
}

fn calendar_displayed_month(s: State) -> String {
    if s.calendar_mode.get() == "timeline" {
        let vis = s.calendar_timeline_visible_month.get();
        if vis.trim().len() == 7 {
            return vis;
        }
    }
    s.calendar_month.get()
}

fn home_calendar_section(s: State) -> impl IntoElement {
    view().child(when(
        move || !calendar_effective_days(s).is_empty(),
        move || {
            view()
                .pb(px(18.0))
                .gap(px(10.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .child(
                            text("放送日历")
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .p(px(2.5))
                                .rounded(px(999.0))
                                .bg(rgba(0x0f172a0f))
                                .child(
                                    view()
                                        .px(px(11.0))
                                        .py(px(4.0))
                                        .rounded(px(999.0))
                                        .bg(move || {
                                            if s.calendar_mode.get() != "timeline" {
                                                rgb(0xffffff)
                                            } else {
                                                rgba(0x00000000)
                                            }
                                        })
                                        .on_press(move || set_calendar_mode(s, "calendar"))
                                        .child(
                                            text("月历")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || {
                                                    if s.calendar_mode.get() != "timeline" {
                                                        rgb(ACCENT_DARK)
                                                    } else {
                                                        rgb(MUTED)
                                                    }
                                                }),
                                        ),
                                )
                                .child(
                                    view()
                                        .px(px(11.0))
                                        .py(px(4.0))
                                        .rounded(px(999.0))
                                        .bg(move || {
                                            if s.calendar_mode.get() == "timeline" {
                                                rgb(0xffffff)
                                            } else {
                                                rgba(0x00000000)
                                            }
                                        })
                                        .on_press(move || set_calendar_mode(s, "timeline"))
                                        .child(
                                            text("时间轴")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || {
                                                    if s.calendar_mode.get() == "timeline" {
                                                        rgb(ACCENT_DARK)
                                                    } else {
                                                        rgb(MUTED)
                                                    }
                                                }),
                                        ),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(when(
                                    move || !s.calendar_month.get().is_empty(),
                                    move || {
                                        view()
                                            .w(px(28.0))
                                            .h(px(26.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0xffffffd8))
                                            .border_1()
                                            .border_color(rgba(0x0f172a14))
                                            .items_center()
                                            .justify_center()
                                            .active(|style| style.opacity(0.7))
                                            .on_press(move || {
                                                let base = calendar_displayed_month(s);
                                                if let Some(prev) = shift_month_str(&base, -1) {
                                                    load_home_calendar_month(s, Some(prev), false);
                                                }
                                            })
                                            .child(
                                                text("‹")
                                                    .text_size(px(16.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT)),
                                            )
                                    },
                                ))
                                .child(
                                    text(move || {
                                        let disp = calendar_displayed_month(s);
                                        let label = if !disp.is_empty()
                                            && disp != s.calendar_month.get()
                                        {
                                            format_month_label(&disp)
                                        } else {
                                            s.calendar_month_label.get()
                                        };
                                        if s.calendar_loading.get() && !label.is_empty() {
                                            format!("{label} · 同步中")
                                        } else if !label.is_empty() {
                                            label
                                        } else {
                                            String::from("本周排期")
                                        }
                                    })
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT)),
                                )
                                .child(when(
                                    move || !s.calendar_month.get().is_empty(),
                                    move || {
                                        view()
                                            .w(px(28.0))
                                            .h(px(26.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0xffffffd8))
                                            .border_1()
                                            .border_color(rgba(0x0f172a14))
                                            .items_center()
                                            .justify_center()
                                            .active(|style| style.opacity(0.7))
                                            .on_press(move || {
                                                let base = calendar_displayed_month(s);
                                                if let Some(next) = shift_month_str(&base, 1) {
                                                    load_home_calendar_month(s, Some(next), false);
                                                }
                                            })
                                            .child(
                                                text("›")
                                                    .text_size(px(16.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT)),
                                            )
                                    },
                                )),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(when(
                                    move || {
                                        let today = s.calendar_today_date.get();
                                        let disp_month = calendar_displayed_month(s);
                                        let sel = s.calendar_selected_date.get();
                                        !today.is_empty()
                                            && ((!disp_month.is_empty()
                                                && !today.starts_with(&disp_month))
                                                || (!sel.is_empty() && sel != today))
                                    },
                                    move || {
                                        view()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x10b9811e))
                                            .active(|style| style.opacity(0.75))
                                            .on_press(move || {
                                                let today = s.calendar_today_date.get();
                                                let cur_month = s.calendar_month.get();
                                                s.calendar_timeline_visible_month.set(String::new());
                                                if !today.is_empty()
                                                    && !cur_month.is_empty()
                                                    && !today.starts_with(&cur_month)
                                                {
                                                    let today_ym: String =
                                                        today.chars().take(7).collect();
                                                    load_home_calendar_month(
                                                        s,
                                                        Some(today_ym),
                                                        false,
                                                    );
                                                } else if !today.is_empty() {
                                                    s.calendar_selected_date.set(today);
                                                }
                                            })
                                            .child(
                                                text("今天")
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(ACCENT_DARK)),
                                            )
                                    },
                                ))
                                .child(when(
                                    move || {
                                        s.calendar_mode.get() == "timeline"
                                            && calendar_timeline_columns(s).1
                                    },
                                    move || {
                                        view()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded(px(999.0))
                                            .bg(rgba(0x0f172a0e))
                                            .active(|style| style.opacity(0.75))
                                            .on_press(move || {
                                                s.calendar_timeline_full
                                                    .set(!s.calendar_timeline_full.get());
                                            })
                                            .child(
                                                text(move || {
                                                    if s.calendar_timeline_full.get() {
                                                        "本周起"
                                                    } else {
                                                        "看全月"
                                                    }
                                                })
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(MUTED)),
                                            )
                                    },
                                ))
                        ),
                )
                .child(when(
                    move || s.calendar_mode.get() != "timeline",
                    move || {
                        view()
                            .gap(px(10.0))
                            .child(
                                glass_surface(
                                    view()
                                        .mx(px(14.0))
                                        .p(px(8.0))
                                        .gap(px(4.0))
                                        .rounded(px(18.0)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .gap(px(3.0))
                                        .pb(px(2.0))
                                        .children(
                                            ["一", "二", "三", "四", "五", "六", "日"]
                                                .into_iter()
                                                .map(|label| {
                                                    view()
                                                        .flex_1()
                                                        .min_w(px(0.0))
                                                        .items_center()
                                                        .child(
                                                            text(label)
                                                                .text_size(px(11.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(MUTED)),
                                                        )
                                                }),
                                        ),
                                )
                                .child(each(
                                    move || {
                                        calendar_month_weeks(s)
                                            .into_iter()
                                            .enumerate()
                                            .collect::<Vec<_>>()
                                    },
                                    |(idx, week)| {
                                        let mut sig = format!("cal-wk-{idx}");
                                        for cell in week {
                                            match cell {
                                                CalendarGridCell::Current(d) => {
                                                    sig.push('|');
                                                    sig.push_str(&d.date);
                                                    if let Some(first) = d.items.first() {
                                                        sig.push(':');
                                                        sig.push_str(&first.title);
                                                    }
                                                }
                                                CalendarGridCell::Adjacent { date, .. } => {
                                                    sig.push('|');
                                                    sig.push_str(date);
                                                }
                                            }
                                        }
                                        sig
                                    },
                                    move |row, _| {
                                        let (_, week) = row.get();
                                        view()
                                            .flex_row()
                                            .gap(px(3.0))
                                            .children(
                                                week.into_iter()
                                                    .map(|cell| calendar_cell_view(s, cell)),
                                            )
                                    },
                                )),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .px(px(18.0))
                                    .child(
                                        text(move || {
                                            if let Some(day) = calendar_selected_day(s) {
                                                let sd = calendar_day_short_date(&day);
                                                let today_tag =
                                                    if day.is_today { "（今天）" } else { "" };
                                                format!("{sd} · {}{today_tag}", day.label)
                                            } else {
                                                String::from("当日更新")
                                            }
                                        })
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT)),
                                    )
                                    .child(
                                        text(move || {
                                            let count = calendar_selected_day(s)
                                                .map(|d| d.items.len())
                                                .unwrap_or(0);
                                            if count > 0 {
                                                format!("共 {count} 部")
                                            } else {
                                                String::new()
                                            }
                                        })
                                        .text_size(px(12.0))
                                        .text_color(rgb(MUTED)),
                                    ),
                            )
                            .child(when(
                                move || {
                                    calendar_selected_day(s)
                                        .map(|d| d.items.is_empty())
                                        .unwrap_or(true)
                                },
                                move || {
                                    glass_surface(
                                        view()
                                            .mx(px(18.0))
                                            .py(px(16.0))
                                            .items_center()
                                            .rounded(px(16.0)),
                                    )
                                    .child(
                                        text("当天无更新")
                                            .text_size(px(12.0))
                                            .text_color(rgb(SUBTLE)),
                                    )
                                },
                            ))
                            .child(when(
                                move || {
                                    calendar_selected_day(s)
                                        .map(|d| !d.items.is_empty())
                                        .unwrap_or(false)
                                },
                                move || {
                                    scroll()
                                        .horizontal()
                                        .scrollbar(false)
                                        .w_full()
                                        .h(px(214.0))
                                        .child(
                                            view()
                                                .flex_row()
                                                .gap(px(10.0))
                                                .px(px(18.0))
                                                .child(each(
                                                    move || {
                                                        calendar_selected_day(s)
                                                            .map(|d| d.items)
                                                            .unwrap_or_default()
                                                    },
                                                    |item| {
                                                        format!(
                                                            "cal|{}|{}",
                                                            item.episode_label,
                                                            candidate_key(item)
                                                        )
                                                    },
                                                    move |item, _| rail_poster_card(s, item.get()),
                                                )),
                                        )
                                },
                            ))
                    },
                ))
                .child(when(
                    move || s.calendar_mode.get() == "timeline",
                    move || {
                        view()
                            .child(when(
                                move || calendar_timeline_columns(s).0.is_empty(),
                                move || {
                                    glass_surface(
                                        view()
                                            .mx(px(18.0))
                                            .py(px(18.0))
                                            .items_center()
                                            .rounded(px(16.0)),
                                    )
                                    .child(
                                        text("本月暂无排期影视，可切换月份查看")
                                            .text_size(px(12.0))
                                            .text_color(rgb(MUTED)),
                                    )
                                },
                            ))
                            .child(when(
                                move || !calendar_timeline_columns(s).0.is_empty(),
                                move || {
                                    scroll()
                                        .horizontal()
                                        .scrollbar(false)
                                        .w_full()
                                        .h(px(TIMELINE_COLUMN_HEIGHT + 8.0))
                                        .on_scroll(move |ev: &ScrollEvent| {
                                            let cols = calendar_timeline_columns(s).0;
                                            if !cols.is_empty() {
                                                let has_prev_btn =
                                                    shift_month_str(&s.calendar_month.get(), -1)
                                                        .map(|m| {
                                                            is_month_within_calendar_bounds(s, &m)
                                                        })
                                                        .unwrap_or(false);
                                                let prefix = 18.0
                                                    + if has_prev_btn {
                                                        TIMELINE_EDGE_CARD_WIDTH
                                                            + TIMELINE_COLUMN_GAP
                                                    } else {
                                                        0.0
                                                    };
                                                let step =
                                                    TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
                                                let idx = (((ev.offset.x.0 - prefix).max(0.0))
                                                    / step)
                                                    .floor()
                                                    as usize;
                                                let vis_col = cols
                                                    .get(idx)
                                                    .or_else(|| cols.last());
                                                if let Some(day) = vis_col {
                                                    let ym: String =
                                                        day.date.chars().take(7).collect();
                                                    if ym.len() == 7
                                                        && s.calendar_timeline_visible_month.get()
                                                            != ym
                                                    {
                                                        s.calendar_timeline_visible_month.set(ym);
                                                    }
                                                }
                                            }
                                            let content_w = ev.content_size.width.0;
                                            let view_w = ev.size.width.0;
                                            let offset_x = ev.offset.x.0;
                                            if content_w > 0.0
                                                && offset_x + view_w + 360.0 >= content_w
                                            {
                                                load_timeline_next_month(s, false);
                                            }
                                        })
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_stretch()
                                                .gap(px(TIMELINE_COLUMN_GAP))
                                                .px(px(18.0))
                                                .child(when(
                                                    move || {
                                                        shift_month_str(
                                                            &s.calendar_month.get(),
                                                            -1,
                                                        )
                                                        .map(|m| {
                                                            is_month_within_calendar_bounds(s, &m)
                                                        })
                                                        .unwrap_or(false)
                                                    },
                                                    move || {
                                                        view()
                                                            .w(px(TIMELINE_EDGE_CARD_WIDTH))
                                                            .h(px(TIMELINE_COLUMN_HEIGHT))
                                                            .flex_shrink_0()
                                                            .rounded(px(16.0))
                                                            .bg(rgba(0xffffffb8))
                                                            .border_1()
                                                            .border_color(rgba(0x0f172a14))
                                                            .items_center()
                                                            .justify_center()
                                                            .gap(px(4.0))
                                                            .active(|style| style.opacity(0.72))
                                                            .on_press(move || {
                                                                if let Some(prev) = shift_month_str(
                                                                    &s.calendar_month.get(),
                                                                    -1,
                                                                ) {
                                                                    load_home_calendar_month(
                                                                        s,
                                                                        Some(prev),
                                                                        false,
                                                                    );
                                                                }
                                                            })
                                                            .child(
                                                                text("‹")
                                                                    .text_size(px(18.0))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(ACCENT_DARK)),
                                                            )
                                                            .child(
                                                                text(move || {
                                                                    shift_month_str(
                                                                        &s.calendar_month.get(),
                                                                        -1,
                                                                    )
                                                                    .map(|m| month_short_cn(&m))
                                                                    .unwrap_or_else(|| {
                                                                        String::from("上月")
                                                                    })
                                                                })
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(TEXT)),
                                                            )
                                                    },
                                                ))
                                                .child(each(
                                                    move || calendar_timeline_columns(s).0,
                                                    |day| {
                                                        let titles: String = day
                                                            .items
                                                            .iter()
                                                            .take(4)
                                                            .map(|i| i.title.as_str())
                                                            .collect::<Vec<_>>()
                                                            .join(",");
                                                        format!(
                                                            "tl-col-{}-{}-{}",
                                                            day.date,
                                                            day.items.len(),
                                                            titles
                                                        )
                                                    },
                                                    move |day, _| {
                                                        calendar_timeline_column(s, day.get())
                                                    },
                                                ))
                                                .child(when(
                                                    move || {
                                                        calendar_timeline_next_month(s).is_some()
                                                    },
                                                    move || {
                                                        view()
                                                            .w(px(TIMELINE_EDGE_CARD_WIDTH))
                                                            .h(px(TIMELINE_COLUMN_HEIGHT))
                                                            .flex_shrink_0()
                                                            .rounded(px(16.0))
                                                            .bg(rgba(0xffffffb8))
                                                            .border_1()
                                                            .border_color(rgba(0x0f172a14))
                                                            .items_center()
                                                            .justify_center()
                                                            .gap(px(4.0))
                                                            .active(|style| style.opacity(0.72))
                                                            .on_press(move || {
                                                                load_timeline_next_month(s, true);
                                                            })
                                                            .child(
                                                                text(move || {
                                                                    if s.calendar_timeline_loading_more
                                                                        .get()
                                                                    {
                                                                        String::from("…")
                                                                    } else {
                                                                        String::from("›")
                                                                    }
                                                                })
                                                                .text_size(px(18.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(rgb(ACCENT_DARK)),
                                                            )
                                                            .child(
                                                                text(move || {
                                                                    calendar_timeline_next_month(s)
                                                                        .map(|m| month_short_cn(&m))
                                                                        .unwrap_or_else(|| {
                                                                            String::from("下月")
                                                                        })
                                                                })
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(TEXT)),
                                                            )
                                                    },
                                                )),
                                        )
                                },
                            ))
                    },
                ))
        },
    ))
}

fn home_category_rail(
    s: State,
    category: &'static str,
    title: &'static str,
    items: Signal<Vec<Candidate>>,
) -> impl IntoElement {
    view().child(when(
        move || !items.get().is_empty(),
        move || {
            view()
                .pb(px(18.0))
                .gap(px(10.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(18.0))
                        .child(
                            text(title)
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(chevron_pill("全部", move || {
                            open_category_more(s, category)
                        })),
                )
                .child(
                    scroll()
                        .horizontal()
                        .scrollbar(false)
                        .w_full()
                        .h(px(210.0))
                        .child(
                            view()
                                .flex_row()
                                .gap(px(10.0))
                                .px(px(18.0))
                                .child(each(
                                    move || items.get().into_iter().take(10).collect::<Vec<_>>(),
                                    move |item| format!("{category}|{}", candidate_key(item)),
                                    move |item, _| rail_poster_card(s, item.get()),
                                )),
                        ),
                )
        },
    ))
}

fn home_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(page_header(
            s,
            "热门影视",
            move || {
                if s.home_loading.get() && !s.home_loaded.get() {
                    String::from("正在同步追剧日历与榜单…")
                } else {
                    String::from("追剧日历 · 发现热门电影与剧集")
                }
            },
            move || load_home_all(s, true),
        ))
        .child(error_banner(s.home_error, move || load_home_all(s, true)))
        .child(isolated(when(
            move || {
                s.home_loading.get()
                    && s.home_all.get().is_empty()
                    && calendar_effective_days(s).is_empty()
            },
            move || loading_hint("正在获取热门影视…"),
        )))
        .child(
            scroll().flex_1().child(
                view()
                    .pt(px(4.0))
                    .pb(px(102.0))
                    .child(isolated(when(
                        move || s.home_unsupported.get(),
                        move || {
                            glass_surface(
                                view()
                                    .mx(px(18.0))
                                    .gap(px(12.0))
                                    .rounded(px(20.0))
                                    .p(px(18.0)),
                            )
                            .child(
                                text("服务端插件待升级")
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT)),
                            )
                            .child(
                                text("更新 MoviePilot 里的「公众号订阅」插件到 v1.0.6 及以上版本后，首页将自动展示追剧日历与热门影视。")
                                    .text_size(px(12.0))
                                    .line_height(px(18.0))
                                    .text_color(rgb(MUTED)),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(
                                        glass_primary_pill(
                                            view()
                                                .h(px(36.0))
                                                .px(px(16.0))
                                                .items_center()
                                                .justify_center(),
                                        )
                                        .active(|style| style.opacity(0.8))
                                        .on_press(move || open_search(s))
                                        .child(
                                            text("去搜索订阅")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xffffff)),
                                        ),
                                    )
                                    .child(
                                        glass_secondary_pill(
                                            view()
                                                .h(px(36.0))
                                                .px(px(16.0))
                                                .items_center()
                                                .justify_center(),
                                        )
                                        .active(|style| style.opacity(0.75))
                                        .on_press(move || {
                                            switch_main_tab(s, Tab::Subscriptions)
                                        })
                                        .child(
                                            text("查看订阅")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(TEXT)),
                                        ),
                                    ),
                            )
                        },
                    )))
                    .child(isolated(when(
                        move || {
                            s.home_loaded.get()
                                && !s.home_loading.get()
                                && !s.home_unsupported.get()
                                && s.home_all.get().is_empty()
                                && s.home_movie.get().is_empty()
                                && s.home_tv.get().is_empty()
                                && s.home_showing.get().is_empty()
                                && calendar_effective_days(s).is_empty()
                                && s.home_error.get().trim().is_empty()
                        },
                        move || {
                            empty_state(
                                "🔥",
                                "暂无热门影视数据",
                                "可点击右上角刷新重试，或直接搜索片名订阅。",
                            )
                        },
                    )))
                    .child(home_calendar_section(s))
                    .child(home_category_rail(s, "all", "流行趋势", s.home_all))
                    .child(home_category_rail(s, "movie", "热门电影", s.home_movie))
                    .child(home_category_rail(s, "tv", "热门剧集", s.home_tv))
                    .child(home_category_rail(s, "showing", "正在热映", s.home_showing)),
            ),
        )
}

// ---------- Category "全部" Paginated Grid screen ----------

fn category_more_screen(s: State) -> impl IntoElement {
    glass_canvas(view().flex_1())
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(10.0))
                .child(header_icon_button("asset:/icons/chevron-left.png", move || {
                    pop_subpage(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .gap(px(3.0))
                        .child(
                            text(move || trending_category_label(&s.more_category.get()))
                                .text_size(px(22.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            text(move || format!("已加载 {} 部", s.more_items.get().len()))
                                .number_of_lines(1u32)
                                .text_size(px(12.0))
                                .text_color(rgb(MUTED)),
                        ),
                )
                .child(refresh_icon_button(move || {
                    load_category_more_page(s, s.more_category.get(), 1, false, true);
                })),
        )
        .child(error_banner(s.more_error, move || {
            load_category_more_page(s, s.more_category.get(), 1, false, true);
        }))
        .child(isolated(when(
            move || s.more_loading.get() && s.more_items.get().is_empty(),
            move || loading_hint("正在加载分类内容…"),
        )))
        .child(
            scroll()
                .flex_1()
                .on_scroll(move |ev: &ScrollEvent| {
                    if is_near_scroll_bottom(ev)
                        && s.more_has_more.get()
                        && !s.more_loading.get()
                    {
                        let next_page = s.more_page.get() + 1;
                        load_category_more_page(s, s.more_category.get(), next_page, true, false);
                    }
                })
                .child(
                view()
                    .px(px(16.0))
                    .pb(px(102.0))
                    .gap(px(16.0))
                    .child(isolated(when(
                        move || {
                            !s.more_loading.get()
                                && s.more_items.get().is_empty()
                                && s.more_error.get().trim().is_empty()
                        },
                        move || empty_state("🎬", "暂无内容", "点击右上角刷新重试。"),
                    )))
                    .child(view().gap(px(16.0)).child(each(
                        move || three_col_rows(s.more_items.get()),
                        |row| three_col_key(row, candidate_key),
                        move |row, _| {
                            let (first, second, third) = row.get();
                            view()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(trending_grid_card(s, first)),
                                )
                                .child(match second {
                                    Some(item) => view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(trending_grid_card(s, item)),
                                    None => view().flex_1().min_w(px(0.0)),
                                })
                                .child(match third {
                                    Some(item) => view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(trending_grid_card(s, item)),
                                    None => view().flex_1().min_w(px(0.0)),
                                })
                        },
                    )))
                    .child(load_more_footer(
                        s.more_has_more,
                        s.more_loading,
                        move || s.more_items.get().len(),
                        move || {
                            let next_page = s.more_page.get() + 1;
                            load_category_more_page(s, s.more_category.get(), next_page, true, false);
                        },
                    )),
            ),
        )
}

fn trending_grid_card(s: State, candidate: Candidate) -> impl IntoElement {
    let mut meta_parts: Vec<String> = Vec::new();
    if !candidate.year.trim().is_empty() {
        meta_parts.push(candidate.year.clone());
    }
    let media_label = localize_media_type(&candidate.media_type);
    if !media_label.is_empty() && media_label != "未知" {
        meta_parts.push(media_label);
    }
    let meta = meta_parts.join(" · ");
    let score = vote_short(candidate.vote);

    let cand_for_press = candidate.clone();
    let cand_for_sub = candidate.clone();

    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(candidate.poster.as_deref(), &candidate.title))
        .child(when(
            move || is_candidate_subscribed(s, &cand_for_sub),
            move || {
                view()
                    .absolute()
                    .top(px(5.0))
                    .left(px(5.0))
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(rgb(ACCENT))
                    .child(
                        text("已订")
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff)),
                    )
            },
        ));
    if !score.is_empty() {
        poster_wrap = poster_wrap.child(poster_score_badge(score));
    }

    view()
        .gap(px(6.0))
        .active(|style| style.opacity(0.8))
        .on_press(move || open_candidate_detail(s, cand_for_press.clone()))
        .child(poster_wrap)
        .child(
            view()
                .gap(px(2.0))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(1u32)
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT)),
                )
                .child(
                    text(meta)
                        .number_of_lines(1u32)
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .text_color(rgb(MUTED)),
                ),
        )
}

// ---------- Rich Media Detail screen ----------

const DETAIL_BG: u32 = 0x151821;

#[derive(Clone, Default)]
struct ResolvedDetail {
    title: String,
    original_title: String,
    year: String,
    media_type: String,
    media_source: String,
    media_id: String,
    tmdb_id: Option<i64>,
    imdb_id: String,
    douban_id: String,
    poster: Option<String>,
    backdrop: Option<String>,
    vote: Option<f64>,
    vote_count: Option<i64>,
    overview: String,
    release_date: String,
    runtime: Option<i64>,
    status: String,
    tagline: String,
    original_language: String,
    languages: Vec<String>,
    studios: Vec<String>,
    genres: Vec<String>,
    countries: Vec<String>,
    crew: Vec<CreditPerson>,
    credits: Vec<CreditPerson>,
    in_library: bool,
    subscribed: bool,
    my_subscribed: bool,
    number_of_seasons: Option<i64>,
    number_of_episodes: Option<i64>,
    seasons: Vec<SeasonInfo>,
    episodes: Vec<EpisodeInfo>,
    context_badge: String,
}

fn resolve_detail(s: State) -> ResolvedDetail {
    let target = s.detail_target.get().unwrap_or_default();
    if let Some(d) = s.detail_data.get() {
        let title = if d.title.trim().is_empty() {
            target.title.clone()
        } else {
            d.title
        };
        let original_title = if d.original_title.trim() == title.trim() {
            String::new()
        } else {
            d.original_title
        };
        let poster = d.poster.or(target.poster);
        let backdrop = d.backdrop.or(target.backdrop);
        let mut crew = d.crew;
        if crew.is_empty() {
            for name in &d.directors {
                if !name.trim().is_empty() {
                    crew.push(CreditPerson {
                        name: name.clone(),
                        role: String::from("导演"),
                        kind: String::from("director"),
                        avatar: None,
                    });
                }
            }
        }
        let mut credits = d.credits;
        if credits.is_empty() {
            for name in &d.actors {
                if !name.trim().is_empty() {
                    credits.push(CreditPerson {
                        name: name.clone(),
                        role: String::from("演员"),
                        kind: String::from("actor"),
                        avatar: None,
                    });
                }
            }
        }
        ResolvedDetail {
            title,
            original_title,
            year: if d.year.trim().is_empty() {
                target.year
            } else {
                d.year
            },
            media_type: if d.media_type.trim().is_empty() {
                target.media_type
            } else {
                d.media_type
            },
            media_source: if d.media_source.trim().is_empty() {
                target.media_source
            } else {
                d.media_source
            },
            media_id: if d.media_id.trim().is_empty() {
                target.media_id
            } else {
                d.media_id
            },
            tmdb_id: d.tmdb_id,
            imdb_id: d.imdb_id,
            douban_id: d.douban_id,
            poster,
            backdrop,
            vote: d.vote.or(target.vote),
            vote_count: d.vote_count,
            overview: if d.overview.trim().is_empty() {
                target.overview
            } else {
                d.overview
            },
            release_date: if d.release_date.trim().is_empty() {
                target.release_date
            } else {
                d.release_date
            },
            runtime: d.runtime,
            status: d.status,
            tagline: d.tagline,
            original_language: d.original_language,
            languages: d.languages,
            studios: d.studios,
            genres: d.genres,
            countries: d.countries,
            crew,
            credits,
            in_library: d.in_library,
            subscribed: d.subscribed,
            my_subscribed: d.my_subscribed,
            number_of_seasons: d.number_of_seasons.or(target.number_of_seasons),
            number_of_episodes: d.number_of_episodes,
            seasons: d.seasons,
            episodes: d.episodes,
            context_badge: target.context_badge,
        }
    } else {
        ResolvedDetail {
            title: target.title,
            year: target.year,
            media_type: target.media_type,
            media_source: target.media_source,
            media_id: target.media_id,
            poster: target.poster,
            backdrop: target.backdrop,
            vote: target.vote,
            overview: target.overview,
            release_date: target.release_date,
            number_of_seasons: target.number_of_seasons,
            context_badge: target.context_badge,
            ..Default::default()
        }
    }
}

fn detail_season_numbers(info: &ResolvedDetail) -> Vec<i64> {
    if !info.seasons.is_empty() {
        let mut nums: Vec<i64> = info
            .seasons
            .iter()
            .filter(|item| item.season_number > 0)
            .map(|item| item.season_number)
            .collect();
        if !nums.is_empty() {
            nums.sort_unstable();
            nums.dedup();
            return nums;
        }
    }
    let count = info.number_of_seasons.unwrap_or(1).clamp(1, 30);
    (1..=count).collect()
}

fn detail_is_tv(info: &ResolvedDetail) -> bool {
    info.media_type == "电视剧" || info.media_type.eq_ignore_ascii_case("series")
}

fn person_initial(name: &str) -> String {
    name.trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| String::from("?"))
}

fn episode_ranges(total: usize) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    while start < total {
        let end = (start + 10).min(total);
        ranges.push((start, end));
        start = end;
    }
    ranges
}

fn select_detail_season(s: State, season_num: i64) {
    let season = season_num.max(1);
    s.detail_season.set(season);
    if let Some(target) = s.detail_target.get() {
        let next_seq = s.detail_req_seq.get().wrapping_add(1);
        s.detail_req_seq.set(next_seq);
        fetch_detail_for_current(s, target, next_seq, Some(season));
    }
}

fn submit_detail_subscribe(s: State) {
    if s.detail_sub_busy.get() {
        return;
    }
    let info = resolve_detail(s);
    let can_sub = !info.media_id.trim().is_empty() && !info.media_source.trim().is_empty();
    if !can_sub {
        open_in_search(s, info.title);
        return;
    }
    let is_tv = detail_is_tv(&info);
    let season = if is_tv {
        Some(s.detail_season.get().max(1))
    } else {
        None
    };
    let candidate = Candidate {
        title: info.title,
        year: info.year,
        media_type: if is_tv {
            String::from("电视剧")
        } else {
            String::from("电影")
        },
        media_source: info.media_source,
        media_id: info.media_id,
        number_of_seasons: info.number_of_seasons,
        poster: info.poster,
        backdrop: info.backdrop,
        overview: info.overview,
        vote: info.vote,
        release_date: info.release_date,
        episode_label: String::new(),
        subscribed: info.subscribed,
        my_subscribed: info.my_subscribed,
    };
    subscribe_candidate(
        s,
        candidate,
        season,
        s.detail_sub_busy,
        s.detail_sub_feedback,
        s.detail_sub_ok,
    );
}

fn detail_hero_icon_button(
    asset_uri: &'static str,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .w(px(36.0))
        .h(px(36.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border_1()
        .border_color(rgba(0xffffff36))
        .bg(rgba(0x1419237a))
        .backdrop_blur(px(12.0))
        .backdrop_saturate(1.4)
        .shadow_sm()
        .on_press(on_press)
        .child(icon_img(asset_uri, 18.0))
}



fn copy_external_link(url: &str, toast: &str) {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    let payload = serde_json::json!({
        "text": trimmed,
        "toast": toast,
    })
    .to_string();
    let _ = Storage::set_item("__nsh_clipboard__", payload);
}

fn imdb_external_url(imdb_id: &str) -> String {
    format!("https://www.imdb.com/title/{}/", imdb_id.trim())
}

fn douban_external_url(douban_id: &str) -> String {
    format!("https://movie.douban.com/subject/{}/", douban_id.trim())
}

fn tmdb_external_url(tmdb_id: i64, media_type: &str) -> String {
    let kind = if media_type == "电视剧" || media_type.eq_ignore_ascii_case("tv") {
        "tv"
    } else {
        "movie"
    };
    format!("https://www.themoviedb.org/{kind}/{tmdb_id}")
}

fn effective_tmdb_id(info: &ResolvedDetail) -> Option<i64> {
    if let Some(tid) = info.tmdb_id.filter(|v| *v > 0) {
        return Some(tid);
    }
    if info.media_source.eq_ignore_ascii_case("tmdb") {
        return info.media_id.trim().parse::<i64>().ok().filter(|v| *v > 0);
    }
    None
}

fn detail_spec_row(label: &'static str, value: String) -> impl IntoElement {
    view()
        .flex_row()
        .items_start()
        .justify_between()
        .gap(px(12.0))
        .py(px(7.0))
        .border_t_1()
        .border_t_color(rgba(0xffffff12))
        .child(
            text(label)
                .flex_shrink_0()
                .text_size(px(12.0))
                .text_color(rgba(0xffffff80)),
        )
        .child(
            text(value)
                .flex_1()
                .text_right()
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(rgba(0xffffffe6)),
        )
}

fn detail_screen(s: State) -> impl IntoElement {
    let season_drawer = signal(false);
    let synopsis_expanded = signal(false);
    let all_seasons_expanded = signal(false);
    let ep_range_idx = signal(0usize);
    effect(move || {
        let _ = s.detail_target.get();
        untracked(|| {
            season_drawer.set(false);
            synopsis_expanded.set(false);
            all_seasons_expanded.set(false);
            ep_range_idx.set(0);
        });
    });
    // Run season fetches under detail_screen's own owner so closing an ephemeral
    // when(...) drawer immediately on press does not cancel the spawned request.
    let season_switch_req = signal((0u64, 0i64));
    effect(move || {
        let (seq, season_num) = season_switch_req.get();
        if seq > 0 && season_num > 0 {
            untracked(|| {
                ep_range_idx.set(0);
                select_detail_season(s, season_num);
            });
        }
    });

    view()
        .flex_1()
        .bg(rgb(DETAIL_BG))
        .child(
            scroll().flex_1().child(
                view()
                    .pb(px(108.0))
                    .gap(px(18.0))
                    // 1. Full-bleed Immersive Hero Backdrop + Floating Controls + Centered Title & Actions
                    .child(
                        view()
                            .relative()
                            .w_full()
                            .child(
                                view()
                                    .relative()
                                    .w_full()
                                    .h(px(360.0))
                                    .overflow_hidden()
                                    .bg(rgb(0x1f2433))
                                    .child(each(
                                        move || {
                                            let info = resolve_detail(s);
                                            let hero = info
                                                .backdrop
                                                .or(info.poster)
                                                .unwrap_or_default();
                                            vec![(hero, info.title)]
                                        },
                                        |(src, title)| format!("hero|{src}|{title}"),
                                        move |pair, _| {
                                            let (src, _) = pair.get();
                                            let src_opt = if src.is_empty() {
                                                None
                                            } else {
                                                Some(src.as_str())
                                            };
                                            if let Some(url) = image_url(src_opt) {
                                                view().w_full().h(px(360.0)).child(
                                                    image(url)
                                                        .w_full()
                                                        .h(px(360.0))
                                                        .object_fit(ResizeMode::Cover),
                                                )
                                            } else {
                                                view()
                                                    .w_full()
                                                    .h(px(360.0))
                                                    .bg(rgb(0x1f2937))
                                            }
                                        },
                                    ))
                                    // Smooth continuous native CSS linear-gradient scrims (zero banding)
                                    .child(
                                        view()
                                            .absolute()
                                            .top(px(0.0))
                                            .left(px(0.0))
                                            .right(px(0.0))
                                            .h(px(108.0))
                                            .bg_linear_to_b()
                                            .gradient_from(rgba(0x15182180))
                                            .gradient_via(rgba(0x15182124))
                                            .gradient_via_position(percentage(0.55))
                                            .gradient_to(rgba(0x15182100)),
                                    )
                                    .child(
                                        view()
                                            .absolute()
                                            .top(px(96.0))
                                            .left(px(0.0))
                                            .right(px(0.0))
                                            .bottom(px(0.0))
                                            .bg_linear_to_b()
                                            .gradient_from(rgba(0x15182100))
                                            .gradient_via(rgba(0x15182199))
                                            .gradient_via_position(percentage(0.58))
                                            .gradient_to(rgb(DETAIL_BG)),
                                    )
                                    // Floating circular Back & Refresh buttons over backdrop
                                    .child(
                                        view()
                                            .absolute()
                                            .top(px(14.0))
                                            .left(px(16.0))
                                            .right(px(16.0))
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(detail_hero_icon_button(
                                                "asset:/icons/chevron-left-white.png",
                                                move || pop_subpage(s),
                                            ))
                                            .child(detail_hero_icon_button(
                                                "asset:/icons/refresh-white.png",
                                                move || {
                                                    if let Some(target) = s.detail_target.get() {
                                                        let next_seq =
                                                            s.detail_req_seq.get().wrapping_add(1);
                                                        s.detail_req_seq.set(next_seq);
                                                        let cur_season = s.detail_season.get();
                                                        fetch_detail_for_current(
                                                            s,
                                                            target,
                                                            next_seq,
                                                            if cur_season > 0 {
                                                                Some(cur_season)
                                                            } else {
                                                                None
                                                            },
                                                        );
                                                    }
                                                },
                                            )),
                                    )
                                    // Centered Hero Title & Metadata anchored over lower backdrop
                                    .child(
                                        view()
                                            .absolute()
                                            .left(px(18.0))
                                            .right(px(18.0))
                                            .bottom(px(12.0))
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                text(move || resolve_detail(s).title)
                                                    .number_of_lines(2u32)
                                                    .text_center()
                                                    .text_size(px(24.0))
                                                    .line_height(px(30.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xffffff)),
                                            )
                                            .child(when(
                                                move || {
                                                    !resolve_detail(s)
                                                        .original_title
                                                        .trim()
                                                        .is_empty()
                                                },
                                                move || {
                                                    text(move || resolve_detail(s).original_title)
                                                        .number_of_lines(1u32)
                                                        .text_center()
                                                        .text_size(px(12.0))
                                                        .text_color(rgba(0xffffffa8))
                                                },
                                            ))
                                            // Pipe-separated metadata line: ★ 8.9 | 2023-09-29 | Madhouse | 动画, 奇幻
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap(px(6.0))
                                                    .child(when(
                                                        move || {
                                                            resolve_detail(s)
                                                                .vote
                                                                .is_some_and(|v| v > 0.0)
                                                        },
                                                        move || {
                                                            text(move || {
                                                                vote_text(resolve_detail(s).vote)
                                                            })
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(rgb(0xfbbf24))
                                                        },
                                                    ))
                                                    .child(
                                                        text(move || {
                                                            let info = resolve_detail(s);
                                                            let mut segs: Vec<String> = Vec::new();
                                                            if !info.release_date.trim().is_empty()
                                                            {
                                                                segs.push(info.release_date);
                                                            } else if !info.year.trim().is_empty() {
                                                                segs.push(info.year);
                                                            }
                                                            if let Some(studio) =
                                                                info.studios.first()
                                                            {
                                                                segs.push(studio.clone());
                                                            } else if !info.countries.is_empty() {
                                                                segs.push(
                                                                    info.countries.join("/"),
                                                                );
                                                            }
                                                            if !info.genres.is_empty() {
                                                                segs.push(
                                                                    info.genres
                                                                        .iter()
                                                                        .take(2)
                                                                        .cloned()
                                                                        .collect::<Vec<_>>()
                                                                        .join(", "),
                                                                );
                                                            }
                                                            if segs.is_empty() {
                                                                String::new()
                                                            } else if info
                                                                .vote
                                                                .is_some_and(|v| v > 0.0)
                                                            {
                                                                format!("|  {}", segs.join("  |  "))
                                                            } else {
                                                                segs.join("  |  ")
                                                            }
                                                        })
                                                        .number_of_lines(1u32)
                                                        .text_center()
                                                        .text_size(px(12.0))
                                                        .text_color(rgba(0xffffffd8)),
                                                    ),
                                            )
                                            // Sub-meta: seasons / episodes / runtime / status
                                            .child(
                                                text(move || {
                                                    let info = resolve_detail(s);
                                                    let mut parts: Vec<String> = Vec::new();
                                                    if detail_is_tv(&info) {
                                                        if let Some(sc) = info
                                                            .number_of_seasons
                                                            .filter(|v| *v > 0)
                                                        {
                                                            parts.push(format!("共 {sc} 季"));
                                                        }
                                                        if let Some(ep) = info
                                                            .number_of_episodes
                                                            .filter(|v| *v > 0)
                                                        {
                                                            parts.push(format!("{ep} 集"));
                                                        }
                                                    } else {
                                                        let label =
                                                            localize_media_type(&info.media_type);
                                                        if !label.is_empty() && label != "未知" {
                                                            parts.push(label);
                                                        }
                                                    }
                                                    if let Some(rt) =
                                                        info.runtime.filter(|v| *v > 0)
                                                    {
                                                        parts.push(format!("{rt} 分钟"));
                                                    }
                                                    if !info.status.trim().is_empty() {
                                                        parts.push(info.status);
                                                    }
                                                    if parts.is_empty() && s.detail_loading.get() {
                                                        String::from("正在获取完整资料…")
                                                    } else {
                                                        parts.join(" · ")
                                                    }
                                                })
                                                .number_of_lines(1u32)
                                                .text_center()
                                                .text_size(px(12.0))
                                                .text_color(rgba(0xffffffa8)),
                                            )
                                            .child(when(
                                                move || {
                                                    let info = resolve_detail(s);
                                                    info.in_library
                                                        || !info.context_badge.trim().is_empty()
                                                },
                                                move || {
                                                    view()
                                                        .mt(px(2.0))
                                                        .flex_row()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(6.0))
                                                        .child(when(
                                                            move || resolve_detail(s).in_library,
                                                            move || {
                                                                view()
                                                                    .px(px(10.0))
                                                                    .py(px(3.0))
                                                                    .rounded(px(999.0))
                                                                    .bg(rgba(0x10b98138))
                                                                    .border_1()
                                                                    .border_color(rgba(0x34d39966))
                                                                    .child(
                                                                        text("已入库")
                                                                            .text_size(px(11.0))
                                                                            .font_weight(
                                                                                FontWeight::SEMIBOLD,
                                                                            )
                                                                            .text_color(rgb(
                                                                                0x6ee7b7,
                                                                            )),
                                                                    )
                                                            },
                                                        ))
                                                        .child(when(
                                                            move || {
                                                                !resolve_detail(s)
                                                                    .context_badge
                                                                    .trim()
                                                                    .is_empty()
                                                            },
                                                            move || {
                                                                view()
                                                                    .px(px(10.0))
                                                                    .py(px(3.0))
                                                                    .rounded(px(999.0))
                                                                    .bg(rgba(0x10b98126))
                                                                    .border_1()
                                                                    .border_color(rgba(0x34d39948))
                                                                    .child(
                                                                        text(move || {
                                                                            resolve_detail(s)
                                                                                .context_badge
                                                                        })
                                                                        .number_of_lines(1u32)
                                                                        .text_size(px(11.0))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(rgb(0x6ee7b7)),
                                                                    )
                                                            },
                                                        ))
                                                },
                                            )),
                                    ),
                            ),
                    )
                    // 2. Centered Primary Wide Action Pill + Centered Secondary Action Row (modeled on IMG_1847)
                    .child(
                        view()
                            .px(px(18.0))
                            .items_center()
                            .gap(px(12.0))
                            .child(error_banner(s.detail_error, move || {
                                if let Some(target) = s.detail_target.get() {
                                    let next_seq = s.detail_req_seq.get().wrapping_add(1);
                                    s.detail_req_seq.set(next_seq);
                                    fetch_detail_for_current(s, target, next_seq, None);
                                }
                            }))
                            // Wide centered primary Liquid Glass CTA pill (unified with Login & Search CTAs)
                            .child(
                                view()
                                    .w(px(268.0))
                                    .h(px(46.0))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(999.0))
                                    .border_1()
                                    .border_color(move || {
                                        let info = resolve_detail(s);
                                        let multi = detail_is_tv(&info)
                                            && detail_season_numbers(&info).len() > 1;
                                        let my_sub = info.my_subscribed
                                            || (!multi
                                                && is_media_subscribed(
                                                    s,
                                                    &info.media_id,
                                                    &info.title,
                                                ));
                                        if my_sub {
                                            rgba(0x34d39955)
                                        } else {
                                            rgb(0x059669)
                                        }
                                    })
                                    .bg(move || {
                                        let info = resolve_detail(s);
                                        let multi = detail_is_tv(&info)
                                            && detail_season_numbers(&info).len() > 1;
                                        let my_sub = info.my_subscribed
                                            || (!multi
                                                && is_media_subscribed(
                                                    s,
                                                    &info.media_id,
                                                    &info.title,
                                                ));
                                        if my_sub {
                                            rgba(0x10b9812e)
                                        } else {
                                            rgb(0x059669)
                                        }
                                    })
                                    .shadow_sm()
                                    .opacity(move || {
                                        if s.detail_sub_busy.get() {
                                            0.6_f32
                                        } else {
                                            1.0_f32
                                        }
                                    })
                                    .active(|style| style.opacity(0.82))
                                    .on_press(move || submit_detail_subscribe(s))
                                    .child(
                                        text(move || {
                                            if s.detail_sub_busy.get() {
                                                return String::from("提交中…");
                                            }
                                            let info = resolve_detail(s);
                                            let can_sub = !info.media_id.trim().is_empty()
                                                && !info.media_source.trim().is_empty();
                                            if !can_sub {
                                                return String::from("搜片订阅");
                                            }
                                            let multi = detail_is_tv(&info)
                                                && detail_season_numbers(&info).len() > 1;
                                            let my_sub = info.my_subscribed
                                                || (!multi
                                                    && is_media_subscribed(
                                                        s,
                                                        &info.media_id,
                                                        &info.title,
                                                    ));
                                            let global_sub = info.subscribed || my_sub;
                                            if multi {
                                                let sn = s.detail_season.get().max(1);
                                                if my_sub {
                                                    format!("第 {sn} 季已订阅")
                                                } else if global_sub {
                                                    format!("第 {sn} 季加入我的订阅")
                                                } else {
                                                    format!("订阅第 {sn} 季")
                                                }
                                            } else if my_sub {
                                                String::from("已订阅")
                                            } else if global_sub {
                                                String::from("加入我的订阅")
                                            } else {
                                                String::from("订阅")
                                            }
                                        })
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || {
                                            let info = resolve_detail(s);
                                            let multi = detail_is_tv(&info)
                                                && detail_season_numbers(&info).len() > 1;
                                            let my_sub = info.my_subscribed
                                                || (!multi
                                                    && is_media_subscribed(
                                                        s,
                                                        &info.media_id,
                                                        &info.title,
                                                    ));
                                            if my_sub {
                                                rgb(0xa7f3d0)
                                            } else {
                                                rgb(0xffffff)
                                            }
                                        }),
                                    ),
                            )
                            .child(when(
                                move || {
                                    let info = resolve_detail(s);
                                    let multi = detail_is_tv(&info)
                                        && detail_season_numbers(&info).len() > 1;
                                    let my_sub = info.my_subscribed
                                        || (!multi
                                            && is_media_subscribed(
                                                s,
                                                &info.media_id,
                                                &info.title,
                                            ));
                                    info.subscribed && !my_sub
                                },
                                move || {
                                    view()
                                        .px(px(12.0))
                                        .py(px(4.0))
                                        .rounded(px(999.0))
                                        .border_1()
                                        .border_color(rgba(0x38bdf844))
                                        .bg(rgba(0x38bdf81c))
                                        .child(
                                            text("全站追更中 · 点击加入我的订阅列表")
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(rgb(0xbae6fd)),
                                        )
                                },
                            ))
                            // Centered secondary Liquid Glass actions directly underneath primary pill
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(12.0))
                                    .child(when(
                                        move || {
                                            let info = resolve_detail(s);
                                            detail_is_tv(&info)
                                                && detail_season_numbers(&info).len() > 1
                                        },
                                        move || {
                                            view()
                                                .h(px(36.0))
                                                .pl(px(15.0))
                                                .pr(px(11.0))
                                                .flex_row()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(4.0))
                                                .rounded(px(999.0))
                                                .border_1()
                                                .border_color(move || {
                                                    if season_drawer.get() {
                                                        rgba(0x34d39970)
                                                    } else {
                                                        rgba(0xffffff28)
                                                    }
                                                })
                                                .bg(move || {
                                                    if season_drawer.get() {
                                                        rgba(0x10b98133)
                                                    } else {
                                                        rgba(0xffffff18)
                                                    }
                                                })
                                                .on_press(move || {
                                                    season_drawer.set(!season_drawer.get());
                                                })
                                                .child(
                                                    text(move || {
                                                        if season_drawer.get() {
                                                            String::from("收起选季")
                                                        } else {
                                                            String::from("选季")
                                                        }
                                                    })
                                                    .text_size(px(12.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(0xffffff)),
                                                )
                                                .child(when(
                                                    move || season_drawer.get(),
                                                    move || {
                                                        icon_img(
                                                            "asset:/icons/chevron-up-white.png",
                                                            12.0,
                                                        )
                                                    },
                                                ))
                                                .child(when(
                                                    move || !season_drawer.get(),
                                                    move || {
                                                        icon_img(
                                                            "asset:/icons/chevron-down-white.png",
                                                            12.0,
                                                        )
                                                    },
                                                ))
                                        },
                                    ))
                                    .child(
                                        glass_dark_pill(
                                            view()
                                                .h(px(36.0))
                                                .px(px(16.0))
                                                .flex_row()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(5.0)),
                                        )
                                        .active(|style| style.opacity(0.75))
                                        .on_press(move || {
                                            let title = resolve_detail(s).title;
                                            open_in_search(s, title);
                                        })
                                        .child(icon_img("asset:/icons/search-white.png", 14.0))
                                        .child(
                                            text("搜索")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xffffff)),
                                        ),
                                    ),
                            )
                            // Progressive season picker drawer (disclosed on demand)
                            .child(when(
                                move || {
                                    season_drawer.get()
                                        && detail_season_numbers(&resolve_detail(s)).len() > 1
                                },
                                move || {
                                    glass_dark_card(
                                        view()
                                            .w_full()
                                            .rounded(px(20.0))
                                            .p(px(14.0))
                                            .gap(px(10.0)),
                                    )
                                        .child(
                                            text("选择季数（同步切换分集与订阅目标）")
                                                .text_size(px(11.0))
                                                .text_color(rgba(0xffffff99)),
                                        )
                                        .child(
                                            view()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap(px(7.0))
                                                .child(each(
                                                    move || {
                                                        detail_season_numbers(&resolve_detail(s))
                                                    },
                                                    |num| format!("dseason-{num}"),
                                                    move |num, _| {
                                                        let season_num = num.get();
                                                        view()
                                                            .px(px(11.0))
                                                            .py(px(5.0))
                                                            .rounded(px(999.0))
                                                            .border_1()
                                                            .border_color(move || {
                                                                if s.detail_season.get()
                                                                    == season_num
                                                                {
                                                                    rgb(ACCENT)
                                                                } else {
                                                                    rgba(0xffffff24)
                                                                }
                                                            })
                                                            .bg(move || {
                                                                if s.detail_season.get()
                                                                    == season_num
                                                                {
                                                                    rgb(ACCENT)
                                                                } else {
                                                                    rgba(0xffffff12)
                                                                }
                                                            })
                                                            .active(|style| style.opacity(0.75))
                                                            .on_press(move || {
                                                                let next = season_switch_req
                                                                    .get()
                                                                    .0
                                                                    .wrapping_add(1);
                                                                season_switch_req
                                                                    .set((next, season_num));
                                                                season_drawer.set(false);
                                                            })
                                                            .child(
                                                                text(format!("第 {season_num} 季"))
                                                                    .text_size(px(12.0))
                                                                    .font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgb(0xffffff)),
                                                            )
                                                    },
                                                )),
                                        )
                                },
                            ))
                            .child(when(
                                move || !s.detail_sub_feedback.get().trim().is_empty(),
                                move || {
                                    view()
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(999.0))
                                        .bg(move || {
                                            if s.detail_sub_ok.get() {
                                                rgba(0x10b98133)
                                            } else {
                                                rgba(0xdc262633)
                                            }
                                        })
                                        .child(
                                            text(move || s.detail_sub_feedback.get())
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || {
                                                    if s.detail_sub_ok.get() {
                                                        rgb(0x6ee7b7)
                                                    } else {
                                                        rgb(0xfca5a5)
                                                    }
                                                }),
                                        )
                                },
                            )),
                    )
                    // 3. Synopsis + Tagline + Centered Ratings & External ID Strip
                    .child(when(
                        move || {
                            let info = resolve_detail(s);
                            !info.overview.trim().is_empty()
                                || !info.tagline.trim().is_empty()
                                || info.vote.is_some_and(|v| v > 0.0)
                                || !info.imdb_id.trim().is_empty()
                                || !info.douban_id.trim().is_empty()
                                || !info.genres.is_empty()
                        },
                        move || {
                            view()
                                .px(px(18.0))
                                .gap(px(10.0))
                                .child(when(
                                    move || !resolve_detail(s).tagline.trim().is_empty(),
                                    move || {
                                        text(move || format!("「{}」", resolve_detail(s).tagline))
                                            .text_size(px(12.0))
                                            .line_height(px(18.0))
                                            .text_color(rgba(0xffffff99))
                                    },
                                ))
                                .child(when(
                                    move || !resolve_detail(s).overview.trim().is_empty(),
                                    move || {
                                        view()
                                            .gap(px(6.0))
                                            .child(when(
                                                move || !synopsis_expanded.get(),
                                                move || {
                                                    text(move || resolve_detail(s).overview)
                                                        .number_of_lines(3u32)
                                                        .text_size(px(13.0))
                                                        .line_height(px(21.0))
                                                        .text_color(rgba(0xffffffd8))
                                                },
                                            ))
                                            .child(when(
                                                move || synopsis_expanded.get(),
                                                move || {
                                                    text(move || resolve_detail(s).overview)
                                                        .text_size(px(13.0))
                                                        .line_height(px(21.0))
                                                        .text_color(rgba(0xffffffd8))
                                                },
                                            ))
                                            .child(when(
                                                move || {
                                                    resolve_detail(s).overview.chars().count() > 96
                                                },
                                                move || {
                                                    view()
                                                        .flex_row()
                                                        .justify_end()
                                                        .child(
                                                            glass_dark_pill(
                                                                view()
                                                                    .h(px(26.0))
                                                                    .pl(px(11.0))
                                                                    .pr(px(8.0))
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(2.0)),
                                                            )
                                                            .active(|style| style.opacity(0.7))
                                                                .on_press(move || {
                                                                    synopsis_expanded.set(
                                                                        !synopsis_expanded.get(),
                                                                    );
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        if synopsis_expanded.get() {
                                                                            "收起"
                                                                        } else {
                                                                            "展开全部"
                                                                        }
                                                                    })
                                                                    .text_size(px(11.0))
                                                                    .font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgba(0xffffffd8)),
                                                                )
                                                                .child(when(
                                                                    move || synopsis_expanded.get(),
                                                                    move || {
                                                                        icon_img(
                                                                            "asset:/icons/chevron-up-white.png",
                                                                            11.0,
                                                                        )
                                                                    },
                                                                ))
                                                                .child(when(
                                                                    move || {
                                                                        !synopsis_expanded.get()
                                                                    },
                                                                    move || {
                                                                        icon_img(
                                                                            "asset:/icons/chevron-down-white.png",
                                                                            11.0,
                                                                        )
                                                                    },
                                                                )),
                                                        )
                                                },
                                            ))
                                    },
                                ))
                                // Ratings, external IDs & genre chips strip (modeled on IMDb/score strip in IMG_1847)
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(6.0))
                                        .child(when(
                                            move || {
                                                resolve_detail(s).vote.is_some_and(|v| v > 0.0)
                                            },
                                            move || {
                                                view()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(rgba(0xfbbf2438))
                                                    .bg(rgba(0xfbbf2426))
                                                    .on_press(move || {
                                                        let info = resolve_detail(s);
                                                        if let Some(tid) = effective_tmdb_id(&info) {
                                                            copy_external_link(
                                                                &tmdb_external_url(tid, &info.media_type),
                                                                "已复制 TMDB 链接，粘贴到浏览器打开",
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            let info = resolve_detail(s);
                                                            let score = vote_short(info.vote);
                                                            let suffix = if effective_tmdb_id(&info).is_some() {
                                                                " ↗"
                                                            } else {
                                                                ""
                                                            };
                                                            if let Some(cnt) =
                                                                info.vote_count.filter(|c| *c > 0)
                                                            {
                                                                format!("TMDB {score} · {cnt} 评{suffix}")
                                                            } else {
                                                                format!("TMDB {score}{suffix}")
                                                            }
                                                        })
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xfcd34d)),
                                                    )
                                            },
                                        ))
                                        .child(when(
                                            move || !resolve_detail(s).imdb_id.trim().is_empty(),
                                            move || {
                                                view()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(rgba(0xf59e0b44))
                                                    .bg(rgba(0xf59e0b26))
                                                    .on_press(move || {
                                                        let imdb_id = resolve_detail(s).imdb_id;
                                                        if !imdb_id.trim().is_empty() {
                                                            copy_external_link(
                                                                &imdb_external_url(&imdb_id),
                                                                "已复制 IMDb 链接，粘贴到浏览器打开",
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            format!(
                                                                "IMDb {} ↗",
                                                                resolve_detail(s).imdb_id
                                                            )
                                                        })
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xfde68a)),
                                                    )
                                            },
                                        ))
                                        .child(when(
                                            move || !resolve_detail(s).douban_id.trim().is_empty(),
                                            move || {
                                                view()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .border_1()
                                                    .border_color(rgba(0x10b98144))
                                                    .bg(rgba(0x10b98126))
                                                    .on_press(move || {
                                                        let douban_id = resolve_detail(s).douban_id;
                                                        if !douban_id.trim().is_empty() {
                                                            copy_external_link(
                                                                &douban_external_url(&douban_id),
                                                                "已复制豆瓣链接，粘贴到浏览器打开",
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            format!(
                                                                "豆瓣 {} ↗",
                                                                resolve_detail(s).douban_id
                                                            )
                                                        })
                                                        .text_size(px(11.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(0x6ee7b7)),
                                                    )
                                            },
                                        ))
                                        .child(each(
                                            move || resolve_detail(s).genres,
                                            |g| format!("dgenre|{g}"),
                                            move |g, _| {
                                                view()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(6.0))
                                                    .bg(rgba(0xffffff14))
                                                    .child(
                                                        text(g.get())
                                                            .text_size(px(11.0))
                                                            .text_color(rgba(0xffffffc8)),
                                                    )
                                            },
                                        )),
                                )
                        },
                    ))
                    // 4. Episodes & Seasons Section (16:9 horizontal episode rail + 1-10 range pills, fallback to seasons rail)
                    .child(when(
                        move || {
                            let info = resolve_detail(s);
                            !info.episodes.is_empty() || !info.seasons.is_empty()
                        },
                        move || {
                            view()
                                .gap(px(10.0))
                                // Header row: Season switcher on left + 全部分季 on right (like "三体 ⌄ | View All >")
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .px(px(18.0))
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(4.0))
                                                .active(|style| style.opacity(0.7))
                                                .on_press(move || {
                                                    if detail_season_numbers(&resolve_detail(s))
                                                        .len()
                                                        > 1
                                                    {
                                                        season_drawer.set(!season_drawer.get());
                                                    }
                                                })
                                                .child(
                                                    text(move || {
                                                        let info = resolve_detail(s);
                                                        if !info.episodes.is_empty() {
                                                            format!(
                                                                "第 {} 季 · {} 集",
                                                                s.detail_season.get().max(1),
                                                                info.episodes.len()
                                                            )
                                                        } else {
                                                            format!(
                                                                "分季信息 · 共 {} 季",
                                                                info.seasons.len()
                                                            )
                                                        }
                                                    })
                                                    .text_size(px(17.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xffffff)),
                                                )
                                                .child(when(
                                                    move || {
                                                        detail_season_numbers(&resolve_detail(s))
                                                            .len()
                                                            > 1
                                                    },
                                                    move || {
                                                        icon_img(
                                                            "asset:/icons/chevron-down-white.png",
                                                            14.0,
                                                        )
                                                    },
                                                )),
                                        )
                                        .child(when(
                                            move || !resolve_detail(s).seasons.is_empty(),
                                            move || {
                                                glass_dark_pill(
                                                    view()
                                                        .h(px(30.0))
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(2.0))
                                                        .pl(px(11.0))
                                                        .pr(px(8.0)),
                                                )
                                                .active(|style| style.opacity(0.7))
                                                    .on_press(move || {
                                                        all_seasons_expanded.set(
                                                            !all_seasons_expanded.get(),
                                                        );
                                                    })
                                                    .child(
                                                        text(move || {
                                                            if all_seasons_expanded.get() {
                                                                "收起分季"
                                                            } else {
                                                                "全部分季"
                                                            }
                                                        })
                                                        .text_size(px(13.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgba(0xffffffd8)),
                                                    )
                                                    .child(when(
                                                        move || all_seasons_expanded.get(),
                                                        move || {
                                                            icon_img(
                                                                "asset:/icons/chevron-up-white.png",
                                                                13.0,
                                                            )
                                                        },
                                                    ))
                                                    .child(when(
                                                        move || !all_seasons_expanded.get(),
                                                        move || {
                                                            icon_img(
                                                                "asset:/icons/chevron-right-white.png",
                                                                13.0,
                                                            )
                                                        },
                                                    ))
                                            },
                                        )),
                                )
                                // Horizontal 16:9 Episode Still Rail when episodes are available
                                .child(when(
                                    move || !resolve_detail(s).episodes.is_empty(),
                                    move || {
                                        view()
                                            .gap(px(10.0))
                                            .child(
                                                scroll()
                                                    .horizontal()
                                                    .scrollbar(false)
                                                    .w_full()
                                                    .h(px(148.0))
                                                    .child(
                                                        view()
                                                            .flex_row()
                                                            .gap(px(10.0))
                                                            .px(px(18.0))
                                                            .child(each(
                                                                move || {
                                                                    let eps =
                                                                        resolve_detail(s).episodes;
                                                                    let ranges =
                                                                        episode_ranges(eps.len());
                                                                    let idx = ep_range_idx
                                                                        .get()
                                                                        .min(
                                                                            ranges
                                                                                .len()
                                                                                .saturating_sub(1),
                                                                        );
                                                                    if let Some((start, end)) =
                                                                        ranges.get(idx).copied()
                                                                    {
                                                                        eps[start..end].to_vec()
                                                                    } else {
                                                                        eps
                                                                    }
                                                                },
                                                                |ep| {
                                                                    format!(
                                                                        "ep-{}-{}",
                                                                        ep.episode_number, ep.name
                                                                    )
                                                                },
                                                                move |ep_sig, _| {
                                                                    let ep = ep_sig.get();
                                                                    let fallback_img =
                                                                        resolve_detail(s).backdrop;
                                                                    let still = ep
                                                                        .still
                                                                        .as_deref()
                                                                        .or(fallback_img
                                                                            .as_deref());
                                                                    let mut frame = view()
                                                                        .relative()
                                                                        .w(px(176.0))
                                                                        .h(px(99.0))
                                                                        .rounded(px(10.0))
                                                                        .overflow_hidden()
                                                                        .bg(rgba(0xffffff12))
                                                                        .items_center()
                                                                        .justify_center();
                                                                    if let Some(url) =
                                                                        image_url(still)
                                                                    {
                                                                        frame = frame.child(
                                                                            image(url)
                                                                                .w(px(176.0))
                                                                                .h(px(99.0))
                                                                                .object_fit(
                                                                                    ResizeMode::Cover,
                                                                                ),
                                                                        );
                                                                    } else {
                                                                        frame = frame.child(
                                                                            text(format!(
                                                                                "E{:02}",
                                                                                ep.episode_number
                                                                            ))
                                                                            .text_size(px(18.0))
                                                                            .font_weight(
                                                                                FontWeight::BOLD,
                                                                            )
                                                                            .text_color(rgba(
                                                                                0xffffff66,
                                                                            )),
                                                                        );
                                                                    }
                                                                    if let Some(rt) = ep
                                                                        .runtime
                                                                        .filter(|v| *v > 0)
                                                                    {
                                                                        frame = frame.child(
                                                                            view()
                                                                                .absolute()
                                                                                .right(px(5.0))
                                                                                .bottom(px(5.0))
                                                                                .px(px(5.0))
                                                                                .py(px(2.0))
                                                                                .rounded(px(5.0))
                                                                                .bg(rgba(
                                                                                    0x000000ba,
                                                                                ))
                                                                                .child(
                                                                                    text(format!(
                                                                                        "{rt}m"
                                                                                    ))
                                                                                    .text_size(px(
                                                                                        10.0,
                                                                                    ))
                                                                                    .font_weight(
                                                                                        FontWeight::SEMIBOLD,
                                                                                    )
                                                                                    .text_color(
                                                                                        rgb(0xffffff),
                                                                                    ),
                                                                                ),
                                                                        );
                                                                    }
                                                                    let ep_title = if ep
                                                                        .name
                                                                        .trim()
                                                                        .is_empty()
                                                                    {
                                                                        format!(
                                                                            "第 {} 集",
                                                                            ep.episode_number
                                                                        )
                                                                    } else {
                                                                        format!(
                                                                            "{}. {}",
                                                                            ep.episode_number,
                                                                            ep.name
                                                                        )
                                                                    };
                                                                    let mut card = view()
                                                                        .w(px(176.0))
                                                                        .flex_shrink_0()
                                                                        .gap(px(5.0))
                                                                        .child(frame)
                                                                        .child(
                                                                            text(ep_title)
                                                                                .number_of_lines(
                                                                                    1u32,
                                                                                )
                                                                                .text_size(px(12.0))
                                                                                .font_weight(
                                                                                    FontWeight::MEDIUM,
                                                                                )
                                                                                .text_color(rgb(
                                                                                    0xffffff,
                                                                                )),
                                                                        );
                                                                    if !ep.air_date.trim().is_empty()
                                                                    {
                                                                        card = card.child(
                                                                            text(ep.air_date)
                                                                                .number_of_lines(
                                                                                    1u32,
                                                                                )
                                                                                .text_size(px(11.0))
                                                                                .text_color(rgba(
                                                                                    0xffffff78,
                                                                                )),
                                                                        );
                                                                    }
                                                                    card
                                                                },
                                                            )),
                                                    ),
                                            )
                                            // 1-10 / 11-20 / 21-30 episode range pills (exact match to IMG_1847)
                                            .child(when(
                                                move || resolve_detail(s).episodes.len() > 10,
                                                move || {
                                                    scroll()
                                                        .horizontal()
                                                        .scrollbar(false)
                                                        .w_full()
                                                        .h(px(32.0))
                                                        .child(
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(8.0))
                                                                .px(px(18.0))
                                                                .child(each(
                                                                    move || {
                                                                        episode_ranges(
                                                                            resolve_detail(s)
                                                                                .episodes
                                                                                .len(),
                                                                        )
                                                                        .into_iter()
                                                                        .enumerate()
                                                                        .collect::<Vec<_>>()
                                                                    },
                                                                    |(idx, (st, en))| {
                                                                        format!("epr-{idx}-{st}-{en}")
                                                                    },
                                                                    move |item, _| {
                                                                        let (idx, (st, en)) =
                                                                            item.get();
                                                                        view()
                                                                            .flex_shrink_0()
                                                                            .h(px(30.0))
                                                                            .px(px(13.0))
                                                                            .items_center()
                                                                            .justify_center()
                                                                            .rounded(px(999.0))
                                                                            .border_1()
                                                                            .border_color(move || {
                                                                                if ep_range_idx.get()
                                                                                    == idx
                                                                                {
                                                                                    rgba(0x6ee7b788)
                                                                                } else {
                                                                                    rgba(0xffffff2e)
                                                                                }
                                                                            })
                                                                            .bg(move || {
                                                                                if ep_range_idx.get()
                                                                                    == idx
                                                                                {
                                                                                    rgba(0x10b98144)
                                                                                } else {
                                                                                    rgba(0xffffff16)
                                                                                }
                                                                            })

                                                                            .on_press(move || {
                                                                                ep_range_idx
                                                                                    .set(idx);
                                                                            })
                                                                            .child(
                                                                                text(format!(
                                                                                    "{}-{}",
                                                                                    st + 1,
                                                                                    en
                                                                                ))
                                                                                .text_size(px(11.0))
                                                                                .font_weight(
                                                                                    FontWeight::MEDIUM,
                                                                                )
                                                                                .text_color(rgb(
                                                                                    0xffffff,
                                                                                )),
                                                                            )
                                                                    },
                                                                )),
                                                        )
                                                },
                                            ))
                                    },
                                ))
                                // Fallback horizontal Season cards when no per-episode stills exist
                                .child(when(
                                    move || {
                                        let info = resolve_detail(s);
                                        info.episodes.is_empty()
                                            && !info.seasons.is_empty()
                                            && !all_seasons_expanded.get()
                                    },
                                    move || {
                                        scroll()
                                            .horizontal()
                                            .scrollbar(false)
                                            .w_full()
                                            .h(px(92.0))
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .gap(px(10.0))
                                                    .px(px(18.0))
                                                    .child(each(
                                                        move || resolve_detail(s).seasons,
                                                        |item| {
                                                            format!(
                                                                "srail-{}",
                                                                item.season_number
                                                            )
                                                        },
                                                        move |item, _| {
                                                            let season = item.get();
                                                            let snum = season.season_number;
                                                            let mut meta: Vec<String> = Vec::new();
                                                            if let Some(ep) = season
                                                                .episode_count
                                                                .filter(|v| *v > 0)
                                                            {
                                                                meta.push(format!("{ep} 集"));
                                                            }
                                                            if !season.air_date.trim().is_empty() {
                                                                meta.push(season.air_date.clone());
                                                            }
                                                            view()
                                                                .w(px(164.0))
                                                                .h(px(86.0))
                                                                .flex_shrink_0()
                                                                .justify_between()
                                                                .rounded(px(12.0))
                                                                .border_1()
                                                                .border_color(move || {
                                                                    if s.detail_season.get() == snum
                                                                    {
                                                                        rgb(ACCENT)
                                                                    } else {
                                                                        rgba(0xffffff1a)
                                                                    }
                                                                })
                                                                .bg(rgba(0xffffff0f))
                                                                .p(px(10.0))
                                                                .active(|style| style.opacity(0.75))
                                                                .on_press(move || {
                                                                    let next = season_switch_req
                                                                        .get()
                                                                        .0
                                                                        .wrapping_add(1);
                                                                    season_switch_req
                                                                        .set((next, snum));
                                                                })
                                                                .child(
                                                                    view()
                                                                        .gap(px(2.0))
                                                                        .child(
                                                                            text(if season
                                                                                .name
                                                                                .trim()
                                                                                .is_empty()
                                                                            {
                                                                                format!(
                                                                                    "第 {snum} 季"
                                                                                )
                                                                            } else {
                                                                                season.name.clone()
                                                                            })
                                                                            .number_of_lines(1u32)
                                                                            .text_size(px(13.0))
                                                                            .font_weight(
                                                                                FontWeight::SEMIBOLD,
                                                                            )
                                                                            .text_color(rgb(
                                                                                0xffffff,
                                                                            )),
                                                                        )
                                                                        .child(
                                                                            text(meta.join(" · "))
                                                                                .number_of_lines(
                                                                                    1u32,
                                                                                )
                                                                                .text_size(px(11.0))
                                                                                .text_color(rgba(
                                                                                    0xffffff88,
                                                                                )),
                                                                        ),
                                                                )
                                                                .child(
                                                                    view()
                                                                        .flex_row()
                                                                        .justify_end()
                                                                        .child(
                                                                            view()
                                                                                .px(px(9.0))
                                                                                .py(px(3.0))
                                                                                .rounded(px(999.0))
                                                                                .bg(rgba(
                                                                                    0x10b98133,
                                                                                ))
                                                                                .active(|style| {
                                                                                    style.opacity(
                                                                                        0.75,
                                                                                    )
                                                                                })
                                                                                .on_press(
                                                                                    move || {
                                                                                        s.detail_season
                                                                                            .set(
                                                                                                snum.max(
                                                                                                    1,
                                                                                                ),
                                                                                            );
                                                                                        submit_detail_subscribe(s);
                                                                                    },
                                                                                )
                                                                                .child(
                                                                                    text("订阅")
                                                                                        .text_size(
                                                                                            px(10.0),
                                                                                        )
                                                                                        .font_weight(
                                                                                            FontWeight::SEMIBOLD,
                                                                                        )
                                                                                        .text_color(
                                                                                            rgb(0x6ee7b7),
                                                                                        ),
                                                                                ),
                                                                        ),
                                                                )
                                                        },
                                                    )),
                                            )
                                    },
                                ))
                                // Expandable Full Seasons List ("全部分季")
                                .child(when(
                                    move || all_seasons_expanded.get(),
                                    move || {
                                        glass_dark_card(
                                            view()
                                                .mx(px(18.0))
                                                .rounded(px(20.0))
                                                .px(px(14.0))
                                                .py(px(8.0)),
                                        )
                                            .child(each(
                                                move || resolve_detail(s).seasons,
                                                |item| {
                                                    format!("season-info-{}", item.season_number)
                                                },
                                                move |item, _| {
                                                    let season = item.get();
                                                    let snum = season.season_number;
                                                    let mut meta_parts: Vec<String> = Vec::new();
                                                    if let Some(ep) =
                                                        season.episode_count.filter(|v| *v > 0)
                                                    {
                                                        meta_parts.push(format!("{ep} 集"));
                                                    }
                                                    if !season.air_date.trim().is_empty() {
                                                        meta_parts.push(season.air_date.clone());
                                                    }
                                                    let meta = meta_parts.join(" · ");
                                                    let mut row = view()
                                                        .gap(px(4.0))
                                                        .py(px(9.0))
                                                        .border_t_1()
                                                        .border_t_color(rgba(0xffffff12))
                                                        .child(
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(8.0))
                                                                .child(
                                                                    view()
                                                                        .flex_1()
                                                                        .gap(px(2.0))
                                                                        .child(
                                                                            text(if season
                                                                                .name
                                                                                .trim()
                                                                                .is_empty()
                                                                            {
                                                                                format!(
                                                                                    "第 {snum} 季"
                                                                                )
                                                                            } else {
                                                                                season.name.clone()
                                                                            })
                                                                            .text_size(px(13.0))
                                                                            .font_weight(
                                                                                FontWeight::SEMIBOLD,
                                                                            )
                                                                            .text_color(rgb(
                                                                                0xffffff,
                                                                            )),
                                                                        )
                                                                        .child(
                                                                            text(meta)
                                                                                .text_size(px(11.0))
                                                                                .text_color(rgba(
                                                                                    0xffffff80,
                                                                                )),
                                                                        ),
                                                                )
                                                                .child(
                                                                    view()
                                                                        .px(px(11.0))
                                                                        .py(px(5.0))
                                                                        .rounded(px(999.0))
                                                                        .bg(rgba(0x10b98133))
                                                                        .active(|style| {
                                                                            style.opacity(0.75)
                                                                        })
                                                                        .on_press(move || {
                                                                            s.detail_season
                                                                                .set(snum.max(1));
                                                                            submit_detail_subscribe(
                                                                                s,
                                                                            );
                                                                        })
                                                                        .child(
                                                                            text("订阅")
                                                                                .text_size(px(11.0))
                                                                                .font_weight(
                                                                                    FontWeight::SEMIBOLD,
                                                                                )
                                                                                .text_color(rgb(
                                                                                    0x6ee7b7,
                                                                                )),
                                                                        ),
                                                                ),
                                                        );
                                                    if !season.overview.trim().is_empty() {
                                                        row = row.child(
                                                            text(season.overview)
                                                                .number_of_lines(2u32)
                                                                .text_size(px(11.0))
                                                                .line_height(px(17.0))
                                                                .text_color(rgba(0xffffff99)),
                                                        );
                                                    }
                                                    row
                                                },
                                            ))
                                    },
                                ))
                        },
                    ))
                    // 5. Crew (Director / Creator / Writer / Producer, with directors fallback)
                    .child(when(
                        move || !resolve_detail(s).crew.is_empty(),
                        move || {
                            view()
                                .px(px(18.0))
                                .gap(px(10.0))
                                .child(
                                    text("主创团队")
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(8.0))
                                        .child(each(
                                            move || resolve_detail(s).crew,
                                            |p| format!("crew|{}|{}", p.name, p.role),
                                            move |p_sig, _| {
                                                let person = p_sig.get();
                                                let mut avatar = view()
                                                    .w(px(30.0))
                                                    .h(px(30.0))
                                                    .flex_shrink_0()
                                                    .rounded(px(999.0))
                                                    .overflow_hidden()
                                                    .bg(rgba(0xffffff1f))
                                                    .items_center()
                                                    .justify_center();
                                                if let Some(url) =
                                                    image_url(person.avatar.as_deref())
                                                {
                                                    avatar = avatar.child(
                                                        image(url)
                                                            .w(px(30.0))
                                                            .h(px(30.0))
                                                            .object_fit(ResizeMode::Cover),
                                                    );
                                                } else {
                                                    avatar = avatar.child(
                                                        text(person_initial(&person.name))
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgba(0xffffffcc)),
                                                    );
                                                }
                                                glass_dark_card(
                                                    view()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .pl(px(8.0))
                                                        .pr(px(12.0))
                                                        .py(px(7.0))
                                                        .rounded(px(16.0)),
                                                )
                                                .child(avatar)
                                                .child(
                                                    view()
                                                        .gap(px(1.0))
                                                        .child(
                                                            text(person.role)
                                                                .number_of_lines(1u32)
                                                                .text_size(px(10.0))
                                                                .text_color(rgba(0xffffff88)),
                                                        )
                                                        .child(
                                                            text(person.name)
                                                                .number_of_lines(1u32)
                                                                .text_size(px(13.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(0xffffff)),
                                                        ),
                                                )
                                            },
                                        )),
                                )
                        },
                    ))
                    // 6. Cast Horizontal Portrait Rail (exact match to IMG_1847 & MoviePilot V3)
                    .child(when(
                        move || !resolve_detail(s).credits.is_empty(),
                        move || {
                            view()
                                .gap(px(10.0))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .px(px(18.0))
                                        .child(
                                            text("演员阵容")
                                                .text_size(px(17.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xffffff)),
                                        )
                                        .child(
                                            text(move || {
                                                format!("共 {} 人", resolve_detail(s).credits.len())
                                            })
                                            .text_size(px(12.0))
                                            .text_color(rgba(0xffffff78)),
                                        ),
                                )
                                .child(
                                    scroll()
                                        .horizontal()
                                        .scrollbar(false)
                                        .w_full()
                                        .h(px(134.0))
                                        .child(
                                            view()
                                                .flex_row()
                                                .gap(px(10.0))
                                                .px(px(18.0))
                                                .child(each(
                                                    move || resolve_detail(s).credits,
                                                    |p| format!("credit|{}|{}|{}", p.kind, p.name, p.role),
                                                    move |p_sig, _| {
                                                        let person = p_sig.get();
                                                        let mut avatar_box = view()
                                                            .w(px(80.0))
                                                            .h(px(80.0))
                                                            .rounded(px(14.0))
                                                            .overflow_hidden()
                                                            .bg(rgba(0xffffff14))
                                                            .items_center()
                                                            .justify_center();
                                                        if let Some(url) =
                                                            image_url(person.avatar.as_deref())
                                                        {
                                                            avatar_box = avatar_box.child(
                                                                image(url)
                                                                    .w(px(80.0))
                                                                    .h(px(80.0))
                                                                    .object_fit(ResizeMode::Cover),
                                                            );
                                                        } else {
                                                            avatar_box = avatar_box.child(
                                                                text(person_initial(&person.name))
                                                                    .text_size(px(24.0))
                                                                    .font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgba(0xffffff88)),
                                                            );
                                                        }
                                                        view()
                                                            .w(px(80.0))
                                                            .flex_shrink_0()
                                                            .items_center()
                                                            .gap(px(4.0))
                                                            .child(avatar_box)
                                                            .child(
                                                                text(person.name)
                                                                    .number_of_lines(1u32)
                                                                    .text_center()
                                                                    .text_size(px(12.0))
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(rgb(0xffffff)),
                                                            )
                                                            .child(
                                                                text(person.role)
                                                                    .number_of_lines(1u32)
                                                                    .text_center()
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgba(0xffffff78)),
                                                            )
                                                    },
                                                )),
                                        ),
                                )
                        },
                    ))
                    // 6. Detailed Media Specs Card ("详细信息")
                    .child(when(
                        move || {
                            let info = resolve_detail(s);
                            !info.studios.is_empty()
                                || !info.countries.is_empty()
                                || !info.languages.is_empty()
                                || !info.release_date.trim().is_empty()
                                || info.runtime.is_some_and(|v| v > 0)
                                || !info.status.trim().is_empty()
                                || !info.imdb_id.trim().is_empty()
                                || !info.douban_id.trim().is_empty()
                                || info.tmdb_id.is_some()
                        },
                        move || {
                            glass_dark_card(
                                view()
                                    .mx(px(18.0))
                                    .rounded(px(20.0))
                                    .px(px(16.0))
                                    .py(px(14.0))
                                    .gap(px(4.0)),
                            )
                                .child(
                                    text("详细信息")
                                        .pb(px(4.0))
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff)),
                                )
                                .child(each(
                                    move || {
                                        let info = resolve_detail(s);
                                        let is_tv = detail_is_tv(&info);
                                        let mut rows: Vec<(&'static str, String)> = Vec::new();
                                        if !info.original_title.trim().is_empty() {
                                            rows.push(("原名", info.original_title));
                                        }
                                        if !info.release_date.trim().is_empty() {
                                            rows.push((
                                                if is_tv { "首播日期" } else { "上映日期" },
                                                info.release_date,
                                            ));
                                        } else if !info.year.trim().is_empty() {
                                            rows.push(("年份", info.year));
                                        }
                                        if !info.studios.is_empty() {
                                            rows.push(("出品 / 制片", info.studios.join(" · ")));
                                        }
                                        if !info.countries.is_empty() {
                                            rows.push(("国家 / 地区", info.countries.join(" · ")));
                                        }
                                        if !info.languages.is_empty() {
                                            rows.push(("语言", info.languages.join(" · ")));
                                        } else if !info.original_language.trim().is_empty() {
                                            rows.push(("原声语言", info.original_language));
                                        }
                                        if let Some(rt) = info.runtime.filter(|v| *v > 0) {
                                            rows.push((
                                                if is_tv { "单集片长" } else { "片长" },
                                                format!("{rt} 分钟"),
                                            ));
                                        }
                                        if is_tv {
                                            let mut scale: Vec<String> = Vec::new();
                                            if let Some(sc) =
                                                info.number_of_seasons.filter(|v| *v > 0)
                                            {
                                                scale.push(format!("共 {sc} 季"));
                                            }
                                            if let Some(ep) =
                                                info.number_of_episodes.filter(|v| *v > 0)
                                            {
                                                scale.push(format!("{ep} 集"));
                                            }
                                            if !scale.is_empty() {
                                                rows.push(("剧集规模", scale.join(" · ")));
                                            }
                                        }
                                        if !info.status.trim().is_empty() {
                                            rows.push(("播出状态", info.status));
                                        }
                                        rows
                                    },
                                    |(k, v)| format!("spec|{k}|{v}"),
                                    move |pair, _| {
                                        let (k, v) = pair.get();
                                        detail_spec_row(k, v)
                                    },
                                ))
                                .child(isolated(when(
                                    move || {
                                        let info = resolve_detail(s);
                                        effective_tmdb_id(&info).is_some()
                                            || !info.imdb_id.trim().is_empty()
                                            || !info.douban_id.trim().is_empty()
                                    },
                                    move || {
                                        view()
                                            .flex_row()
                                            .items_start()
                                            .justify_between()
                                            .gap(px(12.0))
                                            .py(px(7.0))
                                            .border_t_1()
                                            .border_t_color(rgba(0xffffff12))
                                            .child(
                                                text("外部链接")
                                                    .flex_shrink_0()
                                                    .pt(px(2.0))
                                                    .text_size(px(12.0))
                                                    .text_color(rgba(0xffffff80)),
                                            )
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .justify_end()
                                                    .gap(px(6.0))
                                                    .child(when(
                                                        move || {
                                                            effective_tmdb_id(&resolve_detail(s))
                                                                .is_some()
                                                        },
                                                        move || {
                                                            view()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .rounded(px(6.0))
                                                                .border_1()
                                                                .border_color(rgba(0xfbbf2438))
                                                                .bg(rgba(0xfbbf241e))
                                                                .on_press(move || {
                                                                    let info = resolve_detail(s);
                                                                    if let Some(tid) =
                                                                        effective_tmdb_id(&info)
                                                                    {
                                                                        copy_external_link(
                                                                            &tmdb_external_url(
                                                                                tid,
                                                                                &info.media_type,
                                                                            ),
                                                                            "已复制 TMDB 链接，粘贴到浏览器打开",
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        let tid = effective_tmdb_id(
                                                                            &resolve_detail(s),
                                                                        )
                                                                        .unwrap_or_default();
                                                                        format!("TMDB #{tid} ↗")
                                                                    })
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(0xfcd34d)),
                                                                )
                                                        },
                                                    ))
                                                    .child(when(
                                                        move || {
                                                            !resolve_detail(s)
                                                                .imdb_id
                                                                .trim()
                                                                .is_empty()
                                                        },
                                                        move || {
                                                            view()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .rounded(px(6.0))
                                                                .border_1()
                                                                .border_color(rgba(0xf59e0b44))
                                                                .bg(rgba(0xf59e0b1e))
                                                                .on_press(move || {
                                                                    let imdb_id =
                                                                        resolve_detail(s).imdb_id;
                                                                    if !imdb_id.trim().is_empty() {
                                                                        copy_external_link(
                                                                            &imdb_external_url(
                                                                                &imdb_id,
                                                                            ),
                                                                            "已复制 IMDb 链接，粘贴到浏览器打开",
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        format!(
                                                                            "IMDb {} ↗",
                                                                            resolve_detail(s)
                                                                                .imdb_id
                                                                        )
                                                                    })
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(0xfde68a)),
                                                                )
                                                        },
                                                    ))
                                                    .child(when(
                                                        move || {
                                                            !resolve_detail(s)
                                                                .douban_id
                                                                .trim()
                                                                .is_empty()
                                                        },
                                                        move || {
                                                            view()
                                                                .px(px(8.0))
                                                                .py(px(3.0))
                                                                .rounded(px(6.0))
                                                                .border_1()
                                                                .border_color(rgba(0x10b98144))
                                                                .bg(rgba(0x10b9811e))
                                                                .on_press(move || {
                                                                    let douban_id =
                                                                        resolve_detail(s).douban_id;
                                                                    if !douban_id.trim().is_empty() {
                                                                        copy_external_link(
                                                                            &douban_external_url(
                                                                                &douban_id,
                                                                            ),
                                                                            "已复制豆瓣链接，粘贴到浏览器打开",
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        format!(
                                                                            "豆瓣 {} ↗",
                                                                            resolve_detail(s)
                                                                                .douban_id
                                                                        )
                                                                    })
                                                                    .text_size(px(11.0))
                                                                    .text_color(rgb(0x6ee7b7)),
                                                                )
                                                        },
                                                    )),
                                            )
                                    },
                                )))
                        },
                    )),
            ),
        )
}

// ---------- Subscriptions screen ----------

fn format_subscription_state(raw: &str) -> Option<(String, u32, u32)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mapped = match trimmed.to_ascii_uppercase().as_str() {
        "R" | "RUNNING" | "ACTIVE" => ("订阅中", ACCENT_SOFT, ACCENT_DARK),
        "N" | "NEW" => ("未开始", 0xeff6ff, 0x2563eb),
        "P" | "PENDING" => ("待定", 0xfffbeb, 0xb45309),
        "S" | "STOPPED" | "PAUSED" | "SUSPENDED" => ("已暂停", 0xf3f4f6, 0x4b5563),
        "C" | "COMPLETED" | "DONE" => ("已入库", ACCENT_SOFT, ACCENT_DARK),
        _ => return Some((trimmed.to_owned(), ACCENT_SOFT, ACCENT_DARK)),
    };
    Some((String::from(mapped.0), mapped.1, mapped.2))
}

fn subscription_state_badge(
    label: String,
    bg_hex: u32,
    fg_hex: u32,
    px_pad: f32,
    py_pad: f32,
) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .px(px(px_pad))
        .py(px(py_pad))
        .rounded(px(999.0))
        .bg(rgb(bg_hex))
        .child(
            text(label)
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(fg_hex)),
        )
}

fn subscription_key(item: &Subscription) -> String {
    format!(
        "{:?}|{}|{}|{}|{:?}|{:?}",
        item.id, item.state, item.last_update, item.date, item.total_episode, item.lack_episode
    )
}

fn is_completed_subscription(sub: &Subscription) -> bool {
    let st = sub.state.trim();
    st.eq_ignore_ascii_case("C")
        || st.eq_ignore_ascii_case("COMPLETED")
        || st.eq_ignore_ascii_case("DONE")
}

fn subscriptions_subtitle(s: State) -> String {
    let active = s.subs_total.get().max(s.subs.get().len() as i64);
    let done = s
        .subs_history_total
        .get()
        .max(s.subs_history.get().len() as i64);
    if !s.subs_history_unsupported.get() && (done > 0 || !s.subs_history_loading.get()) {
        format!("追更中 {active} · 已入库 {done}")
    } else {
        format!("共 {active} 部订阅")
    }
}

fn subs_segment_button(
    s: State,
    tab_value: &'static str,
    label: impl Fn() -> String + 'static,
    badge_count: impl Fn() -> i64 + Clone + 'static,
) -> impl IntoElement {
    let badge_show = badge_count.clone();
    view()
        .flex_1()
        .h(px(34.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .rounded(px(999.0))
        .bg(move || {
            if s.subs_tab.get() == tab_value {
                rgb(CARD)
            } else {
                rgba(0x00000000)
            }
        })
        .style_when(move || s.subs_tab.get() == tab_value, |st| st.shadow_xs())
        .on_press(move || switch_subs_tab(s, tab_value))
        .child(
            text(label)
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if s.subs_tab.get() == tab_value {
                        rgb(TEXT)
                    } else {
                        rgb(MUTED)
                    }
                }),
        )
        .child(when(
            move || badge_show() > 0,
            move || {
                let badge_text = badge_count.clone();
                view()
                    .px(px(6.0))
                    .py(px(1.0))
                    .rounded(px(999.0))
                    .bg(rgb(0xef4444))
                    .child(
                        text(move || {
                            let n = badge_text();
                            if n > 99 {
                                String::from("99+")
                            } else {
                                format!("+{n}")
                            }
                        })
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                    )
            },
        ))
}

fn subs_scope_button(s: State, scope_value: &'static str, label: &'static str) -> impl IntoElement {
    view()
        .h(px(34.0))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .bg(move || {
            if s.subs_scope.get() == scope_value {
                rgb(CARD)
            } else {
                rgba(0x00000000)
            }
        })
        .style_when(move || s.subs_scope.get() == scope_value, |st| st.shadow_xs())
        .on_press(move || switch_subs_scope(s, scope_value))
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if s.subs_scope.get() == scope_value {
                        rgb(ACCENT_DARK)
                    } else {
                        rgb(MUTED)
                    }
                }),
        )
}

fn subscriptions_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(10.0))
                .child(
                    view()
                        .flex_1()
                        .gap(px(3.0))
                        .child(
                            text(move || {
                                if s.subs_scope.get() == "all" {
                                    "全站订阅"
                                } else {
                                    "我的订阅"
                                }
                            })
                            .text_size(px(24.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT)),
                        )
                        .child(
                            text(move || subscriptions_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(12.0))
                                .text_color(rgb(MUTED)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            glass_secondary_pill(
                                view()
                                    .h(px(36.0))
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.0))
                                    .px(px(12.0)),
                            )
                            .on_press(move || toggle_subs_view(s))
                            .child(when(
                                move || s.subs_grid.get(),
                                move || icon_img("asset:/icons/layout-list.png", 13.0),
                            ))
                            .child(when(
                                move || !s.subs_grid.get(),
                                move || icon_img("asset:/icons/layout-grid.png", 13.0),
                            ))
                            .child(
                                text(move || {
                                    if s.subs_grid.get() {
                                        "列表视图"
                                    } else {
                                        "网格视图"
                                    }
                                })
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(TEXT)),
                            ),
                        )
                        .child(refresh_icon_button(move || refresh_all_subscriptions(s)))
                        .child(search_icon_button(move || open_search(s))),
                ),
        )
        // Segmented controls: (追更中 | 已入库) + (我的 | 全部)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(18.0))
                .pb(px(10.0))
                .child(
                    view()
                        .flex_1()
                        .flex_row()
                        .p(px(3.0))
                        .rounded(px(999.0))
                        .bg(rgb(0xe8edf3))
                        .child(subs_segment_button(
                            s,
                            "active",
                            move || {
                                let n = s.subs_total.get().max(s.subs.get().len() as i64);
                                format!("追更中 {n}")
                            },
                            || 0,
                        ))
                        .child(subs_segment_button(
                            s,
                            "completed",
                            move || {
                                let n = s
                                    .subs_history_total
                                    .get()
                                    .max(s.subs_history.get().len() as i64);
                                if s.subs_history_unsupported.get() {
                                    String::from("已入库")
                                } else {
                                    format!("已入库 {n}")
                                }
                            },
                            move || {
                                if s.subs_scope.get() == "mine" {
                                    s.subs_history_unseen.get()
                                } else {
                                    0
                                }
                            },
                        )),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .flex_row()
                        .p(px(3.0))
                        .rounded(px(999.0))
                        .bg(rgb(0xe8edf3))
                        .child(subs_scope_button(s, "mine", "我的"))
                        .child(subs_scope_button(s, "all", "全部")),
                ),
        )
        .child(isolated(when(
            move || s.subs_scope_unsupported.get() && s.subs_scope.get() == "mine",
            move || {
                view()
                    .mx(px(18.0))
                    .mb(px(8.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(rgba(0xf59e0b55))
                    .bg(rgba(0xf59e0b1a))
                    .px(px(12.0))
                    .py(px(8.0))
                    .child(
                        text("服务端插件版本过旧，暂未启用个人订阅隔离（当前为全站订阅）。请在 MoviePilot 将「公众号订阅」升级至 v1.0.9+。")
                            .text_size(px(12.0))
                            .text_color(rgb(0xb45309)),
                    )
            },
        )))
        .child(isolated(when(
            move || s.subs_tab.get() == "active",
            move || error_banner(s.subs_error, move || load_subscriptions(s)),
        )))
        .child(isolated(when(
            move || s.subs_tab.get() == "completed",
            move || error_banner(s.subs_history_error, move || load_subscription_history(s)),
        )))
        .child(isolated(when(
            move || {
                (s.subs_tab.get() == "active" && s.subs_loading.get() && s.subs.get().is_empty())
                    || (s.subs_tab.get() == "completed"
                        && s.subs_history_loading.get()
                        && s.subs_history.get().is_empty())
            },
            move || loading_hint("正在读取订阅…"),
        )))
        .child(
            scroll()
                .flex_1()
                .on_scroll(move |ev: &ScrollEvent| {
                    if !is_near_scroll_bottom(ev) {
                        return;
                    }
                    if s.subs_tab.get() == "completed" {
                        load_more_subscription_history(s);
                    } else {
                        load_more_subscriptions(s);
                    }
                })
                .child(
                view()
                    .px(px(18.0))
                    .pb(px(116.0))
                    .gap(px(10.0))
                    // Actionable new-arrivals banner on active tab when completed items arrived
                    .child(when(
                        move || {
                            s.subs_scope.get() == "mine"
                                && s.subs_tab.get() == "active"
                                && s.subs_history_unseen.get() > 0
                        },
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .rounded(px(16.0))
                                .border_1()
                                .border_color(rgba(0x10b98138))
                                .bg(rgba(0x10b98114))
                                .px(px(14.0))
                                .py(px(10.0))
                                .on_press(move || switch_subs_tab(s, "completed"))
                                .child(
                                    text(move || {
                                        format!(
                                            "最近有 {} 部订阅已完成入库",
                                            s.subs_history_unseen.get()
                                        )
                                    })
                                    .flex_1()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(ACCENT_DARK)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(2.0))
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(999.0))
                                        .bg(rgb(0x059669))
                                        .child(
                                            text("查看已入库")
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xffffff)),
                                        ),
                                )
                        },
                    ))
                    // Active subscriptions tab body
                    .child(when(
                        move || s.subs_tab.get() == "active",
                        move || {
                            view()
                                .gap(px(10.0))
                                .child(when(
                                    move || {
                                        !s.subs_loading.get()
                                            && s.subs.get().is_empty()
                                            && s.subs_error.get().trim().is_empty()
                                    },
                                    move || {
                                        view()
                                            .items_center()
                                            .child(empty_state(
                                                "🍿",
                                                "当前没有追更中的订阅",
                                                "已入库的影片可切换到上方「已入库」查看，或去搜索添加新订阅。",
                                            ))
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        glass_primary_pill(
                                                            view()
                                                                .h(px(42.0))
                                                                .px(px(22.0))
                                                                .items_center()
                                                                .justify_center(),
                                                        )
                                                        .on_press(move || open_search(s))
                                                        .child(
                                                            text("去搜索")
                                                                .text_size(px(14.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(0xffffff)),
                                                        ),
                                                    )
                                                    .child(when(
                                                        move || s.subs_scope.get() == "mine",
                                                        move || {
                                                            glass_secondary_pill(
                                                                view()
                                                                    .h(px(42.0))
                                                                    .px(px(18.0))
                                                                    .items_center()
                                                                    .justify_center(),
                                                            )
                                                            .on_press(move || {
                                                                switch_subs_scope(s, "all")
                                                            })
                                                            .child(
                                                                text("看全站订阅")
                                                                    .text_size(px(13.0))
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(rgb(TEXT)),
                                                            )
                                                        },
                                                    )),
                                            )
                                    },
                                ))
                                .child(when(
                                    move || s.subs_grid.get(),
                                    move || {
                                        view().gap(px(16.0)).child(each(
                                            move || three_col_rows(s.subs.get()),
                                            |row| three_col_key(row, subscription_key),
                                            move |row, _| {
                                                let (first, second, third) = row.get();
                                                view()
                                                    .flex_row()
                                                    .gap(px(10.0))
                                                    .child(
                                                        view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, first)),
                                                    )
                                                    .child(match second {
                                                        Some(item) => view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, item)),
                                                        None => view().flex_1().min_w(px(0.0)),
                                                    })
                                                    .child(match third {
                                                        Some(item) => view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, item)),
                                                        None => view().flex_1().min_w(px(0.0)),
                                                    })
                                            },
                                        ))
                                    },
                                ))
                                .child(when(
                                    move || !s.subs_grid.get(),
                                    move || {
                                        view().gap(px(10.0)).child(each(
                                            move || s.subs.get(),
                                            subscription_key,
                                            move |item, _| subscription_card(s, item.get()),
                                        ))
                                    },
                                ))
                                .child(load_more_footer(
                                    s.subs_has_more,
                                    s.subs_loading_more,
                                    move || s.subs.get().len(),
                                    move || load_more_subscriptions(s),
                                ))
                        },
                    ))
                    // Completed (已入库) subscriptions tab body
                    .child(when(
                        move || s.subs_tab.get() == "completed",
                        move || {
                            view()
                                .gap(px(10.0))
                                .child(when(
                                    move || s.subs_history_unsupported.get(),
                                    move || {
                                        empty_state(
                                            "⬆️",
                                            "请更新后端插件",
                                            "当前 MoviePilot 后端插件暂不支持已入库历史，请升级 WechatSubscribe 插件至 v1.0.7 及以上版本。",
                                        )
                                    },
                                ))
                                .child(when(
                                    move || {
                                        !s.subs_history_unsupported.get()
                                            && !s.subs_history_loading.get()
                                            && s.subs_history.get().is_empty()
                                            && s.subs_history_error.get().trim().is_empty()
                                    },
                                    move || {
                                        empty_state(
                                            "✅",
                                            "暂无已入库记录",
                                            "订阅的电影或剧集完成整理入库后会自动展示在这里。",
                                        )
                                    },
                                ))
                                .child(when(
                                    move || {
                                        !s.subs_history_unsupported.get() && s.subs_grid.get()
                                    },
                                    move || {
                                        view().gap(px(16.0)).child(each(
                                            move || three_col_rows(s.subs_history.get()),
                                            |row| three_col_key(row, subscription_key),
                                            move |row, _| {
                                                let (first, second, third) = row.get();
                                                view()
                                                    .flex_row()
                                                    .gap(px(10.0))
                                                    .child(
                                                        view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, first)),
                                                    )
                                                    .child(match second {
                                                        Some(item) => view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, item)),
                                                        None => view().flex_1().min_w(px(0.0)),
                                                    })
                                                    .child(match third {
                                                        Some(item) => view()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .child(subscription_grid_card(s, item)),
                                                        None => view().flex_1().min_w(px(0.0)),
                                                    })
                                            },
                                        ))
                                    },
                                ))
                                .child(when(
                                    move || {
                                        !s.subs_history_unsupported.get() && !s.subs_grid.get()
                                    },
                                    move || {
                                        view().gap(px(10.0)).child(each(
                                            move || s.subs_history.get(),
                                            subscription_key,
                                            move |item, _| subscription_card(s, item.get()),
                                        ))
                                    },
                                ))
                                .child(load_more_footer(
                                    s.subs_history_has_more,
                                    s.subs_history_loading_more,
                                    move || s.subs_history.get().len(),
                                    move || load_more_subscription_history(s),
                                ))
                        },
                    )),
            ),
        )
}

fn subscription_grid_card(s: State, sub: Subscription) -> impl IntoElement {
    let completed = is_completed_subscription(&sub);
    let title = if sub.name.trim().is_empty() {
        String::from("未命名订阅")
    } else {
        sub.name.clone()
    };
    let subtitle = if completed {
        let date_short = short_date_text(&sub.date);
        if !date_short.is_empty() {
            format!("入库 {date_short}")
        } else if let Some(total) = sub.total_episode.filter(|v| *v > 0) {
            format!("全 {total} 集")
        } else {
            sub.year.clone()
        }
    } else {
        let progress = match (sub.total_episode, sub.lack_episode) {
            (Some(total), Some(lack)) if total > 0 => {
                format!("已入库 {}/{} 集", (total - lack).max(0), total)
            }
            (Some(total), _) if total > 0 => format!("目标 {total} 集"),
            (_, Some(lack)) if lack > 0 => format!("还差 {lack} 集"),
            _ => String::new(),
        };
        if !progress.is_empty() {
            progress
        } else {
            let mut parts: Vec<String> = Vec::new();
            if !sub.year.trim().is_empty() {
                parts.push(sub.year.clone());
            }
            if sub.media_type == "电视剧" {
                if let Some(season) = sub.season {
                    parts.push(format!("第 {season} 季"));
                } else {
                    parts.push(sub.media_type.clone());
                }
            } else if !sub.media_type.trim().is_empty() {
                parts.push(sub.media_type.clone());
            }
            parts.join(" · ")
        }
    };

    let score = vote_short(sub.vote);
    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(sub.poster.as_deref(), &title));
    if let Some((label, bg, fg)) = format_subscription_state(&sub.state) {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgb(bg))
                .child(
                    text(label)
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(fg)),
                ),
        );
    }
    if sub.my_subscribed && s.subs_scope.get() == "all" {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .bottom(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgba(0x059669e6))
                .child(
                    text("我的")
                        .text_size(px(9.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0xffffff)),
                ),
        );
    }
    if !score.is_empty() {
        poster_wrap = poster_wrap.child(poster_score_badge(score));
    }

    let mut info = view().gap(px(2.0)).child(
        text(title)
            .number_of_lines(1u32)
            .text_size(px(13.0))
            .line_height(px(17.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT)),
    );
    if !subtitle.is_empty() {
        info = info.child(
            text(subtitle)
                .number_of_lines(1u32)
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_color(if completed { rgb(ACCENT_DARK) } else { rgb(MUTED) }),
        );
    }

    let sub_for_press = sub.clone();
    view()
        .gap(px(6.0))
        .on_press(move || open_subscription_detail(s, sub_for_press.clone()))
        .child(poster_wrap)
        .child(info)
}

fn subscription_card(s: State, sub: Subscription) -> impl IntoElement {
    let completed = is_completed_subscription(&sub);
    let mut meta_parts: Vec<String> = Vec::new();
    if !sub.year.trim().is_empty() {
        meta_parts.push(sub.year.clone());
    }
    meta_parts.push(if sub.media_type.trim().is_empty() {
        String::from("未知")
    } else {
        sub.media_type.clone()
    });
    if sub.media_type == "电视剧" {
        if let Some(season) = sub.season {
            meta_parts.push(format!("第 {season} 季"));
        }
    }
    let meta = meta_parts.join(" · ");
    let vote = vote_text(sub.vote);

    let progress_ratio = if completed {
        None
    } else {
        match (sub.total_episode, sub.lack_episode) {
            (Some(total), Some(lack)) if total > 0 => {
                let have = (total - lack).clamp(0, total);
                Some((have, total))
            }
            _ => None,
        }
    };
    let progress = if completed {
        sub.total_episode
            .filter(|v| *v > 0)
            .map(|total| format!("全 {total} 集已入库"))
            .unwrap_or_default()
    } else {
        match (sub.total_episode, sub.lack_episode) {
            (Some(total), Some(lack)) if total > 0 => {
                format!("已入库 {}/{} 集", (total - lack).max(0), total)
            }
            (Some(total), _) if total > 0 => format!("目标 {total} 集"),
            (_, Some(lack)) if lack > 0 => format!("还差 {lack} 集"),
            _ => String::new(),
        }
    };

    let mut header_row = view().flex_row().items_start().gap(px(8.0)).child(
        text(if sub.name.is_empty() {
            String::from("未命名订阅")
        } else {
            sub.name.clone()
        })
        .flex_1()
        .number_of_lines(2u32)
        .text_size(px(15.0))
        .line_height(px(20.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT)),
    );
    if sub.my_subscribed && s.subs_scope.get() == "all" {
        header_row = header_row.child(subscription_state_badge(
            String::from("我的"),
            ACCENT_SOFT,
            ACCENT_DARK,
            7.0,
            3.0,
        ));
    }
    if let Some((label, bg, fg)) = format_subscription_state(&sub.state) {
        header_row = header_row.child(subscription_state_badge(label, bg, fg, 8.0, 3.0));
    }

    let mut meta_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(text(meta).text_size(px(11.0)).text_color(rgb(MUTED)));
    if !vote.is_empty() {
        meta_row = meta_row.child(
            text(vote)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(AMBER)),
        );
    }

    let mut info = view().flex_1().gap(px(5.0)).child(header_row).child(meta_row);

    if !progress.is_empty() {
        info = info.child(
            text(progress)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ACCENT_DARK)),
        );
    }
    if let Some((have, total)) = progress_ratio {
        let remain = (total - have).max(0);
        info = info.child(
            view()
                .w_full()
                .h(px(4.0))
                .flex_row()
                .rounded(px(999.0))
                .overflow_hidden()
                .bg(rgb(0xe2e8f0))
                .child(view().h_full().bg(rgb(0x059669)).flex_grow(have as f32))
                .child(view().h_full().flex_grow(remain as f32)),
        );
    }
    if !sub.description.trim().is_empty() {
        info = info.child(
            text(sub.description.clone())
                .number_of_lines(2u32)
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(rgb(MUTED)),
        );
    }
    let updated = if completed {
        sub.date.clone()
    } else if !sub.last_update.is_empty() {
        sub.last_update.clone()
    } else {
        sub.date.clone()
    };
    if !updated.is_empty() {
        let prefix = if completed { "入库于" } else { "更新于" };
        info = info.child(
            text(format!("{prefix} {updated}"))
                .text_size(px(11.0))
                .text_color(rgb(SUBTLE)),
        );
    }

    let sub_for_press = sub.clone();
    glass_list_card(
        view()
            .flex_row()
            .gap(px(12.0))
            .rounded(px(20.0))
            .p(px(12.0)),
    )
    .on_press(move || open_subscription_detail(s, sub_for_press.clone()))
    .child(poster_box(sub.poster.as_deref(), 72.0, 108.0))
    .child(info)
}

// ---------- Emby screen ----------

fn emby_subtitle(s: State) -> String {
    if s.emby_search_mode.get() {
        return format!("“{}”的搜索结果", s.emby_search_keyword.get());
    }
    if s.selected_server.get().is_empty() {
        return String::from("Emby 资源");
    }
    let library_id = s.selected_library.get();
    let library_name = if library_id == "latest" {
        String::from("最近入库")
    } else {
        s.emby_libraries
            .get()
            .into_iter()
            .find(|library| library.id == library_id)
            .map(|library| library.name)
            .unwrap_or_else(|| String::from("媒体库"))
    };
    format!("{} · {}", s.selected_server.get(), library_name)
}

fn emby_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(10.0))
                .child(
                    view()
                        .flex_1()
                        .gap(px(3.0))
                        .child(
                            text("媒体库")
                                .text_size(px(24.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            text(move || emby_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(12.0))
                                .text_color(rgb(MUTED)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(refresh_icon_button(move || refresh_emby(s)))
                        .child(
                            view()
                                .w(px(36.0))
                                .h(px(36.0))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .rounded(px(999.0))
                                .border_1()
                                .border_color(move || {
                                    if s.emby_search_open.get() || s.emby_search_mode.get() {
                                        rgba(0x10b98155)
                                    } else {
                                        rgba(0x0f172a16)
                                    }
                                })
                                .bg(move || {
                                    if s.emby_search_open.get() || s.emby_search_mode.get() {
                                        rgba(0x10b9811a)
                                    } else {
                                        rgb(CARD)
                                    }
                                })
                                .shadow_xs()
                                .on_press(move || {
                                    if s.emby_search_open.get() || s.emby_search_mode.get() {
                                        if s.emby_search_mode.get() {
                                            clear_emby_search(s);
                                        } else {
                                            s.emby_search_open.set(false);
                                            s.emby_query.set(String::new());
                                        }
                                    } else {
                                        s.emby_search_open.set(true);
                                    }
                                })
                                .child(icon_img("asset:/icons/search.png", 18.0)),
                        ),
                ),
        )
        .child(error_banner(s.emby_error, move || refresh_emby(s)))
        .child(isolated(when(
            move || !s.selected_server.get().is_empty(),
            move || {
                view()
                    .gap(px(6.0))
                    .pb(px(8.0))
                    .child(when(
                        move || s.emby_servers.get().len() > 1,
                        move || {
                            scroll()
                                .horizontal()
                                .scrollbar(false)
                                .w_full()
                                .h(px(40.0))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(7.0))
                                        .px(px(18.0))
                                        .py(px(2.0))
                                        .child(each(
                                            move || s.emby_servers.get(),
                                            |server| server.name.clone(),
                                            move |server, _| {
                                                let item = server.get();
                                                let name = item.name.clone();
                                                choice_chip(
                                                    item.name.clone(),
                                                    s.selected_server,
                                                    item.name.clone(),
                                                    move || select_emby_server(s, name.clone()),
                                                )
                                            },
                                        )),
                                )
                        },
                    ))
                    .child(
                        scroll()
                            .horizontal()
                            .scrollbar(false)
                            .w_full()
                            .h(px(40.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(7.0))
                                    .px(px(18.0))
                                    .py(px(2.0))
                                    .child(choice_chip(
                                        String::from("最近入库"),
                                        s.selected_library,
                                        String::from("latest"),
                                        move || {
                                            let server = s.selected_server.get();
                                            apply_emby_library(s, server, String::from("latest"));
                                        },
                                    ))
                                    .child(each(
                                        move || s.emby_libraries.get(),
                                        |library| format!("{}|{}", library.id, library.name),
                                        move |library, _| {
                                            let item = library.get();
                                            let server = s.selected_server.get();
                                            let name = item.name.clone();
                                            choice_chip(
                                                name.clone(),
                                                s.selected_library,
                                                item.id.clone(),
                                                move || {
                                                    apply_emby_library(
                                                        s,
                                                        server.clone(),
                                                        item.id.clone(),
                                                    );
                                                },
                                            )
                                        },
                                    )),
                            ),
                    )
            },
        )))
        .child(isolated(when(
            move || s.emby_search_open.get() || s.emby_search_mode.get(),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(18.0))
                    .pb(px(10.0))
                    .child(
                        glass_input_surface(
                            input()
                                .value(s.emby_query)
                                .on_change(move |text: &str| s.emby_query.set(text.to_owned()))
                                .on_submit(move |text: &str| run_emby_search(s, text.to_owned()))
                                .placeholder("在媒体库中搜索…")
                                .placeholder_color(rgb(SUBTLE))
                                .caret_color(rgb(ACCENT_DARK))
                                .text_color(rgb(TEXT))
                                .text_size(px(14.0))
                                .w_full()
                                .flex_1()
                                .h(px(44.0))
                                .px(px(16.0)),
                        ),
                )
                .child(
                    glass_primary_pill(
                        view()
                            .h(px(44.0))
                            .px(px(18.0))
                            .items_center()
                            .justify_center(),
                    )
                    .opacity(move || if s.emby_loading.get() { 0.6_f32 } else { 1.0_f32 })
                    .active(|style| style.opacity(0.82))
                        .on_press(move || {
                            let keyword = s.emby_query.get();
                            if s.emby_search_mode.get() && keyword.trim().is_empty() {
                                clear_emby_search(s);
                            } else {
                                run_emby_search(s, keyword);
                            }
                        })
                        .child(
                            text(move || {
                                if s.emby_loading.get() {
                                    String::from("查询中")
                                } else if s.emby_search_mode.get()
                                    && s.emby_query.get().trim().is_empty()
                                {
                                    String::from("返回")
                                } else {
                                    String::from("搜索")
                                }
                            })
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff)),
                        ),
                )
            },
        )))
        .child(isolated(when(
            move || s.emby_search_mode.get(),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(20.0))
                    .pb(px(8.0))
                    .child(
                        text(move || {
                            format!("在全部媒体库中搜索“{}”", s.emby_search_keyword.get())
                        })
                        .text_size(px(11.0))
                        .text_color(rgb(MUTED)),
                    )
                    .child(text_link("返回媒体库", move || clear_emby_search(s)))
            },
        )))
        .child(isolated(when(
            move || {
                s.emby_loading.get()
                    && s.emby_items.get().is_empty()
                    && s.emby_error.get().trim().is_empty()
            },
            move || {
                loading_hint(if s.emby_search_mode.get() {
                    "正在搜索 Emby…"
                } else {
                    "正在读取 Emby 媒体库…"
                })
            },
        )))
        .child(
            scroll()
                .flex_1()
                .on_scroll(move |ev: &ScrollEvent| {
                    if is_near_scroll_bottom(ev) {
                        load_more_emby(s);
                    }
                })
                .child(
                view()
                    .px(px(16.0))
                    .pb(px(102.0))
                    .gap(px(16.0))
                    .child(when(
                        move || {
                            s.emby_loaded.get()
                                && !s.emby_loading.get()
                                && s.emby_servers.get().is_empty()
                                && s.emby_error.get().trim().is_empty()
                        },
                        move || {
                            empty_state(
                                "📚",
                                "还没有可用的 Emby 媒体库",
                                "请在 MoviePilot 中配置并启用 Emby 媒体服务器后重试。",
                            )
                        },
                    ))
                    .child(when(
                        move || {
                            !s.emby_loading.get()
                                && !s.emby_search_mode.get()
                                && !s.selected_server.get().is_empty()
                                && s.emby_items.get().is_empty()
                                && s.emby_error.get().trim().is_empty()
                        },
                        move || empty_state("🍿", "这里还没有内容", "换一个媒体库看看，或刷新重试。"),
                    ))
                    .child(when(
                        move || {
                            !s.emby_loading.get()
                                && s.emby_search_mode.get()
                                && s.emby_items.get().is_empty()
                                && s.emby_error.get().trim().is_empty()
                        },
                        move || {
                            view()
                                .gap(px(10.0))
                                .items_center()
                                .child(empty_state(
                                    "🔎",
                                    "媒体库里没有找到",
                                    "换个关键词试试，也可以直接去搜片订阅。",
                                ))
                                .child(
                                    glass_primary_pill(
                                        view()
                                            .h(px(40.0))
                                            .px(px(20.0))
                                            .items_center()
                                            .justify_center(),
                                    )
                                    .active(|style| style.opacity(0.8))
                                    .on_press(move || {
                                        open_in_search(s, s.emby_search_keyword.get())
                                    })
                                    .child(
                                        text("去搜片订阅")
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xffffff)),
                                    ),
                                )
                        },
                    ))
                    .child(view().gap(px(16.0)).child(each(
                        move || three_col_rows(s.emby_items.get()),
                        |row| three_col_key(row, emby_item_key),
                        move |row, _| {
                            let (first, second, third) = row.get();
                            view()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(emby_grid_card(s, first)),
                                )
                                .child(match second {
                                    Some(item) => view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(emby_grid_card(s, item)),
                                    None => view().flex_1().min_w(px(0.0)),
                                })
                                .child(match third {
                                    Some(item) => view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(emby_grid_card(s, item)),
                                    None => view().flex_1().min_w(px(0.0)),
                                })
                        },
                    )))
                    .child(load_more_footer(
                        s.emby_has_more,
                        s.emby_loading_more,
                        move || s.emby_items.get().len(),
                        move || load_more_emby(s),
                    )),
            ),
        )
}

fn emby_item_key(item: &EmbyCard) -> String {
    format!(
        "{}|{}|{}|{:?}|{}|{}|{:?}|{:?}",
        item.item_id,
        item.server,
        item.title,
        item.image,
        item.year,
        item.media_type,
        item.season_number,
        item.episode_number
    )
}

fn localize_media_type(raw: &str) -> String {
    match raw.trim() {
        "Movie" | "movie" => String::from("电影"),
        "Series" | "series" => String::from("剧集"),
        "Episode" | "episode" => String::from("单集"),
        "Season" | "season" => String::from("季"),
        other => other.to_owned(),
    }
}

fn emby_grid_card(s: State, item: EmbyCard) -> impl IntoElement {
    let mut meta_parts: Vec<String> = Vec::new();
    if !item.year.trim().is_empty() {
        meta_parts.push(item.year.clone());
    }
    let subtitle = item.subtitle.trim();
    if !subtitle.is_empty() {
        meta_parts.push(subtitle.to_owned());
    } else {
        match (
            item.season_number.filter(|v| *v > 0),
            item.episode_number.filter(|v| *v > 0),
        ) {
            (Some(s), Some(e)) => meta_parts.push(format!("S{s}E{e}")),
            (Some(s), None) => meta_parts.push(format!("第 {s} 季")),
            (None, Some(e)) => meta_parts.push(format!("第 {e} 集")),
            (None, None) => {
                let media_label = localize_media_type(&item.media_type);
                if !media_label.is_empty() {
                    meta_parts.push(media_label);
                }
            }
        }
    }
    let meta = meta_parts.join(" · ");
    let score = vote_short(item.rating);
    let progress = item
        .played_percentage
        .or(item.percent)
        .filter(|value| *value > 0.0)
        .map(|value| format!("已看 {}%", value.round() as i64));

    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(item.image.as_deref(), &item.title));
    if let Some(progress_label) = progress {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgba(0x059669dc))
                .child(
                    text(progress_label)
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff)),
                ),
        );
    } else if item.played == Some(true) {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(5.0))
                .left(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(5.0))
                .bg(rgba(0x000000ba))
                .child(
                    text("已看")
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff)),
                ),
        );
    }
    if !score.is_empty() {
        poster_wrap = poster_wrap.child(poster_score_badge(score));
    }

    let mut info = view().gap(px(2.0)).child(
        text(item.title.clone())
            .number_of_lines(1u32)
            .text_size(px(13.0))
            .line_height(px(17.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT)),
    );
    if !meta.is_empty() {
        info = info.child(
            text(meta)
                .number_of_lines(1u32)
                .text_size(px(11.0))
                .line_height(px(15.0))
                .text_color(rgb(MUTED)),
        );
    }

    let item_for_press = item.clone();
    view()
        .gap(px(6.0))
        .active(|style| style.opacity(0.8))
        .on_press(move || open_emby_detail(s, item_for_press.clone()))
        .child(poster_wrap)
        .child(info)
}

// ---------- Search screen ----------

fn search_subtitle(s: State) -> String {
    if s.search_searched.get() {
        let total = s.search_results.get().len();
        let filter = s.search_filter.get();
        let shown = filtered_search_results(s).len();
        if filter != "all" && shown != total {
            format!("“{}” · 当前 {} / 共 {} 个结果", s.search_keyword.get(), shown, total)
        } else {
            format!("“{}” · 找到 {} 个结果", s.search_keyword.get(), total)
        }
    } else {
        String::from("输入电影或剧集片名，一键添加追更")
    }
}

fn filtered_search_results(s: State) -> Vec<Candidate> {
    let filter = s.search_filter.get();
    let items = s.search_results.get();
    match filter.as_str() {
        "movie" => items
            .into_iter()
            .filter(|item| item.media_type == "电影")
            .collect(),
        "tv" => items
            .into_iter()
            .filter(|item| item.media_type == "电视剧")
            .collect(),
        _ => items,
    }
}

fn search_hot_keywords(s: State) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in s
        .home_all
        .get()
        .into_iter()
        .chain(s.home_tv.get())
        .chain(s.home_movie.get())
    {
        let title = item.title.trim().to_owned();
        if !title.is_empty() && !out.contains(&title) {
            out.push(title);
            if out.len() >= 8 {
                break;
            }
        }
    }
    for fallback in ["三体", "沙丘", "繁花", "奥本海默", "星际穿越", "庆余年"] {
        if out.len() >= 6 {
            break;
        }
        let kw = String::from(fallback);
        if !out.contains(&kw) {
            out.push(kw);
        }
    }
    out
}

fn clean_overview_snippet(raw: &str) -> String {
    raw.trim()
        .trim_start_matches(['，', ',', '、', '。', '；', ';', '：', ':', ' '])
        .replace('\n', " ")
}

fn search_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(10.0))
                .child(header_icon_button("asset:/icons/chevron-left.png", move || {
                    close_search(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .gap(px(2.0))
                        .child(
                            text("搜索订阅")
                                .text_size(px(22.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            text(move || search_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(12.0))
                                .text_color(rgb(MUTED)),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(18.0))
                .pb(px(10.0))
                .child(
                    glass_input_surface(
                        view()
                            .flex_1()
                            .h(px(44.0))
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .pl(px(14.0))
                            .pr(px(10.0)),
                    )
                    .child(
                        view()
                            .opacity(0.45)
                            .child(icon_img("asset:/icons/search.png", 16.0)),
                    )
                    .child(
                        input()
                            .value(s.search_query)
                            .on_change(move |text: &str| s.search_query.set(text.to_owned()))
                            .on_submit(move |text: &str| run_search(s, text.to_owned()))
                            .placeholder("输入片名，例如：三体")
                            .placeholder_color(rgb(SUBTLE))
                            .caret_color(rgb(ACCENT_DARK))
                            .text_color(rgb(TEXT))
                            .text_size(px(14.0))
                            .flex_1()
                            .h(px(40.0)),
                    )
                    .child(when(
                        move || {
                            !s.search_query.get().is_empty() || s.search_searched.get()
                        },
                        move || {
                            view()
                                .w(px(22.0))
                                .h(px(22.0))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .rounded(px(999.0))
                                .bg(rgb(0xe2e8f0))
                                .on_press(move || reset_search_input(s))
                                .child(
                                    text("×")
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(MUTED)),
                                )
                        },
                    )),
                )
                .child(
                    glass_primary_pill(
                        view()
                            .h(px(44.0))
                            .px(px(18.0))
                            .items_center()
                            .justify_center(),
                    )
                    .opacity(move || if s.search_loading.get() { 0.6_f32 } else { 1.0_f32 })
                    .on_press(move || {
                        if !s.search_loading.get() {
                            run_search(s, s.search_query.get());
                        }
                    })
                    .child(
                        text(move || {
                            if s.search_loading.get() {
                                String::from("搜索中")
                            } else {
                                String::from("搜索")
                            }
                        })
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xffffff)),
                    ),
                ),
        )
        .child(isolated(when(
            move || s.search_searched.get() && !s.search_results.get().is_empty(),
            move || search_filter_bar(s),
        )))
        .child(error_banner(s.search_error, move || {
            let keyword = s.search_query.get();
            let keyword = if keyword.trim().is_empty() {
                s.search_keyword.get()
            } else {
                keyword
            };
            if !keyword.trim().is_empty() {
                run_search(s, keyword);
            }
        }))
        .child(isolated(when(
            move || s.search_loading.get() && s.search_results.get().is_empty(),
            move || loading_hint("正在搜索影视信息…"),
        )))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(116.0))
                    .gap(px(12.0))
                    .child(when(
                        move || !s.search_searched.get(),
                        move || search_discovery(s),
                    ))
                    .child(when(
                        move || {
                            s.search_searched.get()
                                && !s.search_loading.get()
                                && s.search_results.get().is_empty()
                                && s.search_error.get().trim().is_empty()
                        },
                        move || {
                            empty_state(
                                "🔎",
                                "没有找到匹配的影片",
                                "试试完整片名、英文名，或换一个关键词。",
                            )
                        },
                    ))
                    .child(when(
                        move || {
                            s.search_searched.get()
                                && !s.search_loading.get()
                                && !s.search_results.get().is_empty()
                                && filtered_search_results(s).is_empty()
                        },
                        move || {
                            empty_state(
                                "🎬",
                                "当前分类下暂无匹配结果",
                                "点击上方「全部」可查看全部搜索结果。",
                            )
                        },
                    ))
                    .child(view().gap(px(12.0)).child(each(
                        move || filtered_search_results(s),
                        |item| {
                            format!(
                                "{}|{}|{}|{}|{:?}",
                                item.media_source,
                                item.media_id,
                                item.title,
                                item.year,
                                item.poster
                            )
                        },
                        move |item, _| search_result_card(s, item.get()),
                    ))),
            ),
        )
}

fn search_filter_bar(s: State) -> impl IntoElement {
    let counts = move || {
        let items = s.search_results.get();
        let total = items.len();
        let movies = items.iter().filter(|it| it.media_type == "电影").count();
        let tvs = items.iter().filter(|it| it.media_type == "电视剧").count();
        (total, movies, tvs)
    };
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(18.0))
        .pb(px(10.0))
        .child(search_filter_pill(
            s,
            "all",
            move || format!("全部 {}", counts().0),
        ))
        .child(when(
            move || counts().1 > 0,
            move || {
                search_filter_pill(s, "movie", move || format!("电影 {}", counts().1))
            },
        ))
        .child(when(
            move || counts().2 > 0,
            move || {
                search_filter_pill(s, "tv", move || format!("电视剧 {}", counts().2))
            },
        ))
}

fn search_filter_pill(
    s: State,
    value: &'static str,
    label: impl Fn() -> String + 'static,
) -> impl IntoElement {
    view()
        .h(px(30.0))
        .px(px(13.0))
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border_1()
        .border_color(move || {
            if s.search_filter.get() == value {
                rgb(0x059669)
            } else {
                rgba(0x0f172a14)
            }
        })
        .bg(move || {
            if s.search_filter.get() == value {
                rgb(0x059669)
            } else {
                rgb(CARD)
            }
        })
        .on_press(move || s.search_filter.set(String::from(value)))
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if s.search_filter.get() == value {
                        rgb(0xffffff)
                    } else {
                        rgb(TEXT)
                    }
                }),
        )
}

fn search_discovery(s: State) -> impl IntoElement {
    view()
        .gap(px(14.0))
        .child(when(
            move || !s.search_history.get().is_empty(),
            move || {
                glass_surface(
                    view()
                        .gap(px(10.0))
                        .rounded(px(20.0))
                        .px(px(16.0))
                        .py(px(14.0)),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text("最近搜索")
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            view()
                                .px(px(6.0))
                                .py(px(2.0))
                                .on_press(move || clear_search_history(s))
                                .child(
                                    text("清空")
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(MUTED)),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(each(
                            move || s.search_history.get(),
                            |kw| kw.clone(),
                            move |kw, _| quick_search_chip(s, kw.get(), false),
                        )),
                )
            },
        ))
        .child(
            glass_surface(
                view()
                    .gap(px(10.0))
                    .rounded(px(20.0))
                    .px(px(16.0))
                    .py(px(14.0)),
            )
            .child(
                text("热门搜索")
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT)),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(each(
                        move || search_hot_keywords(s),
                        |kw| kw.clone(),
                        move |kw, _| quick_search_chip(s, kw.get(), true),
                    )),
            ),
        )
        .child(when(
            move || !s.home_all.get().is_empty(),
            move || {
                view()
                    .gap(px(10.0))
                    .child(
                        text("热门发现")
                            .px(px(2.0))
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT)),
                    )
                    .child(
                        view()
                            .gap(px(10.0))
                            .child(each(
                                move || {
                                    let top: Vec<Candidate> =
                                        s.home_all.get().into_iter().take(6).collect();
                                    three_col_rows(top)
                                },
                                |row| three_col_key(row, candidate_key),
                                move |row, _| {
                                    let (first, second, third) = row.get();
                                    view()
                                        .flex_row()
                                        .gap(px(10.0))
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(trending_grid_card(s, first)),
                                        )
                                        .child(match second {
                                            Some(item) => view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(trending_grid_card(s, item)),
                                            None => view().flex_1().min_w(px(0.0)),
                                        })
                                        .child(match third {
                                            Some(item) => view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(trending_grid_card(s, item)),
                                            None => view().flex_1().min_w(px(0.0)),
                                        })
                                },
                            )),
                    )
            },
        ))
}

fn quick_search_chip(s: State, keyword: String, accent: bool) -> impl IntoElement {
    let kw_press = keyword.clone();
    let chip = view()
        .h(px(32.0))
        .px(px(13.0))
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border_1()
        .border_color(if accent {
            rgba(0x10b98130)
        } else {
            rgba(0x0f172a12)
        })
        .bg(if accent {
            rgba(0x10b98112)
        } else {
            rgb(0xf4f6f9)
        });
    chip.on_press(move || {
        s.search_query.set(kw_press.clone());
        run_search(s, kw_press.clone());
    })
    .child(
        text(keyword)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if accent { rgb(ACCENT_DARK) } else { rgb(TEXT) }),
    )
}

fn search_result_card(s: State, candidate: Candidate) -> impl IntoElement {
    let is_tv = candidate.media_type == "电视剧";
    let season_count = candidate
        .number_of_seasons
        .unwrap_or(1)
        .clamp(1, 30);
    let selected_season = signal(1_i64);
    let show_seasons = signal(false);
    let busy = signal(false);
    let feedback = signal(String::new());
    let feedback_ok = signal(true);

    let type_label = if candidate.media_type.trim().is_empty() {
        String::from("影视")
    } else {
        candidate.media_type.clone()
    };
    let vote = vote_text(candidate.vote);
    let sub_media_id = candidate.media_id.clone();
    let sub_title = candidate.title.clone();
    let sub_media_id_global = sub_media_id.clone();
    let sub_title_global = sub_title.clone();
    let sub_media_id_btn = sub_media_id.clone();
    let sub_title_btn = sub_title.clone();
    let sub_media_id_bd = sub_media_id.clone();
    let sub_title_bd = sub_title.clone();
    let sub_media_id_bg = sub_media_id.clone();
    let sub_title_bg = sub_title.clone();
    let sub_media_id_fg = sub_media_id.clone();
    let sub_title_fg = sub_title.clone();
    let cand_my_sub = candidate.my_subscribed;
    let cand_global_sub = candidate.subscribed;

    let mut meta_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .child(
            view()
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .bg(rgb(0xf1f5f9))
                .child(
                    text(type_label)
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(MUTED)),
                ),
        );
    if !candidate.year.trim().is_empty() {
        meta_row = meta_row.child(
            text(candidate.year.clone())
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    }
    if is_tv && season_count > 1 {
        meta_row = meta_row.child(
            text(format!("共 {season_count} 季"))
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    }
    meta_row = meta_row
        .child(when(
            move || cand_my_sub || is_media_subscribed(s, &sub_media_id, &sub_title),
            move || {
                view()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded(px(6.0))
                    .bg(rgba(0x10b9811a))
                    .child(
                        text("已订阅")
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_DARK)),
                    )
            },
        ))
        .child(when(
            move || {
                let my_sub =
                    cand_my_sub || is_media_subscribed(s, &sub_media_id_global, &sub_title_global);
                cand_global_sub && !my_sub
            },
            move || {
                view()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded(px(6.0))
                    .bg(rgba(0x0284c718))
                    .child(
                        text("全站追更中")
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0x0369a1)),
                    )
            },
        ));

    let cand_for_head = candidate.clone();
    let cand_for_poster = candidate.clone();
    let cand_for_button = candidate.clone();

    let mut top_clickable = view()
        .gap(px(5.0))
        .on_press(move || open_candidate_detail(s, cand_for_head.clone()))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    text(candidate.title.clone())
                        .flex_1()
                        .number_of_lines(1u32)
                        .text_size(px(15.0))
                        .line_height(px(21.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(TEXT)),
                )
                .child(
                    view()
                        .opacity(0.4)
                        .child(icon_img("asset:/icons/chevron-right.png", 14.0)),
                ),
        )
        .child(meta_row);

    let overview = clean_overview_snippet(&candidate.overview);
    if !overview.is_empty() {
        top_clickable = top_clickable.child(
            text(overview)
                .number_of_lines(2u32)
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(rgb(MUTED)),
        );
    }

    let mut action_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .pt(px(4.0))
        .child(
            view()
                .h(px(32.0))
                .px(px(16.0))
                .items_center()
                .justify_center()
                .rounded(px(999.0))
                .border_1()
                .border_color(move || {
                    let my_sub = !(is_tv && season_count > 1)
                        && (cand_my_sub || is_media_subscribed(s, &sub_media_id_bd, &sub_title_bd));
                    if my_sub {
                        rgba(0x10b98140)
                    } else {
                        rgb(0x059669)
                    }
                })
                .bg(move || {
                    let my_sub = !(is_tv && season_count > 1)
                        && (cand_my_sub || is_media_subscribed(s, &sub_media_id_bg, &sub_title_bg));
                    if my_sub {
                        rgba(0x10b9811c)
                    } else {
                        rgb(0x059669)
                    }
                })
                .shadow_xs()
                .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
                .on_press(move || {
                    if busy.get() {
                        return;
                    }
                    let season = if is_tv {
                        Some(selected_season.get())
                    } else {
                        None
                    };
                    subscribe_candidate(
                        s,
                        cand_for_button.clone(),
                        season,
                        busy,
                        feedback,
                        feedback_ok,
                    );
                })
                .child(
                    text(move || {
                        if busy.get() {
                            return String::from("提交中…");
                        }
                        let my_sub =
                            cand_my_sub || is_media_subscribed(s, &sub_media_id_btn, &sub_title_btn);
                        if is_tv && season_count > 1 {
                            if cand_global_sub && !my_sub {
                                format!("第 {} 季加入我的订阅", selected_season.get())
                            } else {
                                format!("订阅第 {} 季", selected_season.get())
                            }
                        } else if my_sub {
                            String::from("已订阅")
                        } else if cand_global_sub {
                            String::from("加入我的订阅")
                        } else {
                            String::from("订阅")
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        let my_sub = !(is_tv && season_count > 1)
                            && (cand_my_sub
                                || is_media_subscribed(s, &sub_media_id_fg, &sub_title_fg));
                        if my_sub {
                            rgb(ACCENT_DARK)
                        } else {
                            rgb(0xffffff)
                        }
                    }),
                ),
        );

    if is_tv && season_count > 1 {
        action_row = action_row.child(
            view()
                .h(px(32.0))
                .pl(px(12.0))
                .pr(px(9.0))
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .rounded(px(999.0))
                .border_1()
                .border_color(move || {
                    if show_seasons.get() {
                        rgba(0x10b98144)
                    } else {
                        rgba(0x0f172a16)
                    }
                })
                .bg(move || {
                    if show_seasons.get() {
                        rgba(0x10b98118)
                    } else {
                        rgb(0xf8fafc)
                    }
                })
                .on_press(move || show_seasons.set(!show_seasons.get()))
                .child(
                    text(move || {
                        if show_seasons.get() {
                            String::from("收起选季")
                        } else {
                            String::from("选季")
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if show_seasons.get() {
                            rgb(ACCENT_DARK)
                        } else {
                            rgb(TEXT)
                        }
                    }),
                )
                .child(when(
                    move || show_seasons.get(),
                    move || icon_img("asset:/icons/chevron-up.png", 12.0),
                ))
                .child(when(
                    move || !show_seasons.get(),
                    move || icon_img("asset:/icons/chevron-down.png", 12.0),
                )),
        );
    }

    let mut info = view()
        .flex_1()
        .justify_between()
        .gap(px(6.0))
        .child(top_clickable)
        .child(action_row);

    if is_tv && season_count > 1 {
        info = info.child(when(
            move || show_seasons.get(),
            move || {
                view()
                    .pt(px(4.0))
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(each(
                        move || (1..=season_count).collect::<Vec<i64>>(),
                        |season| season.to_string(),
                        move |season, _| {
                            let season_number = season.get();
                            view()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .border_1()
                                .border_color(move || {
                                    if selected_season.get() == season_number {
                                        rgb(0x059669)
                                    } else {
                                        rgb(BORDER)
                                    }
                                })
                                .bg(move || {
                                    if selected_season.get() == season_number {
                                        rgb(0x059669)
                                    } else {
                                        rgb(CARD)
                                    }
                                })
                                .on_press(move || selected_season.set(season_number))
                                .child(
                                    text(format!("第 {season_number} 季"))
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || {
                                            if selected_season.get() == season_number {
                                                rgb(0xffffff)
                                            } else {
                                                rgb(TEXT)
                                            }
                                        }),
                                )
                        },
                    ))
            },
        ));
    }

    info = info.child(when(
        move || !feedback.get().trim().is_empty(),
        move || {
            text(move || feedback.get())
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if feedback_ok.get() {
                        rgb(ACCENT_DARK)
                    } else {
                        rgb(DANGER)
                    }
                })
        },
    ));

    let mut poster_wrap = view()
        .relative()
        .flex_shrink_0()
        .on_press(move || open_candidate_detail(s, cand_for_poster.clone()))
        .child(poster_box(candidate.poster.as_deref(), 86.0, 126.0));
    if !vote.is_empty() {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .left(px(5.0))
                .bottom(px(5.0))
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .bg(rgba(0x0f172acc))
                .child(
                    text(vote)
                        .text_size(px(10.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0xfbbf24)),
                ),
        );
    }

    glass_list_card(
        view()
            .flex_row()
            .gap(px(12.0))
            .rounded(px(20.0))
            .p(px(12.0)),
    )
    .child(poster_wrap)
    .child(info)
}

// ---------- Profile screen ----------

fn is_real_emby_user(user: &User) -> bool {
    let name = user.username.trim();
    !name.is_empty() && name != "已授权用户"
}

fn resolved_server_name(s: State) -> String {
    if let Some(user) = s.user.get() {
        let server = user.server.trim();
        if !server.is_empty() {
            return server.to_owned();
        }
    }
    let servers = s.emby_servers.get();
    if !servers.is_empty() {
        return servers
            .into_iter()
            .map(|server| server.name)
            .collect::<Vec<_>>()
            .join(" / ");
    }
    String::new()
}

fn profile_stat_card(
    value: impl IntoReactive<SharedString> + 'static,
    label: impl IntoReactive<SharedString> + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    glass_surface(
        view()
            .flex_1()
            .gap(px(4.0))
            .rounded(px(20.0))
            .px(px(15.0))
            .py(px(15.0)),
    )
    .active(|style| style.opacity(0.75))
    .on_press(on_press)
    .child(
        text(value)
            .text_size(px(22.0))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(TEXT)),
    )
    .child(
        text(label)
            .text_size(px(12.0))
            .text_color(rgb(MUTED)),
    )
}

fn profile_info_row(
    label: &'static str,
    value: impl IntoReactive<SharedString> + 'static,
    accent: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(9.0))
        .child(
            text(label)
                .text_size(px(13.0))
                .text_color(rgb(MUTED)),
        )
        .child(
            text(value)
                .number_of_lines(1u32)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || if accent() { rgb(ACCENT_DARK) } else { rgb(TEXT) }),
        )
}

fn wechat_account(s: State) -> impl IntoElement {
    let confirming = signal(false);
    let error = signal(String::new());
    glass_surface(
        view()
            .gap(px(10.0))
            .rounded(px(20.0))
            .px(px(16.0))
            .py(px(15.0)),
    )
    .child(
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                text("微信一键登录")
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT)),
            )
            .child(
                view()
                    .px(px(9.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .border_1()
                    .border_color(rgba(0x10b98144))
                    .bg(rgba(0xd1fae5cc))
                    .child(
                        text("已开启")
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(ACCENT_DARK)),
                    ),
            ),
    )
    .child(
        text(move || {
            if confirming.get() {
                "解除后，所有通过此关联登录的设备都会退出，下次需重新输入绑定码。"
            } else {
                "下次打开免绑定码登录；退出登录会保留微信关联。"
            }
        })
        .text_size(px(12.0))
        .line_height(px(18.0))
        .text_color(rgb(MUTED)),
    )
    .child(
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                glass_danger_pill(
                    view()
                        .h(px(34.0))
                        .px(px(14.0))
                        .items_center()
                        .justify_center(),
                )
                .active(|style| style.opacity(0.7))
                .on_press(move || {
                    if s.logout_busy.get() {
                        return;
                    }
                    if !confirming.get() {
                        confirming.set(true);
                        return;
                    }
                    s.logout_busy.set(true);
                    error.set(String::new());
                    let token = s.token.get();
                    let _ = spawn(async move {
                        match api::unlink(&token).await {
                            Ok(_) => clear_session(s),
                            Err(err) if err.unauthorized => {
                                handle_unauthorized(s, err);
                            }
                            Err(err) => {
                                s.logout_busy.set(false);
                                error.set(err.message);
                            }
                        }
                    });
                })
                .child(
                    text(move || {
                        if confirming.get() {
                            "确认解除"
                        } else {
                            "解除微信关联"
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(DANGER)),
                ),
            )
            .child(when(
                move || confirming.get(),
                move || {
                    text_link("取消", move || {
                        if !s.logout_busy.get() {
                            confirming.set(false);
                            error.set(String::new());
                        }
                    })
                },
            )),
    )
    .child(when(
        move || !error.get().is_empty(),
        move || {
            text(move || error.get())
                .text_size(px(12.0))
                .text_color(rgb(DANGER))
        },
    ))
}

fn profile_screen(s: State) -> impl IntoElement {
    cleanup(move || s.logout_busy.set(false));

    view()
        .flex_1()
        .child(page_header(
            s,
            "我的",
            move || {
                if s.profile_loading.get() {
                    String::from("正在刷新账号信息…")
                } else {
                    String::from("个人账号与授权状态")
                }
            },
            move || refresh_profile(s),
        ))
        .child(error_banner(s.profile_error, move || refresh_profile(s)))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(108.0))
                    .gap(px(12.0))
                    .child(
                        glass_surface(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .rounded(px(22.0))
                                .p(px(16.0)),
                        )
                            .child(
                                view()
                                    .h(px(54.0))
                                    .w(px(54.0))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(999.0))
                                    .border_1()
                                    .border_color(rgba(0x6ee7b799))
                                    .bg_linear_to_b()
                                    .gradient_from(rgba(0x10b981f0))
                                    .gradient_to(rgba(0x047857fa))
                                    .shadow_sm()
                                    .child(
                                        text(move || {
                                            s.user
                                                .get()
                                                .and_then(|u| {
                                                    u.username.trim().chars().next().map(|ch| {
                                                        ch.to_uppercase().collect::<String>()
                                                    })
                                                })
                                                .unwrap_or_else(|| String::from("E"))
                                        })
                                        .text_size(px(22.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff)),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .gap(px(5.0))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                text(move || {
                                                    let name = s
                                                        .user
                                                        .get()
                                                        .map(|u| u.username.trim().to_owned())
                                                        .unwrap_or_default();
                                                    if name.is_empty() {
                                                        String::from("Emby 用户")
                                                    } else {
                                                        name
                                                    }
                                                })
                                                .number_of_lines(1u32)
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(TEXT)),
                                            )
                                            .child(
                                                view()
                                                    .flex_shrink_0()
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(999.0))
                                                    .bg(move || {
                                                        if s.user
                                                            .get()
                                                            .as_ref()
                                                            .is_some_and(is_real_emby_user)
                                                        {
                                                            rgb(ACCENT_SOFT)
                                                        } else {
                                                            rgb(0xf3f4f6)
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            if s.user
                                                                .get()
                                                                .as_ref()
                                                                .is_some_and(is_real_emby_user)
                                                            {
                                                                "Emby 账号"
                                                            } else {
                                                                "白名单授权"
                                                            }
                                                        })
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(move || {
                                                            if s.user
                                                                .get()
                                                                .as_ref()
                                                                .is_some_and(is_real_emby_user)
                                                            {
                                                                rgb(ACCENT_DARK)
                                                            } else {
                                                                rgb(MUTED)
                                                            }
                                                        }),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        text(move || {
                                            let server = resolved_server_name(s);
                                            if !server.is_empty() {
                                                format!("Emby 服务器：{server}")
                                            } else if s
                                                .user
                                                .get()
                                                .as_ref()
                                                .is_some_and(is_real_emby_user)
                                            {
                                                String::from("已关联 Emby 账号")
                                            } else {
                                                String::from("在公众号发送 /emby 可绑定个人 Emby 账号")
                                            }
                                        })
                                        .number_of_lines(2u32)
                                        .text_size(px(12.0))
                                        .line_height(px(17.0))
                                        .text_color(rgb(MUTED)),
                                    ),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .child(profile_stat_card(
                                move || s.my_subs_total.get().to_string(),
                                "我的订阅",
                                move || switch_main_tab(s, Tab::Subscriptions),
                            )),
                    )
                    .child(
                        glass_surface(
                            view()
                                .rounded(px(20.0))
                                .px(px(16.0))
                                .py(px(12.0)),
                        )
                        .child(
                            view().pb(px(4.0)).child(
                                text("账号信息")
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT)),
                            ),
                        )
                        .child(profile_info_row(
                            "Emby 账号",
                            move || match s.user.get() {
                                Some(user) if is_real_emby_user(&user) => user.username,
                                _ => String::from("未绑定（白名单模式）"),
                            },
                            move || false,
                        ))
                        .child(view().h(px(1.0)).w_full().bg(rgba(0x0f172a0f)))
                        .child(profile_info_row(
                            "媒体服务器",
                            move || {
                                let server = resolved_server_name(s);
                                if server.is_empty() {
                                    String::from("进入媒体库后同步")
                                } else {
                                    server
                                }
                            },
                            move || false,
                        ))
                        .child(view().h(px(1.0)).w_full().bg(rgba(0x0f172a0f)))
                        .child(profile_info_row(
                            "授权方式",
                            move || {
                                if s.user.get().as_ref().is_some_and(is_real_emby_user) {
                                    String::from("Emby 账号关联")
                                } else {
                                    String::from("公众号白名单")
                                }
                            },
                            move || false,
                        ))
                        .child(view().h(px(1.0)).w_full().bg(rgba(0x0f172a0f)))
                        .child(profile_info_row(
                            "登录方式",
                            move || {
                                if s.user.get().is_some_and(|u| u.wechat_linked) {
                                    String::from("微信一键登录")
                                } else {
                                    String::from("绑定码登录")
                                }
                            },
                            move || s.user.get().is_some_and(|u| u.wechat_linked),
                        )),
                    )
                    .child(when(
                        move || s.user.get().is_some_and(|user| user.wechat_linked),
                        move || wechat_account(s),
                    ))
                    .child(when(
                        move || s.user.get().is_some_and(|user| !user.wechat_linked),
                        move || {
                            glass_surface(
                                view()
                                    .gap(px(6.0))
                                    .rounded(px(20.0))
                                    .px(px(16.0))
                                    .py(px(14.0)),
                            )
                            .child(
                                text("未开启微信一键登录")
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT)),
                            )
                            .child(
                                text("退出后选择「绑定微信并登录」，下次打开即可免绑定码直接登录。")
                                    .text_size(px(12.0))
                                    .line_height(px(18.0))
                                    .text_color(rgb(MUTED)),
                            )
                        },
                    ))
                    .child(
                        glass_danger_pill(
                            view()
                                .h(px(46.0))
                                .w_full()
                                .items_center()
                                .justify_center(),
                        )
                        .opacity(move || if s.logout_busy.get() { 0.55_f32 } else { 1.0_f32 })
                        .active(|style| style.opacity(0.75))
                        .on_press(move || do_logout(s))
                        .child(
                            text("退出登录")
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(DANGER)),
                        ),
                    )
                    .child(
                        view().items_center().pt(px(4.0)).child(
                            text(format!("Emby 门户 · v{APP_VERSION}"))
                                .text_size(px(11.0))
                                .text_color(rgb(SUBTLE)),
                        ),
                    ),
            ),
        )
}

#[cfg(test)]
mod calendar_tests {
    use super::*;

    #[test]
    fn legacy_mm_dd_week_payload_expands_to_full_month_and_filters_old_years() {
        let json = r#"{
            "today_weekday": 6,
            "days": [
                {"weekday": 1, "label": "周一", "short_label": "一", "date": "12-28", "day_num": "28", "is_today": false, "items": []},
                {"weekday": 5, "label": "周五", "short_label": "五", "date": "01-01", "day_num": "01", "is_today": false, "items": []},
                {
                    "weekday": 6, "label": "周六", "short_label": "六", "date": "01-02", "day_num": "02", "is_today": true,
                    "items": [
                        {"title": "忍者乱太郎", "year": "1993", "type": "电视剧", "release_date": "1993-04-10"},
                        {"title": "假面骑士", "year": "1971", "type": "电视剧", "release_date": "1971-04-03"},
                        {"title": "无限挑战", "year": "2005", "type": "电视剧", "release_date": "2005-04-23"},
                        {"title": "跨年新剧", "year": "2026", "type": "电视剧", "release_date": "2026-12-20"}
                    ]
                },
                {"weekday": 7, "label": "周日", "short_label": "日", "date": "01-03", "day_num": "03", "is_today": false, "items": []}
            ]
        }"#;
        let data: CalendarData = serde_json::from_str(json).expect("parse legacy calendar");
        let (_days, month_days, month, month_label, today_date, first_wd) =
            normalize_calendar_payload(data);
        assert_eq!(month, "2027-01");
        assert_eq!(month_label, "2027年1月");
        assert_eq!(today_date, "2027-01-02");
        assert_eq!(first_wd, 5);
        assert_eq!(month_days.len(), 31);
        let day2 = month_days.iter().find(|d| d.day_num == 2).expect("day 2");
        assert!(day2.is_today);
        assert_eq!(calendar_day_short_date(day2), "1月2日");
        let titles: Vec<&str> = day2.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["跨年新剧"]);

        // Jan 1, 2027 is Friday -> leading 4 cells must show Dec 28, 29, 30, 31 (no empty blanks)
        let weeks = build_month_weeks_with_adjacent(month_days, first_wd, &month);
        assert_eq!(weeks.len(), 5);
        assert_eq!(weeks[0].len(), 7);
        assert_eq!(
            weeks[0][0],
            CalendarGridCell::Adjacent {
                month: String::from("2026-12"),
                date: String::from("2026-12-28"),
                day_num: 28,
            }
        );
        assert_eq!(
            weeks[0][3],
            CalendarGridCell::Adjacent {
                month: String::from("2026-12"),
                date: String::from("2026-12-31"),
                day_num: 31,
            }
        );
        assert!(matches!(weeks[0][4], CalendarGridCell::Current(ref d) if d.day_num == 1));
    }

    #[test]
    fn detail_sync_updates_foreign_title_to_chinese_in_grid() {
        let mut cand = Candidate {
            title: String::from("En nombre de"),
            year: String::from("2026"),
            media_type: String::from("电影"),
            media_source: String::from("tmdb"),
            media_id: String::from("777001"),
            ..Candidate::default()
        };
        let target = DetailTarget {
            title: cand.title.clone(),
            year: cand.year.clone(),
            media_type: cand.media_type.clone(),
            media_source: cand.media_source.clone(),
            media_id: cand.media_id.clone(),
            ..DetailTarget::default()
        };
        let detail = MediaDetail {
            title: String::from("以他之名"),
            year: String::from("2026"),
            media_source: String::from("tmdb"),
            media_id: String::from("777001"),
            ..MediaDetail::default()
        };
        assert!(apply_detail_to_candidate(&mut cand, &target, &detail));
        assert_eq!(cand.title, "以他之名");
    }

    #[test]
    fn timeline_stitches_consecutive_cached_months_across_year_boundary() {
        let labels = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
        let shorts = ["一", "二", "三", "四", "五", "六", "日"];
        let make_month =
            |y: i64, m: i64, first_wd: i64, total: i64, today_day: Option<i64>| -> Vec<CalendarDay> {
                (1..=total)
                    .map(|d| {
                        let wd = ((first_wd - 1) + (d - 1)) % 7 + 1;
                        CalendarDay {
                            weekday: wd,
                            label: labels[(wd - 1) as usize].to_string(),
                            short_label: shorts[(wd - 1) as usize].to_string(),
                            date: format!("{y:04}-{m:02}-{d:02}"),
                            short_date: format!("{m:02}-{d:02}"),
                            day_num: d,
                            is_today: today_day == Some(d),
                            items: Vec::new(),
                        }
                    })
                    .collect()
            };
        let dec = make_month(2026, 12, 2, 31, None);
        let jan = make_month(2027, 1, 5, 31, Some(15));
        let feb = make_month(2027, 2, 1, 28, None);
        let apr = make_month(2027, 4, 4, 30, None);
        let cache = vec![
            (String::from("2026-12"), dec.clone()),
            (String::from("2027-01"), jan.clone()),
            (String::from("2027-02"), feb.clone()),
            // Gap at 2027-03: stitching must stop cleanly at 2027-02.
            (String::from("2027-04"), apr),
        ];

        // Starting from 2027-01 with !timeline_full trims Jan before Mon Jan 11 and appends all of Feb.
        let (cols, has_earlier) = build_timeline_columns("2027-01", jan.clone(), &cache, false);
        assert!(has_earlier);
        assert_eq!(cols.first().unwrap().date, "2027-01-11");
        assert_eq!(cols.last().unwrap().date, "2027-02-28");
        assert_eq!(cols.len(), 21 + 28);

        // Starting from 2026-12 stitches Dec -> Jan -> Feb across the year boundary!
        let (cross_year, _) = build_timeline_columns("2026-12", dec, &cache, true);
        assert_eq!(cross_year.first().unwrap().date, "2026-12-01");
        assert_eq!(cross_year.last().unwrap().date, "2027-02-28");
        assert_eq!(cross_year.len(), 31 + 31 + 28);
    }
}
