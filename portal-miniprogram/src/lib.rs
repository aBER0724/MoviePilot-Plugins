//! Emby 门户微信小程序（Native Shell Rust 前端）。

mod api;
mod i18n;
mod icons;
mod tokens;
mod ui;

use api::*;
use i18n::*;
use icons::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use tokens::*;
use ui::*;

const APP_VERSION: &str = "2.0.0";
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
    Calendar,
    CalendarDay,
    Admin,
    Detail,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ConfirmAction {
    UnbindEmby,
    UnlinkWechat,
    Logout,
    AdminDeleteUser,
    AdminUnlinkUser,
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
    show_register: Signal<bool>,
    reg_invite_code: Signal<String>,
    reg_username: Signal<String>,
    reg_password: Signal<String>,
    reg_password_confirm: Signal<String>,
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
    calendar_only_my_subs: Signal<bool>,
    calendar_month_cache: Signal<Vec<(String, Vec<CalendarDay>)>>,
    calendar_timeline_attempted: Signal<Vec<String>>,
    calendar_timeline_loading_prev: Signal<bool>,
    calendar_timeline_loading_next: Signal<bool>,
    calendar_timeline_visible_month: Signal<String>,
    calendar_timeline_centered_date: Signal<String>,
    calendar_timeline_scroll_ref: ElementRef,
    calendar_timeline_scroll_x: Signal<f32>,
    calendar_timeline_user_scrolled: Signal<bool>,
    calendar_timeline_scroll_nudge: Signal<bool>,
    calendar_timeline_anchor_date: Signal<String>,
    calendar_day_detail: Signal<Option<CalendarDay>>,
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

    theme_pref: Signal<ThemePref>,
    locale: Signal<Locale>,
    confirm_action: Signal<Option<ConfirmAction>>,
    confirm_busy: Signal<bool>,
    confirm_error: Signal<String>,
    toast_message: Signal<String>,
    toast_tone: Signal<ToastTone>,
    toast_seq: Signal<u64>,
    main_data_kicked: Signal<bool>,

    admin_tab: Signal<String>,
    admin_server: Signal<String>,
    admin_servers: Signal<Vec<String>>,
    admin_users: Signal<Vec<AdminUser>>,
    admin_user_stats: Signal<AdminUserStats>,
    admin_users_loading: Signal<bool>,
    admin_users_error: Signal<String>,
    admin_query: Signal<String>,
    admin_action_busy_id: Signal<String>,
    admin_pw_user_id: Signal<String>,
    admin_pw_value: Signal<String>,
    admin_pw_confirm: Signal<String>,
    admin_pw_error: Signal<String>,
    admin_bind_user_id: Signal<String>,
    admin_bind_openid: Signal<String>,
    admin_bind_error: Signal<String>,
    admin_invites: Signal<Vec<AdminInvite>>,
    admin_invite_stats: Signal<AdminInviteStats>,
    admin_invites_loading: Signal<bool>,
    admin_invites_error: Signal<String>,
    admin_invites_busy: Signal<bool>,
    admin_pending_delete_user: Signal<Option<AdminUser>>,
    admin_pending_unlink_user: Signal<Option<AdminUser>>,
}

impl State {
    fn new() -> Self {
        let state = Self {
            token: signal(String::new()),
            user: signal(Option::<User>::None),
            booting: signal(true),
            login_code: signal(String::new()),
            show_bind_code: signal(false),
            show_register: signal(false),
            reg_invite_code: signal(String::new()),
            reg_username: signal(String::new()),
            reg_password: signal(String::new()),
            reg_password_confirm: signal(String::new()),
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
            calendar_only_my_subs: signal(
                Storage::get_item(CALENDAR_ONLY_MY_SUBS_KEY)
                    .map(|v| v == "1")
                    .unwrap_or(false),
            ),
            calendar_month_cache: signal(Vec::<(String, Vec<CalendarDay>)>::new()),
            calendar_timeline_attempted: signal(Vec::<String>::new()),
            calendar_timeline_loading_prev: signal(false),
            calendar_timeline_loading_next: signal(false),
            calendar_timeline_visible_month: signal(String::new()),
            calendar_timeline_centered_date: signal(String::new()),
            calendar_timeline_scroll_ref: element_ref(),
            calendar_timeline_scroll_x: signal(0.0_f32),
            calendar_timeline_user_scrolled: signal(false),
            calendar_timeline_scroll_nudge: signal(false),
            calendar_timeline_anchor_date: signal(String::new()),
            calendar_day_detail: signal(None),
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
            theme_pref: signal(load_theme_pref()),
            locale: signal(load_locale()),
            confirm_action: signal(Option::<ConfirmAction>::None),
            confirm_busy: signal(false),
            confirm_error: signal(String::new()),
            toast_message: signal(String::new()),
            toast_tone: signal(ToastTone::Info),
            toast_seq: signal(0_u64),
            main_data_kicked: signal(false),
            admin_tab: signal(String::from("users")),
            admin_server: signal(String::new()),
            admin_servers: signal(Vec::<String>::new()),
            admin_users: signal(Vec::<AdminUser>::new()),
            admin_user_stats: signal(AdminUserStats::default()),
            admin_users_loading: signal(false),
            admin_users_error: signal(String::new()),
            admin_query: signal(String::new()),
            admin_action_busy_id: signal(String::new()),
            admin_pw_user_id: signal(String::new()),
            admin_pw_value: signal(String::new()),
            admin_pw_confirm: signal(String::new()),
            admin_pw_error: signal(String::new()),
            admin_bind_user_id: signal(String::new()),
            admin_bind_openid: signal(String::new()),
            admin_bind_error: signal(String::new()),
            admin_invites: signal(Vec::<AdminInvite>::new()),
            admin_invite_stats: signal(AdminInviteStats::default()),
            admin_invites_loading: signal(false),
            admin_invites_error: signal(String::new()),
            admin_invites_busy: signal(false),
            admin_pending_delete_user: signal(Option::<AdminUser>::None),
            admin_pending_unlink_user: signal(Option::<AdminUser>::None),
        };
        apply_theme_pref(state.theme_pref.get(), false);
        boot(state);
        state
    }
}

#[inline]
fn is_dark(s: State) -> bool {
    resolve_dark(s.theme_pref.get())
}

#[inline]
fn loc(s: State) -> Locale {
    s.locale.get()
}

#[inline]
fn pal(s: State) -> Palette {
    palette(is_dark(s))
}

fn set_theme_pref(s: State, pref: ThemePref) {
    s.theme_pref.set(pref);
    apply_theme_pref(pref, true);
}

fn set_locale(s: State, locale: Locale) {
    s.locale.set(locale);
    save_locale(locale);
}

/// Runs an app-level async task under a detached reactive owner so unmounting
/// the triggering button, chip, or subpage never cancels the in-flight request.
fn spawn_app<T: 'static>(future: impl std::future::Future<Output = T> + 'static) {
    let _ = Owner::detached().run(|| spawn(future));
}

fn show_toast(s: State, tone: ToastTone, message: impl Into<String>) {
    let text = message.into();
    if text.trim().is_empty() {
        return;
    }
    let next = s.toast_seq.get().wrapping_add(1);
    s.toast_seq.set(next);
    s.toast_tone.set(tone);
    s.toast_message.set(text);
    let _ = Owner::detached().run(|| {
        set_timeout(Duration::from_millis(2800), move || {
            if s.toast_seq.get() == next {
                s.toast_message.set(String::new());
            }
        })
    });
}

fn boot(s: State) {
    let saved = Storage::get_item(TOKEN_KEY).unwrap_or_default();
    let saved = saved.trim().to_owned();
    if saved.is_empty() {
        s.booting.set(false);
        return;
    }
    spawn_app(async move {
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
    spawn_app(async move {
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
                s.show_register.set(false);
                s.reg_invite_code.set(String::new());
                s.reg_username.set(String::new());
                s.reg_password.set(String::new());
                s.reg_password_confirm.set(String::new());
                let mut user = data.user;
                if user.emby_url.trim().is_empty() && !data.emby_url.trim().is_empty() {
                    user.emby_url = data.emby_url;
                }
                s.user.set(Some(user));
            }
            Ok(_) => s.login_error.set("未收到登录凭证，请重试".into()),
            Err(err) => {
                if is_wechat {
                    s.show_register.set(false);
                    s.show_bind_code.set(true);
                }
                s.login_error.set(err.message);
            }
        }
    });
}

fn validate_emby_register_form(
    l: Locale,
    invite_code: &str,
    username: &str,
    password: &str,
    confirm: &str,
) -> Result<(String, String), String> {
    let invite = invite_code.trim().to_ascii_uppercase();
    if invite.len() < 4 || invite.len() > 64 {
        return Err(
            tr(l, "请输入 4-64 位一次性邀请码", "Please enter a valid invite code").to_owned(),
        );
    }
    let user = username.trim();
    let user_chars = user.chars().count();
    if !(2..=32).contains(&user_chars) {
        return Err(
            tr(l, "用户名长度需为 2-32 位", "Username must be 2–32 characters").to_owned(),
        );
    }
    if user.chars().any(|ch| {
        ch.is_whitespace()
            || ch.is_control()
            || matches!(ch, '/' | '\\' | ':' | '?' | '*' | '"' | '<' | '>' | '|')
    }) {
        return Err(
            tr(l, "用户名不能包含空格或特殊符号", "Username cannot contain spaces or special symbols")
                .to_owned(),
        );
    }
    let pass_chars = password.chars().count();
    if !(6..=64).contains(&pass_chars) {
        return Err(
            tr(l, "密码长度需为 6-64 位", "Password must be 6–64 characters").to_owned(),
        );
    }
    if password != confirm {
        return Err(
            tr(l, "两次输入的密码不一致", "Passwords do not match").to_owned(),
        );
    }
    Ok((invite, user.to_owned()))
}

fn do_register_emby_login(s: State) {
    if s.login_busy.get() {
        return;
    }
    let l = loc(s);
    let invite_raw = s.reg_invite_code.get();
    let user_raw = s.reg_username.get();
    let password = s.reg_password.get();
    let confirm = s.reg_password_confirm.get();
    let (invite, username) = match validate_emby_register_form(
        l, &invite_raw, &user_raw, &password, &confirm,
    ) {
        Ok(pair) => pair,
        Err(msg) => {
            s.login_error.set(msg);
            return;
        }
    };
    s.login_busy.set(true);
    s.login_error.set(String::new());
    spawn_app(async move {
        let result = api::register_emby_login(&invite, &username, &password).await;
        s.login_busy.set(false);
        match result {
            Ok(data) if !data.token.is_empty() => {
                let _ = Storage::set_item(TOKEN_KEY, data.token.clone());
                let mut user = data.user;
                if user.emby_url.trim().is_empty() && !data.emby_url.trim().is_empty() {
                    user.emby_url = data.emby_url;
                }
                let display_name = user.username.clone();
                s.token.set(data.token);
                s.tab.set(Tab::Home);
                s.login_code.set(String::new());
                s.show_bind_code.set(false);
                s.show_register.set(false);
                s.reg_invite_code.set(String::new());
                s.reg_username.set(String::new());
                s.reg_password.set(String::new());
                s.reg_password_confirm.set(String::new());
                s.user.set(Some(user));
                let msg = match l {
                    Locale::Zh => format!("Emby 账号 {display_name} 注册成功，已自动登录"),
                    Locale::En => format!("Emby account {display_name} created & signed in"),
                };
                show_toast(s, ToastTone::Success, msg);
            }
            Ok(_) => s.login_error.set("未收到登录凭证，请重试".into()),
            Err(err) => {
                s.login_error.set(err.message);
            }
        }
    });
}

fn open_confirm(s: State, action: ConfirmAction) {
    if s.confirm_busy.get() || s.logout_busy.get() {
        return;
    }
    s.confirm_error.set(String::new());
    s.confirm_action.set(Some(action));
}

fn close_confirm(s: State) {
    if s.confirm_busy.get() || s.logout_busy.get() {
        return;
    }
    s.confirm_action.set(None);
    s.confirm_error.set(String::new());
}

fn do_unbind_emby(s: State) {
    if s.confirm_busy.get() {
        return;
    }
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    let l = loc(s);
    s.confirm_busy.set(true);
    s.confirm_error.set(String::new());
    spawn_app(async move {
        match api::unbind_emby(&token).await {
            Ok(updated) => {
                s.user.set(Some(updated));
                s.confirm_busy.set(false);
                s.confirm_action.set(None);
                s.confirm_error.set(String::new());
                show_toast(
                    s,
                    ToastTone::Success,
                    tr(l, "已解除 Emby 账号绑定", "Emby account unlinked"),
                );
            }
            Err(err) if err.unauthorized => {
                handle_unauthorized(s, err);
            }
            Err(err) => {
                s.confirm_busy.set(false);
                s.confirm_error.set(err.message.clone());
                show_toast(s, ToastTone::Error, err.message);
            }
        }
    });
}

fn do_unlink_wechat(s: State) {
    if s.confirm_busy.get() || s.logout_busy.get() {
        return;
    }
    let token = s.token.get();
    if token.is_empty() {
        return;
    }
    s.confirm_busy.set(true);
    s.logout_busy.set(true);
    s.confirm_error.set(String::new());
    spawn_app(async move {
        match api::unlink(&token).await {
            Ok(_) => clear_session(s),
            Err(err) if err.unauthorized => {
                handle_unauthorized(s, err);
            }
            Err(err) => {
                s.confirm_busy.set(false);
                s.logout_busy.set(false);
                s.confirm_error.set(err.message.clone());
                show_toast(s, ToastTone::Error, err.message);
            }
        }
    });
}

fn do_logout(s: State) {
    if s.confirm_busy.get() || s.logout_busy.get() {
        return;
    }
    let token = s.token.get();
    s.confirm_busy.set(true);
    s.logout_busy.set(true);
    s.confirm_error.set(String::new());
    spawn_app(async move {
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
    s.show_register.set(false);
    s.reg_invite_code.set(String::new());
    s.reg_username.set(String::new());
    s.reg_password.set(String::new());
    s.reg_password_confirm.set(String::new());
    s.login_error.set(String::new());
    s.login_busy.set(false);
    s.logout_busy.set(false);
    s.confirm_action.set(None);
    s.confirm_busy.set(false);
    s.admin_tab.set(String::from("users"));
    s.admin_server.set(String::new());
    s.admin_servers.set(Vec::new());
    s.admin_users.set(Vec::new());
    s.admin_user_stats.set(AdminUserStats::default());
    s.admin_users_loading.set(false);
    s.admin_users_error.set(String::new());
    s.admin_query.set(String::new());
    s.admin_action_busy_id.set(String::new());
    s.admin_pw_user_id.set(String::new());
    s.admin_pw_value.set(String::new());
    s.admin_pw_confirm.set(String::new());
    s.admin_pw_error.set(String::new());
    s.admin_bind_user_id.set(String::new());
    s.admin_bind_openid.set(String::new());
    s.admin_bind_error.set(String::new());
    s.admin_invites.set(Vec::new());
    s.admin_invite_stats.set(AdminInviteStats::default());
    s.admin_invites_loading.set(false);
    s.admin_invites_error.set(String::new());
    s.admin_invites_busy.set(false);
    s.admin_pending_delete_user.set(None);
    s.admin_pending_unlink_user.set(None);
    s.confirm_error.set(String::new());
    s.main_data_kicked.set(false);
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
    s.calendar_month_cache.set(Vec::new());
    s.calendar_timeline_attempted.set(Vec::new());
    s.calendar_timeline_loading_prev.set(false);
    s.calendar_timeline_loading_next.set(false);
    s.calendar_timeline_visible_month.set(String::new());
    s.calendar_timeline_centered_date.set(String::new());
    s.calendar_timeline_scroll_x.set(0.0);
    s.calendar_timeline_user_scrolled.set(false);
    s.calendar_timeline_scroll_nudge.set(false);
    s.calendar_timeline_anchor_date.set(String::new());
    s.calendar_day_detail.set(None);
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
            if item.subscribed || item.my_subscribed || !item.episode_label.trim().is_empty() {
                return true;
            }
            let rel_year = item
                .release_date
                .trim()
                .get(0..4)
                .and_then(|s| s.parse::<i64>().ok());
            if let Some(ry) = rel_year {
                return ry >= min_year;
            }
            item.year
                .trim()
                .get(0..4)
                .and_then(|s| s.parse::<i64>().ok())
                .map(|y| y >= min_year)
                .unwrap_or(true)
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

fn calendar_timeline_head_month(s: State) -> Option<String> {
    let anchor = s.calendar_month.get();
    if anchor.trim().len() != 7 {
        return None;
    }
    let cache = s.calendar_month_cache.get();
    let mut head = anchor;
    while let Some(prev) = shift_month_str(&head, -1) {
        if cache.iter().any(|(m, days)| m == &prev && !days.is_empty()) {
            head = prev;
        } else {
            break;
        }
    }
    Some(head)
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

fn calendar_timeline_prev_month(s: State) -> Option<String> {
    let head = calendar_timeline_head_month(s)?;
    let prev = shift_month_str(&head, -1)?;
    if is_month_within_calendar_bounds(s, &prev) {
        Some(prev)
    } else {
        None
    }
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

fn timeline_scroll_to_x(s: State, x: f32, animated: bool) {
    let clamped = x.max(0.0);
    let nudge = !s.calendar_timeline_scroll_nudge.get();
    s.calendar_timeline_scroll_nudge.set(nudge);
    let target_x = clamped + if nudge { 0.01 } else { 0.0 };
    s.calendar_timeline_scroll_x.set(clamped);
    s.calendar_timeline_scroll_ref
        .scroll_to(point(px(target_x), px(0.0)), animated);
    // Re-send once after the next frame in case the horizontal scroll view just mounted.
    spawn_app(async move {
        let _ = nsh_core::element::next_frame().await;
        if (s.calendar_timeline_scroll_x.get() - clamped).abs() < 1.0 {
            let n2 = !s.calendar_timeline_scroll_nudge.get();
            s.calendar_timeline_scroll_nudge.set(n2);
            let tx2 = clamped + if n2 { 0.01 } else { 0.0 };
            s.calendar_timeline_scroll_ref
                .scroll_to(point(px(tx2), px(0.0)), animated);
        }
    });
}

const TIMELINE_PRELOAD_DAYS: usize = 5;

fn timeline_viewport_width() -> f32 {
    let w = nsh_core::prelude::window().width.0;
    if w > 0.0 { w } else { 390.0 }
}

fn timeline_has_leading_skeleton(s: State) -> bool {
    s.calendar_timeline_loading_prev.get() || s.calendar_loading.get()
}

fn timeline_x_for_date_centered(
    cols: &[CalendarDay],
    target_date: &str,
    lead_skeleton: bool,
    viewport_w: f32,
) -> Option<f32> {
    let idx = cols.iter().position(|d| d.date == target_date)?;
    // When targeting the first column while the previous month is loading, keep scroll at 0
    // so the leading skeleton card stays directly visible as the loading placeholder.
    if lead_skeleton && idx == 0 {
        return Some(0.0);
    }
    let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
    let visual_idx = idx + if lead_skeleton { 1 } else { 0 };
    let col_center = PAGE_X + (visual_idx as f32) * step + TIMELINE_COLUMN_WIDTH * 0.5;
    Some((col_center - viewport_w * 0.5).max(0.0))
}

fn timeline_centered_col_index(offset_x: f32, viewport_w: f32, lead_skeleton: bool) -> usize {
    let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
    let lead_px = if lead_skeleton { step } else { 0.0 };
    let center_in_content = offset_x + viewport_w * 0.5 - PAGE_X - lead_px;
    (center_in_content / step).floor().max(0.0) as usize
}

fn timeline_needs_adjacent_months(
    cols: &[CalendarDay],
    anchor_date: &str,
    preload_days: usize,
) -> (bool, bool) {
    let Some(idx) = cols.iter().position(|d| d.date == anchor_date) else {
        return (false, false);
    };
    let days_before = idx;
    let days_after = cols.len().saturating_sub(idx + 1);
    (days_before < preload_days, days_after < preload_days)
}

fn timeline_default_anchor_date(s: State) -> String {
    let today = s.calendar_today_date.get();
    let cur_month = s.calendar_month.get();
    if !today.is_empty() && !cur_month.is_empty() && today.starts_with(&cur_month) {
        return today;
    }
    let sel = s.calendar_selected_date.get();
    if !sel.is_empty() && !cur_month.is_empty() && sel.starts_with(&cur_month) {
        return sel;
    }
    if cur_month.len() == 7 {
        format!("{cur_month}-01")
    } else {
        String::new()
    }
}

fn timeline_scroll_to_date(s: State, target_date: &str, animated: bool) -> bool {
    let cols = calendar_timeline_columns(s);
    let lead_skeleton = timeline_has_leading_skeleton(s);
    let viewport_w = timeline_viewport_width();
    if let Some(x) =
        timeline_x_for_date_centered(&cols, target_date, lead_skeleton, viewport_w)
    {
        let ym: String = target_date.chars().take(7).collect();
        if ym.len() == 7 {
            s.calendar_timeline_visible_month.set(ym);
        }
        s.calendar_timeline_centered_date
            .set(target_date.to_string());
        timeline_scroll_to_x(s, x, animated);
        return true;
    }
    false
}

fn timeline_scroll_to_anchor(s: State, animated: bool) {
    let anchor = s.calendar_timeline_anchor_date.get();
    let target = if anchor.is_empty() {
        timeline_default_anchor_date(s)
    } else {
        anchor
    };
    if target.is_empty() {
        return;
    }
    let _ = timeline_scroll_to_date(s, &target, animated);
}

fn load_timeline_prev_month(s: State) {
    let Some(target_ym) = calendar_timeline_prev_month(s) else {
        return;
    };
    let token = s.token.get();
    if token.is_empty() || s.calendar_timeline_loading_prev.get() {
        return;
    }
    let mut attempted = s.calendar_timeline_attempted.get();
    if attempted.iter().any(|m| m == &target_ym) {
        return;
    }
    attempted.push(target_ym.clone());
    s.calendar_timeline_attempted.set(attempted);
    let prev_x = s.calendar_timeline_scroll_x.get();
    s.calendar_timeline_loading_prev.set(true);
    if s.calendar_mode.get() == "timeline"
        && s.calendar_timeline_user_scrolled.get()
        && prev_x > 1.0
    {
        let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
        timeline_scroll_to_x(s, prev_x + step, false);
    }
    spawn_app(async move {
        let mut added_cols = 0usize;
        if let Ok(data) = api::fetch_calendar(&token, Some(target_ym.as_str()), false).await {
            let (days, month_days, month, _label, _today_date, _first_wd) =
                normalize_calendar_payload(data);
            let effective: &[CalendarDay] = if !month_days.is_empty() {
                &month_days
            } else {
                &days
            };
            // Only prepend when the backend honored ?month= (older v1.0.9 servers ignore it).
            if month == target_ym && !effective.is_empty() {
                let before_first = calendar_timeline_columns(s)
                    .first()
                    .map(|d| d.date.clone());
                upsert_calendar_month_cache(s, &month, effective);
                let after_cols = calendar_timeline_columns(s);
                added_cols = before_first
                    .as_deref()
                    .and_then(|first_date| {
                        after_cols.iter().position(|d| d.date == first_date)
                    })
                    .unwrap_or(0);
            }
        }
        let had_skeleton = s.calendar_timeline_loading_prev.get();
        s.calendar_timeline_loading_prev.set(false);
        if s.calendar_mode.get() == "timeline" {
            if !s.calendar_timeline_user_scrolled.get() {
                timeline_scroll_to_anchor(s, false);
            } else {
                let net_cols = (added_cols as isize) - if had_skeleton { 1 } else { 0 };
                if net_cols != 0 {
                    let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
                    let compensated =
                        (s.calendar_timeline_scroll_x.get() + (net_cols as f32) * step).max(0.0);
                    timeline_scroll_to_x(s, compensated, false);
                }
            }
            // Wait one frame before allowing follow-up edge scroll triggers.
            let _ = nsh_core::element::next_frame().await;
        }
    });
}

fn load_timeline_next_month(s: State) {
    let Some(target_ym) = calendar_timeline_next_month(s) else {
        return;
    };
    let token = s.token.get();
    if token.is_empty() || s.calendar_timeline_loading_next.get() {
        return;
    }
    let mut attempted = s.calendar_timeline_attempted.get();
    if attempted.iter().any(|m| m == &target_ym) {
        return;
    }
    attempted.push(target_ym.clone());
    s.calendar_timeline_attempted.set(attempted);
    s.calendar_timeline_loading_next.set(true);
    spawn_app(async move {
        if let Ok(data) = api::fetch_calendar(&token, Some(target_ym.as_str()), false).await {
            let (days, month_days, month, _label, _today_date, _first_wd) =
                normalize_calendar_payload(data);
            let effective: &[CalendarDay] = if !month_days.is_empty() {
                &month_days
            } else {
                &days
            };
            if month == target_ym && !effective.is_empty() {
                upsert_calendar_month_cache(s, &month, effective);
            }
        }
        s.calendar_timeline_loading_next.set(false);
    });
}

fn ensure_timeline_adjacent_months(s: State) {
    let anchor_date = s.calendar_timeline_anchor_date.get();
    let target_date = if anchor_date.is_empty() {
        timeline_default_anchor_date(s)
    } else {
        anchor_date
    };
    if target_date.is_empty() {
        return;
    }
    let cols = calendar_timeline_columns(s);
    let (need_prev, need_next) =
        timeline_needs_adjacent_months(&cols, &target_date, TIMELINE_PRELOAD_DAYS);
    if need_prev {
        load_timeline_prev_month(s);
    }
    if need_next {
        load_timeline_next_month(s);
    }
}

fn toggle_calendar_only_my_subs(s: State) {
    let next = !s.calendar_only_my_subs.get();
    s.calendar_only_my_subs.set(next);
    let _ = Storage::set_item(CALENDAR_ONLY_MY_SUBS_KEY, if next { "1" } else { "0" });
}
fn set_calendar_mode(s: State, mode: &'static str) {
    let value = if mode == "timeline" {
        "timeline"
    } else {
        "calendar"
    };
    s.calendar_mode.set(String::from(value));
    s.calendar_timeline_visible_month.set(String::new());
    s.calendar_timeline_centered_date.set(String::new());
    let _ = Storage::set_item(CALENDAR_MODE_KEY, value);
    if value == "timeline" {
        let anchor = timeline_default_anchor_date(s);
        s.calendar_timeline_anchor_date.set(anchor);
        s.calendar_timeline_user_scrolled.set(false);
        ensure_timeline_adjacent_months(s);
        timeline_scroll_to_anchor(s, false);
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
    spawn_app(async move {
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
                s.calendar_timeline_visible_month.set(String::new());
                s.calendar_timeline_centered_date.set(String::new());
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
                if s.calendar_req_seq.get() == req_seq {
                    s.calendar_loading.set(false);
                }
                if s.calendar_mode.get() == "timeline" {
                    let anchor = timeline_default_anchor_date(s);
                    s.calendar_timeline_anchor_date.set(anchor);
                    s.calendar_timeline_user_scrolled.set(false);
                    ensure_timeline_adjacent_months(s);
                    timeline_scroll_to_anchor(s, false);
                } else {
                    // Prefetch adjacent months visible in the leading/trailing cells of the monthly grid
                    let total_days = s.calendar_month_days.get().len();
                    let lead = (first_wd.clamp(1, 7) - 1) as usize;
                    if lead > 0 {
                        load_timeline_prev_month(s);
                    }
                    if total_days > 0 && (lead + total_days) % 7 != 0 {
                        load_timeline_next_month(s);
                    }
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
    spawn_app(async move {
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

fn open_calendar_screen(s: State) {
    if calendar_effective_days(s).is_empty() && !s.calendar_loading.get() {
        load_home_calendar_month(s, None, false);
    }
    push_subpage(s, Tab::Calendar);
}

fn open_calendar_day(s: State, day: CalendarDay) {
    s.calendar_day_detail.set(Some(day));
    push_subpage(s, Tab::CalendarDay);
}

fn resolve_calendar_day_detail(s: State) -> Option<CalendarDay> {
    let stored = s.calendar_day_detail.get()?;
    if let Some(live) = calendar_timeline_columns(s)
        .into_iter()
        .find(|d| d.date == stored.date)
    {
        return Some(live);
    }
    if s.calendar_only_my_subs.get() {
        let mut filtered = stored;
        filtered
            .items
            .retain(|item| is_candidate_subscribed(s, item));
        Some(filtered)
    } else {
        Some(stored)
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    let l = loc(s);
    let is_completed = sub.state.trim().eq_ignore_ascii_case("C")
        || sub.state.trim().eq_ignore_ascii_case("COMPLETED")
        || sub.state.trim().eq_ignore_ascii_case("DONE");
    let mut parts: Vec<String> = Vec::new();
    if is_completed {
        parts.push(tr(l, "已入库", "In Library").to_owned());
        if !sub.date.trim().is_empty() {
            let d = short_date_text(&sub.date);
            parts.push(match l {
                Locale::Zh => format!("入库于 {d}"),
                Locale::En => format!("Added {d}"),
            });
        }
    } else {
        if let Some((label, _)) = format_subscription_state(l, &sub.state) {
            parts.push(match l {
                Locale::Zh => format!("订阅状态：{label}"),
                Locale::En => format!("Status: {label}"),
            });
        }
        if let (Some(total), Some(lack)) = (sub.total_episode, sub.lack_episode) {
            if total > 0 {
                let done = (total - lack).max(0);
                parts.push(match l {
                    Locale::Zh => format!("已入库 {done}/{total} 集"),
                    Locale::En => format!("{done}/{total} eps in library"),
                });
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
    spawn_app(async move {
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
        s.search_error.set(
            tr(loc(s), "请输入要搜索的片名", "Enter a title to search").to_owned(),
        );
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
    spawn_app(async move {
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
    spawn_app(async move {
        match api::me_refresh(&token).await {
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

fn media_matches_key(
    item_id: &str,
    item_title: &str,
    cand_id: &str,
    cand_title: &str,
) -> bool {
    let cid = cand_id.trim();
    let ctitle = cand_title.trim();
    (!cid.is_empty() && item_id.trim() == cid)
        || (!ctitle.is_empty() && item_title.trim() == ctitle)
}

fn search_card_sub_flags(
    s: State,
    media_id: &str,
    title: &str,
    fallback_global: bool,
    fallback_mine: bool,
) -> (bool, bool) {
    let list = s.search_results.get();
    let (g, m) = list
        .iter()
        .find(|it| media_matches_key(&it.media_id, &it.title, media_id, title))
        .map(|it| (it.subscribed, it.my_subscribed))
        .unwrap_or((fallback_global, fallback_mine));
    let mine = m || is_media_subscribed(s, media_id, title);
    (g || mine, mine)
}

fn sync_local_subscription_state(
    s: State,
    cand_id: &str,
    cand_title: &str,
    season: Option<i64>,
    site_subscribed: bool,
    my_subscribed: bool,
) {
    if let Some(mut cur_detail) = s.detail_data.get() {
        let season_ok = match (season, cur_detail.selected_season) {
            (Some(target_s), Some(cur_s)) => target_s == cur_s,
            _ => true,
        };
        if season_ok
            && media_matches_key(&cur_detail.media_id, &cur_detail.title, cand_id, cand_title)
        {
            cur_detail.subscribed = site_subscribed || my_subscribed;
            cur_detail.my_subscribed = my_subscribed;
            s.detail_data.set(Some(cur_detail));
        }
    }

    let mut search_list = s.search_results.get();
    let mut search_changed = false;
    for item in &mut search_list {
        if media_matches_key(&item.media_id, &item.title, cand_id, cand_title) {
            let next_global = site_subscribed || my_subscribed;
            if item.subscribed != next_global || item.my_subscribed != my_subscribed {
                item.subscribed = next_global;
                item.my_subscribed = my_subscribed;
                search_changed = true;
            }
        }
    }
    if search_changed {
        s.search_results.set(search_list);
    }

    let is_mine_scope = s.subs_scope.get() != "all";
    let mut subs_list = s.subs.get();
    let mut subs_changed = false;
    if !my_subscribed {
        if is_mine_scope {
            let before = subs_list.len();
            subs_list.retain(|sub| {
                let matched = media_matches_key(
                    sub.media_id.as_deref().unwrap_or(""),
                    &sub.name,
                    cand_id,
                    cand_title,
                );
                let season_ok = match (season, sub.season) {
                    (Some(target_s), Some(sub_s)) => target_s == sub_s,
                    _ => true,
                };
                !(matched && season_ok)
            });
            if subs_list.len() != before {
                subs_changed = true;
                let removed_n = (before - subs_list.len()) as i64;
                s.subs_total.set((s.subs_total.get() - removed_n).max(0));
            }
        } else {
            for sub in &mut subs_list {
                let matched = media_matches_key(
                    sub.media_id.as_deref().unwrap_or(""),
                    &sub.name,
                    cand_id,
                    cand_title,
                );
                let season_ok = match (season, sub.season) {
                    (Some(target_s), Some(sub_s)) => target_s == sub_s,
                    _ => true,
                };
                if matched && season_ok && sub.my_subscribed {
                    sub.my_subscribed = false;
                    subs_changed = true;
                }
            }
        }
    } else if !is_mine_scope {
        for sub in &mut subs_list {
            let matched = media_matches_key(
                sub.media_id.as_deref().unwrap_or(""),
                &sub.name,
                cand_id,
                cand_title,
            );
            let season_ok = match (season, sub.season) {
                (Some(target_s), Some(sub_s)) => target_s == sub_s,
                _ => true,
            };
            if matched && season_ok && !sub.my_subscribed {
                sub.my_subscribed = true;
                subs_changed = true;
            }
        }
    }
    if subs_changed {
        s.subs.set(subs_list);
    }

    let update_cal_days = |days: &mut Vec<CalendarDay>| -> bool {
        let mut changed = false;
        for day in days.iter_mut() {
            for item in &mut day.items {
                if media_matches_key(&item.media_id, &item.title, cand_id, cand_title) {
                    let next_global = site_subscribed || my_subscribed;
                    if item.subscribed != next_global || item.my_subscribed != my_subscribed {
                        item.subscribed = next_global;
                        item.my_subscribed = my_subscribed;
                        changed = true;
                    }
                }
            }
        }
        changed
    };
    let mut cal_days = s.calendar_days.get();
    if update_cal_days(&mut cal_days) {
        s.calendar_days.set(cal_days);
    }
    let mut cal_month = s.calendar_month_days.get();
    if update_cal_days(&mut cal_month) {
        s.calendar_month_days.set(cal_month);
    }
    let mut cal_cache = s.calendar_month_cache.get();
    let mut cache_changed = false;
    for (_, days) in cal_cache.iter_mut() {
        if update_cal_days(days) {
            cache_changed = true;
        }
    }
    if cache_changed {
        s.calendar_month_cache.set(cal_cache);
    }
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
    spawn_app(async move {
        match api::subscribe_media(&token, &candidate, season).await {
            Ok(data) => {
                let ok = data.added || data.exists || data.my_added || data.already_mine;
                let l = loc(s);
                let message = if !data.message.trim().is_empty() {
                    data.message
                } else if data.my_added && data.exists {
                    tr(
                        l,
                        "已加入我的订阅（全站追更中）",
                        "Added to your subscriptions (tracking site-wide)",
                    )
                    .to_owned()
                } else if data.already_mine {
                    tr(l, "已在我的订阅列表中", "Already in your subscriptions").to_owned()
                } else if data.added {
                    tr(l, "已添加订阅", "Subscription added").to_owned()
                } else if data.exists {
                    tr(l, "已在订阅列表中", "Already subscribed").to_owned()
                } else {
                    tr(l, "操作完成", "Done").to_owned()
                };
                feedback_ok.set(ok);
                feedback.set(message.clone());
                show_toast(
                    s,
                    if ok { ToastTone::Success } else { ToastTone::Info },
                    message,
                );
                if ok {
                    sync_local_subscription_state(
                        s,
                        &candidate.media_id,
                        &candidate.title,
                        season,
                        true,
                        true,
                    );
                }
                load_subscriptions_inner(s, &token).await;
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                feedback_ok.set(false);
                feedback.set(message.clone());
                show_toast(s, ToastTone::Error, message);
            }
        }
        busy.set(false);
    });
}

fn unsubscribe_candidate(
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
    spawn_app(async move {
        match api::unsubscribe_media(&token, &candidate, season).await {
            Ok(data) => {
                let l = loc(s);
                let message = if !data.message.trim().is_empty() {
                    data.message
                } else if data.subscribed {
                    tr(
                        l,
                        "已移出我的订阅（全站追更保留）",
                        "Removed from your list (site-wide tracking kept)",
                    )
                    .to_owned()
                } else {
                    tr(l, "已移出我的订阅", "Removed from your subscriptions").to_owned()
                };
                feedback_ok.set(true);
                feedback.set(message.clone());
                show_toast(s, ToastTone::Info, message);
                sync_local_subscription_state(
                    s,
                    &candidate.media_id,
                    &candidate.title,
                    season,
                    data.subscribed,
                    false,
                );
                load_subscriptions_inner(s, &token).await;
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                feedback_ok.set(false);
                feedback.set(message.clone());
                show_toast(s, ToastTone::Error, message);
            }
        }
        busy.set(false);
    });
}

// ---------- Unified Liquid Glass Design System ----------

/// Lightweight card surface for repeating list rows so scrolling stays 60fps.
fn glass_list_card<T: Styled>(dk: bool, el: T) -> T {
    let p = palette(dk);
    el.border_1()
        .border_color(rgba(p.border))
        .bg(rgba(p.surface))
}

fn glass_input_surface<T: Styled>(dk: bool, el: T) -> T {
    let p = palette(dk);
    el.rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.border_strong))
        .bg(rgba(p.surface_elevated))
        .shadow_xs()
}

fn glass_primary_pill<T: Styled>(dk: bool, el: T) -> T {
    let p = palette(dk);
    el.rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.accent_border))
        .bg_linear_to_b()
        .gradient_from(rgba(p.accent_grad_from))
        .gradient_to(rgba(p.accent_grad_to))
        .shadow_sm()
}

fn glass_secondary_pill<T: Styled>(dk: bool, el: T) -> T {
    let p = palette(dk);
    el.rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.border))
        .bg(rgba(p.surface_glass_strong))
        .shadow_xs()
}

fn glass_accent_pill<T: Styled>(dk: bool, el: T) -> T {
    let p = palette(dk);
    el.rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.accent_border))
        .bg(rgba(p.accent_soft))
}

fn glass_dark_pill<T: Styled>(el: T) -> T {
    el.rounded(px(RAD_PILL))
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
    is_dk: bool,
    label: String,
    selected: Signal<String>,
    value: String,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let p = palette(is_dk);
    let border_value = value.clone();
    let bg_value = value.clone();
    let text_value = value;
    view()
        .flex_shrink_0()
        .h(px(36.0))
        .px(px(SP_4))
        .items_center()
        .justify_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(move || {
            if selected.get() == border_value {
                rgba(p.accent_border)
            } else {
                rgba(p.border)
            }
        })
        .bg(move || {
            if selected.get() == bg_value {
                rgb(p.accent_strong)
            } else {
                rgba(p.surface_glass_strong)
            }
        })
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.95).opacity(0.82))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(TEXT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if selected.get() == text_value {
                        rgb(p.text_on_accent)
                    } else {
                        rgb(p.text_primary)
                    }
                }),
        )
}

// ---------- Shared UI helpers (delegating to tokens / icons / ui) ----------

fn login_button(
    s: State,
    label: &'static str,
    primary: bool,
    busy: Signal<bool>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let base = view()
        .w_full()
        .h(px(SP_12))
        .items_center()
        .justify_center();
    let styled = if primary {
        glass_primary_pill(dk, base)
    } else {
        glass_accent_pill(dk, base)
    };
    press_transition(styled)
        .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
        .active(|style| style.scale(0.97).opacity(0.84))
        .on_press(move || {
            if !busy.get() {
                on_press();
            }
        })
        .child(
            text(label)
                .text_size(px(TEXT_BASE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if primary {
                    rgb(p.text_on_accent)
                } else {
                    rgb(p.accent_text)
                }),
        )
}

fn text_link(s: State, label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    press_transition(glass_secondary_pill(
        dk,
        view()
            .h(px(36.0))
            .px(px(SP_4))
            .items_center()
            .justify_center(),
    ))
    .active(|style| style.scale(0.95).opacity(0.80))
    .on_press(on_press)
    .child(
        text(label)
            .text_size(px(TEXT_MD))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.accent_text)),
    )
}

fn header_kubai_button(
    s: State,
    icon: IconName,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    icon_button(is_dark(s), icon, IconTone::Primary, on_press)
}

fn search_icon_button(s: State, on_press: impl Fn() + 'static) -> impl IntoElement {
    header_kubai_button(s, IconName::Search, on_press)
}

fn refresh_icon_button(s: State, on_press: impl Fn() + 'static) -> impl IntoElement {
    header_kubai_button(s, IconName::Refresh, on_press)
}

fn chevron_pill(s: State, label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    press_transition(glass_secondary_pill(
        dk,
        view()
            .h(px(36.0))
            .pl(px(SP_3))
            .pr(px(SP_2))
            .flex_shrink_0()
            .flex_row()
            .items_center()
            .gap(px(SP_1)),
    ))
    .active(|style| style.scale(0.95).opacity(0.80))
    .on_press(on_press)
    .child(
        text(label)
            .text_size(px(TEXT_SM))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text_primary)),
    )
    .child(kubai_icon(IconName::ChevronRight, 14.0, IconTone::Muted, dk))
}

fn page_header(
    s: State,
    title: &'static str,
    subtitle: impl IntoReactive<SharedString> + 'static,
    on_refresh: impl Fn() + 'static,
) -> impl IntoElement {
    let p = pal(s);
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(SP_3))
        .px(px(PAGE_X))
        .pt(px(SP_4))
        .pb(px(SP_3))
        .child(
            view()
                .flex_1()
                .gap(px(SP_1))
                .child(
                    text(title)
                        .text_size(px(TEXT_2XL))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(
                    text(subtitle)
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_SM))
                        .text_color(rgb(p.text_muted)),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_2))
                .child(refresh_icon_button(s, on_refresh))
                .child(search_icon_button(s, move || open_search(s))),
        )
}

/// Isolates a dynamic `when(...)` slot inside its own container so mounting or
/// unmounting it never forces sibling `scroll()` / `each()` subtrees to re-serialize.
fn isolated(child: impl IntoElement) -> impl IntoElement {
    view().child(child)
}

fn error_banner(s: State, message: Signal<String>, on_retry: impl Fn() + 'static) -> impl IntoElement {
    let on_retry: Rc<dyn Fn()> = Rc::new(on_retry);
    let dk = is_dark(s);
    let l = loc(s);
    view().child(when(
        move || !message.get().trim().is_empty(),
        move || {
            let retry = on_retry.clone();
            view()
                .mx(px(PAGE_X))
                .mb(px(SP_3))
                .child(error_banner_card(
                    dk,
                    message.get(),
                    tr(l, "重试", "Retry"),
                    move || retry(),
                ))
        },
    ))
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

fn poster_score_badge(is_dk: bool, vote: f64) -> impl IntoElement {
    view()
        .absolute()
        .right(px(SP_2))
        .bottom(px(SP_2))
        .child(rating_pill(is_dk, vote))
}

fn poster_score_badge_top(is_dk: bool, vote: f64) -> impl IntoElement {
    view()
        .absolute()
        .right(px(SP_2))
        .top(px(SP_2))
        .child(rating_pill(is_dk, vote))
}

fn grid_poster(is_dk: bool, src: Option<&str>, fallback_title: &str) -> impl IntoElement {
    let p = palette(is_dk);
    let mut poster = view()
        .w_full()
        .aspect_ratio(2.0 / 3.0)
        .rounded(px(RAD_MD))
        .overflow_hidden()
        .bg(rgba(p.poster_bg))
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
            view()
                .items_center()
                .gap(px(SP_2))
                .px(px(SP_2))
                .child(kubai_duotone(DuotoneIcon::Clapperboard, 28.0, is_dk))
                .child(
                    text(fallback_title.to_owned())
                        .number_of_lines(2u32)
                        .text_size(px(TEXT_XS))
                        .line_height(px(16.0))
                        .text_center()
                        .text_color(rgb(p.text_muted)),
                ),
        );
    }
    poster
}

fn poster_box(is_dk: bool, src: Option<&str>, width: f32, height: f32, radius: f32) -> impl IntoElement + use<> {
    let p = palette(is_dk);
    let mut frame = view()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(rgba(p.poster_bg))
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
        frame = frame.child(kubai_duotone(DuotoneIcon::Clapperboard, 28.0, is_dk));
    }
    frame
}

fn vote_positive(vote: Option<f64>) -> Option<f64> {
    match vote {
        Some(value) if value > 0.0 => Some(value),
        _ => None,
    }
}

fn is_near_scroll_bottom(ev: &ScrollEvent) -> bool {
    let content_h = ev.content_size.height.0;
    let view_h = ev.size.height.0;
    let offset_y = ev.offset.y.0;
    content_h > 0.0 && offset_y + view_h + 240.0 >= content_h
}

fn load_more_footer(
    s: State,
    has_more: Signal<bool>,
    busy: Signal<bool>,
    count: impl Fn() -> usize + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let on_press: Rc<dyn Fn()> = Rc::new(on_press);
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    view()
        .pt(px(SP_2))
        .pb(px(SP_2))
        .child(when(
            move || has_more.get(),
            move || {
                let on_press = on_press.clone();
                press_transition(glass_accent_pill(
                    dk,
                    view()
                        .h(px(SP_11))
                        .w_full()
                        .items_center()
                        .justify_center(),
                ))
                .opacity(move || if busy.get() { 0.6_f32 } else { 1.0_f32 })
                .active(|style| style.scale(0.97).opacity(0.82))
                .on_press(move || {
                    if !busy.get() {
                        on_press();
                    }
                })
                .child(
                    text(move || {
                        if busy.get() {
                            tr(l, "正在加载更多…", "Loading more…").to_string()
                        } else {
                            tr(l, "加载更多", "Load More").to_string()
                        }
                    })
                    .text_size(px(TEXT_MD))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.accent_text)),
                )
            },
        ))
        .child(when(
            move || !has_more.get() && count() > 0,
            move || {
                view().items_center().py(px(SP_2)).child(
                    text(move || {
                        if l == Locale::En {
                            format!("Showing all {} items", count())
                        } else {
                            format!("已展示全部 {} 项", count())
                        }
                    })
                    .text_size(px(TEXT_XS))
                    .text_color(rgb(p.text_muted)),
                )
            },
        ))
}

// ---------- App ----------

#[native_module("emby-portal-mp/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// 应用根组件（响应式跟随主题与语言切换，顶部挂载统一 Toast 层）。
#[component]
pub fn App() -> impl IntoElement {
    let state = State::new();
    view().flex_1().relative().child(dynamic(move || {
        let dk = is_dark(state);
        let _l = state.locale.get();
        app_canvas(
            dk,
            view()
                .flex_1()
                .relative()
                .child(when(
                    move || state.booting.get(),
                    move || boot_screen(state),
                ))
                .child(when(
                    move || !state.booting.get() && state.user.get().is_none(),
                    move || login_screen(state),
                ))
                .child(when(
                    move || !state.booting.get() && state.user.get().is_some(),
                    move || main_screen(state),
                ))
                .child(when(
                    move || state.confirm_action.get().is_some(),
                    move || confirm_modal_overlay(state),
                ))
                .child(when(
                    move || !state.toast_message.get().trim().is_empty(),
                    move || toast_banner(dk, state.toast_tone.get(), state.toast_message.get()),
                )),
        )
    }))
}

fn confirm_modal_overlay(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let action = s.confirm_action.get().unwrap_or(ConfirmAction::Logout);
    let (icon, title, message, confirm_label) = match action {
        ConfirmAction::UnbindEmby => (
            IconName::Alert,
            tr(l, "解除 Emby 绑定？", "Unlink Emby Account?").to_owned(),
            tr(
                l,
                "解除后将恢复为白名单授权身份，不影响已添加的个人订阅。",
                "Unlinking returns your profile to allowlist mode without removing your subscriptions.",
            )
            .to_owned(),
            tr(l, "确认解除", "Unlink").to_owned(),
        ),
        ConfirmAction::UnlinkWechat => (
            IconName::Alert,
            tr(l, "解除微信关联？", "Unlink WeChat?").to_owned(),
            tr(
                l,
                "解除后，所有通过此关联登录的设备都会退出，下次需重新输入绑定码。",
                "Unlinking signs out all linked devices. You will need a bind code next time.",
            )
            .to_owned(),
            tr(l, "确认解除", "Unlink").to_owned(),
        ),
        ConfirmAction::Logout => (
            IconName::LogOut,
            tr(l, "退出当前账号？", "Sign out?").to_owned(),
            tr(
                l,
                "退出后需重新登录；微信一键登录关联会继续保留。",
                "You will need to sign in again. Your WeChat one-tap link will be preserved.",
            )
            .to_owned(),
            tr(l, "确认退出", "Sign Out").to_owned(),
        ),
        ConfirmAction::AdminDeleteUser => {
            let uname = s
                .admin_pending_delete_user
                .get()
                .map(|u| u.username)
                .unwrap_or_default();
            (
                IconName::Alert,
                match l {
                    Locale::Zh => format!("删除用户「{uname}」？"),
                    Locale::En => format!("Delete user \"{uname}\"?"),
                },
                tr(
                    l,
                    "将永久删除该用户的 Emby 账号，并清除门户绑定、微信关联与活动会话，此操作不可恢复。",
                    "This permanently deletes the Emby user, portal bindings, WeChat link, and active sessions.",
                )
                .to_owned(),
                tr(l, "永久删除", "Delete").to_owned(),
            )
        }
        ConfirmAction::AdminUnlinkUser => {
            let uname = s
                .admin_pending_unlink_user
                .get()
                .map(|u| u.username)
                .unwrap_or_default();
            (
                IconName::Alert,
                match l {
                    Locale::Zh => format!("踢下线「{uname}」？"),
                    Locale::En => format!("Unlink \"{uname}\"?"),
                },
                tr(
                    l,
                    "将解除该用户的小程序微信关联并立即使其活动会话下线，保留 Emby 账号与媒体库权限。",
                    "Removes their Mini Program WeChat link and ends active sessions while keeping the Emby account.",
                )
                .to_owned(),
                tr(l, "确认解绑", "Unlink").to_owned(),
            )
        }
    };
    confirm_dialog(
        dk,
        icon,
        title,
        message,
        s.confirm_error,
        confirm_label,
        tr(l, "取消", "Cancel"),
        s.confirm_busy,
        move || {
            s.admin_pending_delete_user.set(None);
            s.admin_pending_unlink_user.set(None);
            close_confirm(s);
        },
        move || match action {
            ConfirmAction::UnbindEmby => do_unbind_emby(s),
            ConfirmAction::UnlinkWechat => do_unlink_wechat(s),
            ConfirmAction::Logout => do_logout(s),
            ConfirmAction::AdminDeleteUser => do_admin_delete_user(s),
            ConfirmAction::AdminUnlinkUser => do_admin_unlink_user(s),
        },
    )
}

fn boot_screen(s: State) -> impl IntoElement {
    let p = pal(s);
    let l = loc(s);
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(SP_3))
        .child(
            view()
                .h(px(64.0))
                .w(px(64.0))
                .items_center()
                .justify_center()
                .rounded(px(RAD_XL))
                .border_1()
                .border_color(rgba(p.accent_border))
                .bg_linear_to_b()
                .gradient_from(rgba(p.accent_grad_from))
                .gradient_to(rgba(p.accent_grad_to))
                .shadow_md()
                .child(
                    text("E")
                        .text_size(px(TEXT_2XL))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_on_accent)),
                ),
        )
        .child(
            text(tr(l, "正在加载 Emby 门户…", "Loading Emby Portal…"))
                .text_size(px(TEXT_MD))
                .text_color(rgb(p.text_muted)),
        )
}

fn login_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let card_radius = RAD_2XL;
    let card_pad = SP_5;
    let inner_r = inner_radius(card_radius, card_pad);
    scroll().flex_1().child(
        view()
            .px(px(SP_6))
            .pt(px(SP_6))
            .pb(px(SP_8))
            .gap(px(SP_6))
            .child(
                // Top quick switchers for Language and Theme before signing in
                view()
                    .flex_row()
                    .items_center()
                    .justify_end()
                    .gap(px(SP_2))
                    .child(
                        press_transition(glass_secondary_pill(
                            dk,
                            view()
                                .h(px(36.0))
                                .px(px(SP_3))
                                .flex_row()
                                .items_center()
                                .gap(px(SP_1)),
                        ))
                        .active(|st| st.scale(0.94).opacity(0.80))
                        .on_press(move || {
                            let next = if loc(s) == Locale::Zh {
                                Locale::En
                            } else {
                                Locale::Zh
                            };
                            set_locale(s, next);
                        })
                        .child(kubai_icon(IconName::Globe, 15.0, IconTone::Primary, dk))
                        .child(
                            text(if l == Locale::Zh { "EN" } else { "中文" })
                                .text_size(px(TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary)),
                        ),
                    )
                    .child(icon_button(
                        dk,
                        if dk { IconName::Sun } else { IconName::Moon },
                        IconTone::Primary,
                        move || {
                            let next = if is_dark(s) {
                                ThemePref::Light
                            } else {
                                ThemePref::Dark
                            };
                            set_theme_pref(s, next);
                        },
                    )),
            )
            .child(
                view()
                    .items_center()
                    .pt(px(SP_4))
                    .gap(px(SP_3))
                    .child(
                        view()
                            .h(px(64.0))
                            .w(px(64.0))
                            .items_center()
                            .justify_center()
                            .rounded(px(RAD_XL))
                            .border_1()
                            .border_color(rgba(p.accent_border))
                            .bg_linear_to_b()
                            .gradient_from(rgba(p.accent_grad_from))
                            .gradient_to(rgba(p.accent_grad_to))
                            .shadow_md()
                            .child(
                                text("E")
                                    .text_size(px(TEXT_2XL))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.text_on_accent)),
                            ),
                    )
                    .child(
                        text(tr(l, "Emby 门户", "Emby Portal"))
                            .text_size(px(TEXT_2XL))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text_primary)),
                    )
                    .child(
                        text(tr(l, "订阅追更 · 媒体库浏览", "Subscriptions & Media Library"))
                            .text_size(px(TEXT_MD))
                            .text_color(rgb(p.text_muted)),
                    ),
            )
            .child(
                enter_rise(
                    surface_card(dk, SurfaceKind::GlassStrong, card_radius, card_pad)
                        .gap(px(SP_3)),
                    DUR_DIALOG,
                )
                    .child(login_button(
                        s,
                        tr(l, "微信一键登录", "Sign in with WeChat"),
                        true,
                        s.login_busy,
                        move || do_login(s, LoginMode::Wechat),
                    ))
                    .child(when(
                        move || !s.login_error.get().trim().is_empty(),
                        move || {
                            enter_drop(
                                styled_surface(
                                    view().p(px(SP_3)),
                                    dk,
                                    SurfaceKind::Danger,
                                    inner_r,
                                )
                                .flex_row()
                                .items_center()
                                .gap(px(SP_2)),
                            )
                            .child(kubai_icon(IconName::Alert, 16.0, IconTone::Danger, dk))
                            .child(
                                text(move || s.login_error.get())
                                    .flex_1()
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(18.0))
                                    .text_color(rgb(p.danger_text)),
                            )
                        },
                    ))
                    .child(when(move || s.login_busy.get(), move || {
                        text(move || {
                            if s.show_register.get() {
                                tr(l, "正在创建 Emby 账号…", "Creating Emby account…")
                            } else {
                                tr(l, "正在验证身份…", "Verifying account…")
                            }
                        })
                        .text_size(px(TEXT_SM))
                        .text_center()
                        .text_color(rgb(p.text_muted))
                    }))
                    .child(when(
                        move || !s.show_bind_code.get() && !s.show_register.get(),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .justify_center()
                                .gap(px(SP_3))
                                .pt(px(SP_1))
                                .child(text_link(
                                    s,
                                    tr(l, "使用绑定码登录", "Bind Code Sign-in"),
                                    move || {
                                        s.login_error.set(String::new());
                                        s.show_register.set(false);
                                        s.show_bind_code.set(true);
                                    },
                                ))
                                .child(
                                    text("·")
                                        .text_size(px(TEXT_SM))
                                        .text_color(rgb(p.text_muted)),
                                )
                                .child(text_link(
                                    s,
                                    tr(l, "邀请码注册 Emby", "Register Emby"),
                                    move || {
                                        s.login_error.set(String::new());
                                        s.show_bind_code.set(false);
                                        s.show_register.set(true);
                                    },
                                ))
                        },
                    ))
                    .child(when(
                        move || s.show_bind_code.get(),
                        move || {
                            enter_rise(
                                view()
                                    .gap(px(SP_3))
                                    .pt(px(SP_2)),
                                DUR_MD,
                            )
                            .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            text(tr(l, "使用绑定码登录", "Bind Code Sign-in"))
                                                .text_size(px(TEXT_LG))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_primary)),
                                        )
                                        .child(text_link(
                                            s,
                                            tr(l, "收起", "Hide"),
                                            move || s.show_bind_code.set(false),
                                        )),
                                )
                                .child(
                                    text(tr(
                                        l,
                                        "首次使用请在公众号发送「绑定」，输入 6 位绑定码关联当前微信，之后可直接一键登录。",
                                        "Send \"Bind\" in the official account to get a 6-digit code and link your WeChat.",
                                    ))
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(18.0))
                                    .text_color(rgb(p.text_muted)),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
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
                                            .placeholder(tr(l, "输入 6 位绑定码", "Enter 6-digit code"))
                                            .max_length(6u32)
                                            .placeholder_color(rgb(p.text_muted))
                                            .caret_color(rgb(p.accent))
                                            .text_color(rgb(p.text_primary))
                                            .text_size(px(TEXT_XL))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .w_full()
                                            .h(px(SP_12))
                                            .px(px(SP_4))
                                            .text_center(),
                                    ),
                                )
                                .child(login_button(
                                    s,
                                    tr(l, "绑定微信并登录", "Link WeChat & Sign in"),
                                    false,
                                    s.login_busy,
                                    move || do_login(s, LoginMode::Link),
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(SP_3))
                                        .child(text_link(
                                            s,
                                            tr(l, "仅用绑定码登录", "Code-only Sign in"),
                                            move || do_login(s, LoginMode::CodeOnly),
                                        ))
                                        .child(
                                            text("·")
                                                .text_size(px(TEXT_SM))
                                                .text_color(rgb(p.text_muted)),
                                        )
                                        .child(text_link(
                                            s,
                                            tr(l, "邀请码注册 Emby", "Register Emby"),
                                            move || {
                                                s.login_error.set(String::new());
                                                s.show_bind_code.set(false);
                                                s.show_register.set(true);
                                            },
                                        )),
                                )
                        },
                    ))
                    .child(when(
                        move || s.show_register.get(),
                        move || {
                            enter_rise(
                                view()
                                    .gap(px(SP_3))
                                    .pt(px(SP_2)),
                                DUR_MD,
                            )
                            .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            text(tr(l, "邀请码注册 Emby", "Register Emby Account"))
                                                .text_size(px(TEXT_LG))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_primary)),
                                        )
                                        .child(text_link(
                                            s,
                                            tr(l, "收起", "Hide"),
                                            move || {
                                                s.reg_password.set(String::new());
                                                s.reg_password_confirm.set(String::new());
                                                s.show_register.set(false);
                                            },
                                        )),
                                )
                                .child(
                                    text(tr(
                                        l,
                                        "输入管理员提供的一次性邀请码，直接创建 Emby 账号并自动绑定当前微信登录（每个邀请码仅限使用 1 次）。",
                                        "Enter a one-time invite code to create an Emby account and link your WeChat automatically.",
                                    ))
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(18.0))
                                    .text_color(rgb(p.text_muted)),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
                                        input()
                                            .value(s.reg_invite_code)
                                            .on_change(move |val: &str| {
                                                s.reg_invite_code.set(val.trim().to_ascii_uppercase());
                                            })
                                            .placeholder(tr(l, "输入一次性邀请码", "One-time invite code"))
                                            .max_length(64u32)
                                            .placeholder_color(rgb(p.text_muted))
                                            .caret_color(rgb(p.accent))
                                            .text_color(rgb(p.text_primary))
                                            .text_size(px(TEXT_BASE))
                                            .w_full()
                                            .h(px(SP_11))
                                            .px(px(SP_4)),
                                    ),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
                                        input()
                                            .value(s.reg_username)
                                            .on_change(move |val: &str| {
                                                s.reg_username.set(val.to_owned());
                                            })
                                            .placeholder(tr(l, "Emby 用户名（2-32 位）", "Emby username (2–32 chars)"))
                                            .max_length(32u32)
                                            .placeholder_color(rgb(p.text_muted))
                                            .caret_color(rgb(p.accent))
                                            .text_color(rgb(p.text_primary))
                                            .text_size(px(TEXT_BASE))
                                            .w_full()
                                            .h(px(SP_11))
                                            .px(px(SP_4)),
                                    ),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
                                        input()
                                            .value(s.reg_password)
                                            .on_change(move |val: &str| {
                                                s.reg_password.set(val.to_owned());
                                            })
                                            .masked(true)
                                            .placeholder(tr(l, "设置密码（至少 6 位）", "Password (min 6 chars)"))
                                            .max_length(64u32)
                                            .placeholder_color(rgb(p.text_muted))
                                            .caret_color(rgb(p.accent))
                                            .text_color(rgb(p.text_primary))
                                            .text_size(px(TEXT_BASE))
                                            .w_full()
                                            .h(px(SP_11))
                                            .px(px(SP_4)),
                                    ),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
                                        input()
                                            .value(s.reg_password_confirm)
                                            .on_change(move |val: &str| {
                                                s.reg_password_confirm.set(val.to_owned());
                                            })
                                            .masked(true)
                                            .placeholder(tr(l, "再次输入密码确认", "Confirm password"))
                                            .max_length(64u32)
                                            .placeholder_color(rgb(p.text_muted))
                                            .caret_color(rgb(p.accent))
                                            .text_color(rgb(p.text_primary))
                                            .text_size(px(TEXT_BASE))
                                            .w_full()
                                            .h(px(SP_11))
                                            .px(px(SP_4)),
                                    ),
                                )
                                .child(login_button(
                                    s,
                                    tr(l, "创建账号并登录", "Create Account & Sign in"),
                                    false,
                                    s.login_busy,
                                    move || do_register_emby_login(s),
                                ))
                                .child(
                                    view().items_center().child(text_link(
                                        s,
                                        tr(l, "已有账号？使用绑定码登录", "Have an account? Use Bind Code"),
                                        move || {
                                            s.login_error.set(String::new());
                                            s.show_register.set(false);
                                            s.show_bind_code.set(true);
                                        },
                                    )),
                                )
                        },
                    )),
            )
            .child(
                view().items_center().child(
                    text(tr(
                        l,
                        "支持公众号白名单/绑定码登录，或凭一次性邀请码直连注册 Emby",
                        "Sign in via official account or register directly with a one-time Emby invite code",
                    ))
                    .text_size(px(TEXT_XS))
                    .line_height(px(16.0))
                    .text_color(rgb(p.text_muted))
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
        .opacity(1.0_f32)
        .translate_y(px(0.0))
        .transition()
        .duration(DUR_TAB)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .style_when(move || s.tab.get() != tab, |st| {
            st.invisible().opacity(0.0).translate_y(px(8.0))
        })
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
    // Only kick off initial post-login requests once; theme/locale switches reuse cached state.
    if !s.main_data_kicked.get() {
        s.main_data_kicked.set(true);
        load_home_all(s, false);
        load_subscriptions(s);
        load_subscription_history(s);
    }
    let current = s.tab.get();
    view()
        .relative()
        .flex_1()
        .overflow_hidden()
        .child(keep_alive_tab(
            s,
            Tab::Home,
            current == Tab::Home
                || current == Tab::Detail
                || current == Tab::Search
                || current == Tab::CategoryMore
                || current == Tab::Calendar
                || current == Tab::CalendarDay,
            move || home_screen(s),
        ))
        .child(keep_alive_tab(
            s,
            Tab::Subscriptions,
            current == Tab::Subscriptions,
            move || subscriptions_screen(s),
        ))
        .child(keep_alive_tab(s, Tab::Emby, current == Tab::Emby, move || {
            emby_screen(s)
        }))
        .child(keep_alive_tab(
            s,
            Tab::Profile,
            current == Tab::Profile,
            move || profile_screen(s),
        ))
        .child(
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
            view()
                .absolute()
                .inset(px(0.0))
                .style_when(
                    move || s.tab.get() != Tab::Calendar,
                    |st| st.invisible(),
                )
                .child(when(
                    move || {
                        s.tab.get() == Tab::Calendar
                            || s.nav_stack.get().contains(&Tab::Calendar)
                    },
                    move || calendar_screen(s),
                )),
        )
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .style_when(
                    move || s.tab.get() != Tab::CalendarDay,
                    |st| st.invisible(),
                )
                .child(when(
                    move || {
                        s.tab.get() == Tab::CalendarDay
                            || s.nav_stack.get().contains(&Tab::CalendarDay)
                    },
                    move || calendar_day_screen(s),
                )),
        )
        .child(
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
                .style_when(move || s.tab.get() != Tab::Admin, |st| st.invisible())
                .child(when(
                    move || s.tab.get() == Tab::Admin || s.nav_stack.get().contains(&Tab::Admin),
                    move || admin_screen(s),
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
    let app_dark = is_dark(s);
    let l = loc(s);
    let dock_dark = move || app_dark || s.tab.get() == Tab::Detail;
    let p_light = LIGHT_PALETTE;
    let p_dark = DARK_PALETTE;
    view()
        .absolute()
        .left(px(PAGE_X))
        .right(px(PAGE_X))
        .bottom(px(SP_4))
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(move || {
            if dock_dark() {
                rgba(p_dark.dock_border)
            } else {
                rgba(p_light.border)
            }
        })
        .bg(move || {
            if dock_dark() {
                rgba(p_dark.dock_bg)
            } else {
                rgba(p_light.dock_bg)
            }
        })
        .backdrop_blur(px(16.0))
        .backdrop_saturate(1.6)
        .shadow_md()
        .transition_colors()
        .duration(DUR_MD)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .p(px(SP_1))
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
                        .rounded(px(RAD_PILL))
                        .border_1()
                        .border_color(move || {
                            if dock_dark() {
                                rgba(p_dark.accent_border)
                            } else {
                                rgba(p_light.accent_border)
                            }
                        })
                        .bg(move || {
                            if dock_dark() {
                                rgba(p_dark.accent_soft)
                            } else {
                                rgba(p_light.accent_soft)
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
                        .duration(DUR_MD)
                        .ease_bezier(
                            EASE_OUT_STRONG[0],
                            EASE_OUT_STRONG[1],
                            EASE_OUT_STRONG[2],
                            EASE_OUT_STRONG[3],
                        ),
                )
                .child(nav_item(
                    s,
                    tr(l, "首页", "Home"),
                    IconName::Home,
                    app_dark,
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
                    tr(l, "订阅", "Subs"),
                    IconName::Bookmark,
                    app_dark,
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
                    tr(l, "媒体库", "Library"),
                    IconName::Film,
                    app_dark,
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
                    tr(l, "我的", "Profile"),
                    IconName::User,
                    app_dark,
                    move || active_main_tab(s) == Tab::Profile,
                    || false,
                    move || switch_main_tab(s, Tab::Profile),
                )),
        )
}

fn nav_item(
    s: State,
    label: &'static str,
    icon: IconName,
    app_dark: bool,
    active: impl Fn() -> bool + Clone + 'static,
    show_dot: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active_on = active.clone();
    let active_off = active.clone();
    let is_dk_now = move || app_dark || s.tab.get() == Tab::Detail;
    press_transition(
        view()
            .relative()
            .flex_1()
            .items_center()
            .gap(px(SP_1))
            .py(px(SP_2))
            .rounded(px(RAD_PILL)),
    )
    .active(|st| st.scale(0.92).opacity(0.80))
    .on_press(on_press)
        .child(
            view()
                .relative()
                .w(px(20.0))
                .h(px(20.0))
                .child(
                    view()
                        .absolute()
                        .inset(px(0.0))
                        .items_center()
                        .justify_center()
                        .style_when(move || !active_on(), |st| st.invisible())
                        .child(kubai_icon_filled(icon, 20.0, IconTone::Accent, app_dark)),
                )
                .child(
                    view()
                        .absolute()
                        .inset(px(0.0))
                        .items_center()
                        .justify_center()
                        .style_when(move || active_off(), |st| st.invisible())
                        .child(kubai_icon(icon, 20.0, IconTone::Muted, app_dark)),
                )
                .child(when(show_dot, move || {
                    view()
                        .absolute()
                        .top(px(-2.0))
                        .right(px(-2.0))
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded(px(RAD_PILL))
                        .bg(rgb(LIGHT_PALETTE.danger_text))
                })),
        )
        .child(
            text(label)
                .text_size(px(TEXT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    let p = palette(is_dk_now());
                    if active() {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_muted)
                    }
                }),
        )
}

// ---------- Home screen (TV Calendar + Horizontal Category Rails) ----------

fn trending_category_label(s: State, category: &str) -> &'static str {
    localize_category_title(loc(s), category)
}

fn calendar_day_short_date_loc(l: Locale, day: &CalendarDay) -> String {
    if let Some((_, m, d)) = parse_ymd(&day.date) {
        return format_short_month_day(l, m, d);
    }
    if let Some((m, d)) = parse_md(&day.short_date) {
        return format_short_month_day(l, m, d);
    }
    calendar_day_short_date(day)
}

fn format_month_label_loc(l: Locale, ym: &str) -> String {
    if let Some((y, m)) = parse_ym_year_month(ym) {
        return i18n::format_month_label(l, y, m);
    }
    format_month_label(ym)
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
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let vote_val = vote_positive(candidate.vote);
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
        i18n::localize_media_type(l, &candidate.media_type)
    };
    let cand_for_press = candidate.clone();
    let cand_for_sub = candidate.clone();

    let mut poster = view()
        .relative()
        .w(px(112.0))
        .h(px(168.0))
        .rounded(px(RAD_MD))
        .overflow_hidden()
        .bg(rgba(p.poster_bg))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(candidate.poster.as_deref()) {
        poster = poster.child(
            image(url)
                .w(px(112.0))
                .h(px(168.0))
                .object_fit(ResizeMode::Cover),
        );
    } else {
        poster = poster.child(
            view()
                .items_center()
                .gap(px(SP_2))
                .px(px(SP_2))
                .child(kubai_duotone(DuotoneIcon::Clapperboard, 28.0, dk))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(2u32)
                        .text_size(px(TEXT_XS))
                        .line_height(px(16.0))
                        .text_center()
                        .text_color(rgb(p.text_muted)),
                ),
        );
    }
    poster = poster.child(when(
        move || is_candidate_subscribed(s, &cand_for_sub),
        move || {
            view()
                .absolute()
                .top(px(SP_2))
                .left(px(SP_2))
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(inner_radius(RAD_MD, SP_2)))
                .bg(rgb(p.accent_strong))
                .child(
                    text(tr(l, "已订", "Sub"))
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_on_accent)),
                )
        },
    ));
    if !candidate.episode_label.trim().is_empty() {
        poster = poster.child(
            view()
                .absolute()
                .bottom(px(SP_2))
                .left(px(SP_2))
                .max_w(px(96.0))
                .overflow_hidden()
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(inner_radius(RAD_MD, SP_2)))
                .bg(rgba(p.scrim_strong))
                .child(
                    text(candidate.episode_label.trim().to_string())
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x6ee7b7)),
                ),
        );
    }
    if let Some(v) = vote_val {
        poster = poster.child(poster_score_badge_top(dk, v));
    }

    press_transition(
        view()
            .w(px(112.0))
            .flex_shrink_0()
            .gap(px(SP_2)),
    )
    .active(|style| style.scale(0.97).opacity(0.86))
        .on_press(move || open_candidate_detail(s, cand_for_press.clone()))
        .child(poster)
        .child(
            view()
                .gap(px(SP_1))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_MD))
                        .line_height(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(
                    text(subtitle)
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_XS))
                        .line_height(px(15.0))
                        .text_color(rgb(p.text_muted)),
                ),
        )
}

fn filter_calendar_days_with(
    days: Vec<CalendarDay>,
    only_my_subs: bool,
    predicate: impl Fn(&Candidate) -> bool,
) -> Vec<CalendarDay> {
    if !only_my_subs {
        return days;
    }
    days.into_iter()
        .map(|mut d| {
            d.items.retain(|it| predicate(it));
            d
        })
        .collect()
}

fn filter_calendar_days_for_state(s: State, days: Vec<CalendarDay>) -> Vec<CalendarDay> {
    filter_calendar_days_with(days, s.calendar_only_my_subs.get(), |it| {
        is_candidate_subscribed(s, it)
    })
}

fn filter_calendar_cache_for_state(
    s: State,
    cache: Vec<(String, Vec<CalendarDay>)>,
) -> Vec<(String, Vec<CalendarDay>)> {
    if !s.calendar_only_my_subs.get() {
        return cache;
    }
    cache
        .into_iter()
        .map(|(ym, days)| (ym, filter_calendar_days_for_state(s, days)))
        .collect()
}

fn calendar_effective_days(s: State) -> Vec<CalendarDay> {
    let monthly = s.calendar_month_days.get();
    let raw = if !monthly.is_empty() {
        monthly
    } else {
        s.calendar_days.get()
    };
    filter_calendar_days_for_state(s, raw)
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
        day: Option<CalendarDay>,
    },
}

fn lookup_cached_calendar_day(
    month_cache: &[(String, Vec<CalendarDay>)],
    month_ym: &str,
    date_str: &str,
) -> Option<CalendarDay> {
    month_cache
        .iter()
        .find(|(m, _)| m == month_ym)
        .and_then(|(_, days)| days.iter().find(|d| d.date == date_str).cloned())
}

fn build_month_weeks_with_adjacent(
    monthly: Vec<CalendarDay>,
    first_weekday: i64,
    month_ym: &str,
    month_cache: &[(String, Vec<CalendarDay>)],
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
                let date_str = format!("{py:04}-{pm:02}-{d:02}");
                let cached_day = lookup_cached_calendar_day(month_cache, &prev_ym, &date_str);
                cells.push(CalendarGridCell::Adjacent {
                    month: prev_ym.clone(),
                    date: date_str,
                    day_num: d,
                    day: cached_day,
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
            let date_str = format!("{ny:04}-{nm:02}-{next_d:02}");
            let cached_day = lookup_cached_calendar_day(month_cache, next_ym, &date_str);
            cells.push(CalendarGridCell::Adjacent {
                month: next_ym.clone(),
                date: date_str,
                day_num: next_d,
                day: cached_day,
            });
        } else {
            cells.push(CalendarGridCell::Adjacent {
                month: String::new(),
                date: String::new(),
                day_num: next_d,
                day: None,
            });
        }
        next_d += 1;
    }
    cells.chunks(7).map(|chunk| chunk.to_vec()).collect()
}

fn calendar_month_weeks(s: State) -> Vec<Vec<CalendarGridCell>> {
    let monthly = filter_calendar_days_for_state(s, s.calendar_month_days.get());
    if monthly.is_empty() {
        let weekly = filter_calendar_days_for_state(s, s.calendar_days.get());
        if weekly.is_empty() {
            return Vec::new();
        }
        return vec![weekly.into_iter().map(CalendarGridCell::Current).collect()];
    }
    let cache = filter_calendar_cache_for_state(s, s.calendar_month_cache.get());
    build_month_weeks_with_adjacent(
        monthly,
        s.calendar_first_weekday.get(),
        &s.calendar_month.get(),
        &cache,
    )
}

fn build_timeline_columns(
    anchor_month: &str,
    current_days: Vec<CalendarDay>,
    month_cache: &[(String, Vec<CalendarDay>)],
) -> Vec<CalendarDay> {
    if current_days.is_empty() {
        return Vec::new();
    }
    let mut prev_chunks: Vec<&Vec<CalendarDay>> = Vec::new();
    let mut next_chunks: Vec<&Vec<CalendarDay>> = Vec::new();
    if anchor_month.trim().len() == 7 {
        let mut back_cursor = anchor_month.trim().to_string();
        while let Some(prev_ym) = shift_month_str(&back_cursor, -1) {
            let Some((_, prev_days)) = month_cache
                .iter()
                .find(|(m, days)| m == &prev_ym && !days.is_empty())
            else {
                break;
            };
            prev_chunks.push(prev_days);
            back_cursor = prev_ym;
        }
        prev_chunks.reverse();

        let mut fwd_cursor = anchor_month.trim().to_string();
        while let Some(next_ym) = shift_month_str(&fwd_cursor, 1) {
            let Some((_, next_days)) = month_cache
                .iter()
                .find(|(m, days)| m == &next_ym && !days.is_empty())
            else {
                break;
            };
            next_chunks.push(next_days);
            fwd_cursor = next_ym;
        }
    }

    let mut result: Vec<CalendarDay> = Vec::with_capacity(
        current_days.len()
            + prev_chunks.iter().map(|c| c.len()).sum::<usize>()
            + next_chunks.iter().map(|c| c.len()).sum::<usize>(),
    );
    for chunk in prev_chunks {
        for day in chunk {
            if !result.iter().any(|existing| existing.date == day.date) {
                result.push(day.clone());
            }
        }
    }
    for day in current_days {
        if !result.iter().any(|existing| existing.date == day.date) {
            result.push(day);
        }
    }
    for chunk in next_chunks {
        for day in chunk {
            if !result.iter().any(|existing| existing.date == day.date) {
                result.push(day.clone());
            }
        }
    }
    result
}

fn calendar_timeline_columns(s: State) -> Vec<CalendarDay> {
    let days = calendar_effective_days(s);
    let anchor_month = s.calendar_month.get();
    let cache = filter_calendar_cache_for_state(s, s.calendar_month_cache.get());
    build_timeline_columns(&anchor_month, days, &cache)
}

fn calendar_cell_view(s: State, cell_data: CalendarGridCell) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let cell_r = inner_radius(RAD_XL, SP_2); // 20 - 8 = 12 (concentric inside calendar card)
    let pill_r = inner_radius(cell_r, SP_1); // 12 - 4 = 8 -> 4 for compact mini pills
    let day = match cell_data {
        CalendarGridCell::Current(d) => d,
        CalendarGridCell::Adjacent {
            month,
            date,
            day_num,
            day: adj_day,
        } => {
            let target_month = month.clone();
            let target_date = date.clone();
            let adj_total = adj_day.as_ref().map(|d| d.items.len()).unwrap_or(0);
            let mut adj_cell = view()
                .flex_1()
                .min_w(px(0.0))
                .h(px(52.0))
                .p(px(SP_1))
                .justify_between()
                .items_center()
                .rounded(px(cell_r))
                .border_1()
                .border_color(rgba(p.border_subtle))
                .bg(rgba(p.surface_subtle))
                .opacity(0.58)
                .transition()
                .duration(DUR_FAST)
                .ease_bezier(
                    EASE_OUT_STRONG[0],
                    EASE_OUT_STRONG[1],
                    EASE_OUT_STRONG[2],
                    EASE_OUT_STRONG[3],
                )
                .active(|style| style.scale(0.94).opacity(0.82))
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
                    text(day_num.to_string())
                        .text_size(px(TEXT_XS))
                        .line_height(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.text_muted)),
                );
            let mini_r = if pill_r > RAD_XS { RAD_XS } else { pill_r };
            if adj_total > 0 {
                let count_label = if l == Locale::En {
                    format!("{adj_total}")
                } else {
                    format!("{adj_total}部")
                };
                adj_cell = adj_cell.child(
                    view()
                        .px(px(SP_1))
                        .py(px(1.5))
                        .rounded(px(mini_r))
                        .bg(rgba(p.surface_muted))
                        .items_center()
                        .justify_center()
                        .child(
                            text(count_label)
                                .number_of_lines(1u32)
                                .text_size(px(10.0))
                                .line_height(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_secondary)),
                        ),
                );
            }
            return adj_cell;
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
        .h(px(52.0))
        .p(px(SP_1))
        .justify_between()
        .rounded(px(cell_r))
        .border_1()
        .border_color(move || {
            if s.calendar_selected_date.get() == date_for_border {
                rgb(p.accent_strong)
            } else if is_today {
                rgba(p.accent_border)
            } else if total_items > 0 {
                rgba(p.border)
            } else {
                rgba(p.border_subtle)
            }
        })
        .bg(move || {
            if s.calendar_selected_date.get() == date_for_bg {
                rgb(p.accent_strong)
            } else if is_today {
                rgba(p.accent_soft)
            } else if total_items > 0 {
                rgba(p.surface)
            } else {
                rgba(p.surface_subtle)
            }
        })
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.94).opacity(0.84))
        .on_press(move || {
            s.calendar_selected_date.set(date_for_press.clone());
            s.calendar_weekday.set(day_wd);
        })
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(day_num_text)
                        .text_size(px(TEXT_XS))
                        .line_height(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || {
                            if s.calendar_selected_date.get() == date_for_num {
                                rgb(p.text_on_accent)
                            } else if is_today {
                                rgb(p.accent_text)
                            } else if total_items > 0 {
                                rgb(p.text_primary)
                            } else {
                                rgb(p.text_muted)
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
                            .rounded(px(RAD_PILL))
                            .bg(move || {
                                if s.calendar_selected_date.get() == date_dot_inner {
                                    rgb(0xa7f3d0)
                                } else {
                                    rgb(p.accent)
                                }
                            })
                    },
                )),
        );

    let mini_r = if pill_r > RAD_XS { RAD_XS } else { pill_r };
    if total_items > 0 {
        let count_label = if l == Locale::En {
            format!("{total_items}")
        } else {
            format!("{total_items}部")
        };
        let d_bg = day_date.clone();
        let d_tx = day_date;
        cell = cell.child(
            view()
                .w_full()
                .px(px(SP_1))
                .py(px(1.5))
                .rounded(px(mini_r))
                .items_center()
                .justify_center()
                .bg(move || {
                    if s.calendar_selected_date.get() == d_bg {
                        rgba(0xffffff28)
                    } else if has_sub {
                        rgba(p.accent_soft_strong)
                    } else {
                        rgba(p.surface_muted)
                    }
                })
                .child(
                    text(count_label)
                        .number_of_lines(1u32)
                        .text_size(px(10.0))
                        .line_height(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || {
                            if s.calendar_selected_date.get() == d_tx {
                                rgb(p.text_on_accent)
                            } else if has_sub {
                                rgb(p.accent_text)
                            } else {
                                rgb(p.text_secondary)
                            }
                        }),
                ),
        );
    }

    cell
}

fn timeline_item_row(s: State, candidate: Candidate) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let vote_val = vote_positive(candidate.vote);
    let ep = candidate.episode_label.trim().to_string();
    let kind_label = if !ep.is_empty() {
        ep
    } else {
        i18n::localize_media_type(l, &candidate.media_type)
    };
    let is_ep = !candidate.episode_label.trim().is_empty();
    let cand_press = candidate.clone();
    let cand_sub = candidate.clone();

    let row_r = inner_radius(RAD_LG, SP_2); // 16 - 8 = 8
    let thumb_r = inner_radius(row_r, SP_1); // 4

    let mut thumb = view()
        .w(px(36.0))
        .h(px(52.0))
        .flex_shrink_0()
        .rounded(px(thumb_r))
        .overflow_hidden()
        .bg(rgba(p.poster_bg))
        .items_center()
        .justify_center();
    if let Some(url) = image_url(candidate.poster.as_deref()) {
        thumb = thumb.child(
            image(url)
                .w(px(36.0))
                .h(px(52.0))
                .object_fit(ResizeMode::Cover),
        );
    } else {
        thumb = thumb.child(kubai_duotone(DuotoneIcon::Clapperboard, 18.0, dk));
    }

    view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(SP_2))
        .p(px(SP_2))
        .rounded(px(row_r))
        .overflow_hidden()
        .bg(rgba(p.surface))
        .border_1()
        .border_color(rgba(p.border_subtle))
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.98).opacity(0.84))
        .on_press(move || open_candidate_detail(s, cand_press.clone()))
        .child(thumb)
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .gap(px(SP_1))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(2u32)
                        .text_size(px(TEXT_SM))
                        .line_height(px(16.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(
                    view()
                        .w_full()
                        .min_w(px(0.0))
                        .flex_row()
                        .items_center()
                        .gap(px(SP_1))
                        .overflow_hidden()
                        .child(
                            view()
                                .min_w(px(0.0))
                                .overflow_hidden()
                                .px(px(SP_1))
                                .py(px(1.5))
                                .rounded(px(RAD_XS))
                                .bg(if is_ep {
                                    rgba(p.accent_soft)
                                } else {
                                    rgba(p.surface_subtle)
                                })
                                .child(
                                    text(kind_label)
                                        .number_of_lines(1u32)
                                        .text_size(px(TEXT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if is_ep {
                                            rgb(p.accent_text)
                                        } else {
                                            rgb(p.text_muted)
                                        }),
                                ),
                        )
                        .child(when(
                            move || vote_val.is_some(),
                            move || {
                                let v = vote_val.unwrap_or(0.0);
                                view()
                                    .flex_shrink_0()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(2.0))
                                    .child(kubai_icon_filled(
                                        IconName::Star,
                                        10.0,
                                        IconTone::Amber,
                                        dk,
                                    ))
                                    .child(
                                        text(format!("{v:.1}"))
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.warning_text)),
                                    )
                            },
                        ))
                        .child(when(
                            move || is_candidate_subscribed(s, &cand_sub),
                            move || {
                                view()
                                    .flex_shrink_0()
                                    .px(px(SP_1))
                                    .py(px(1.5))
                                    .rounded(px(RAD_XS))
                                    .bg(rgb(p.accent_strong))
                                    .child(
                                        text(tr(l, "已订", "Sub"))
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.text_on_accent)),
                                    )
                            },
                        )),
                ),
        )
}

const TIMELINE_COLUMN_WIDTH: f32 = 240.0;
const TIMELINE_COLUMN_GAP: f32 = 12.0;
const TIMELINE_COLUMN_HEIGHT: f32 = 384.0;

fn calendar_timeline_skeleton_column(dk: bool) -> impl IntoElement {
    let p = palette(dk);
    let inner_r = inner_radius(RAD_LG, SP_2);
    let thumb_r = inner_radius(inner_r, SP_1);

    let mut col = enter_fade(
        view()
            .w(px(TIMELINE_COLUMN_WIDTH))
            .h(px(TIMELINE_COLUMN_HEIGHT))
            .flex_shrink_0()
            .p(px(SP_2))
            .gap(px(SP_2))
            .rounded(px(RAD_LG))
            .border_1()
            .border_color(rgba(p.border))
            .bg(rgba(p.surface_glass)),
        DUR_TAB,
    )
    .child(
        view()
            .flex_row()
            .items_center()
            .justify_between()
            .pb(px(SP_1))
            .border_b_1()
            .border_color(rgba(p.divider))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_1))
                    .child(skeleton_box(dk, Some(64.0), 16.0, RAD_SM))
                    .child(skeleton_box(dk, Some(28.0), 14.0, RAD_SM)),
            )
            .child(skeleton_box(dk, Some(26.0), 14.0, RAD_SM)),
    );

    let mut list = view().flex_1().gap(px(SP_2));
    for _ in 0..4 {
        list = list.child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(SP_2))
                .p(px(SP_2))
                .rounded(px(inner_r))
                .bg(rgba(p.surface))
                .border_1()
                .border_color(rgba(p.border_subtle))
                .child(skeleton_box(dk, Some(40.0), 56.0, thumb_r))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(SP_2))
                        .child(skeleton_box(dk, None, 13.0, RAD_SM))
                        .child(skeleton_box(dk, Some(66.0), 11.0, RAD_SM)),
                ),
        );
    }

    col = col
        .child(list)
        .child(skeleton_box(dk, None, 32.0, inner_r));
    col
}

fn calendar_timeline_column(s: State, day: CalendarDay) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let short_date = calendar_day_short_date_loc(l, &day);
    let wd_label = weekday_label(l, day.weekday);
    let is_today = day.is_today;
    let day_ym: String = day.date.chars().take(7).collect();
    let is_cross_month_start = day.day_num == 1 && !day_ym.is_empty();
    let cross_month_tag = if is_cross_month_start {
        if let Some((_, m)) = parse_ym_year_month(&day_ym) {
            if l == Locale::En {
                format_short_month_day(l, m, 1)
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string()
            } else {
                month_short_cn(&day_ym)
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let total = day.items.len();
    let visible_items: Vec<Candidate> = day.items.iter().take(4).cloned().collect();
    let overflow = total.saturating_sub(visible_items.len());
    let day_for_more = day.clone();
    let inner_r = inner_radius(RAD_LG, SP_2);

    let mut col = view()
        .w(px(TIMELINE_COLUMN_WIDTH))
        .h(px(TIMELINE_COLUMN_HEIGHT))
        .flex_shrink_0()
        .p(px(SP_2))
        .gap(px(SP_2))
        .rounded(px(RAD_LG))
        .border_1()
        .border_color(if is_today || is_cross_month_start {
            rgba(p.accent_border)
        } else {
            rgba(p.border)
        })
        .bg(if is_today {
            rgba(p.surface_glass_tint)
        } else {
            rgba(p.surface_glass)
        })
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .pb(px(SP_1))
                .border_b_1()
                .border_color(if is_today || is_cross_month_start {
                    rgba(p.accent_border)
                } else {
                    rgba(p.divider)
                })
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_1))
                        .child(
                            text(short_date)
                                .text_size(px(TEXT_BASE))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_today || is_cross_month_start {
                                    rgb(p.accent_text)
                                } else {
                                    rgb(p.text_primary)
                                }),
                        )
                        .child(
                            text(wd_label)
                                .text_size(px(TEXT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_today {
                                    rgb(p.accent_text)
                                } else {
                                    rgb(p.text_muted)
                                }),
                        )
                        .child(when(
                            move || is_today,
                            move || {
                                view()
                                    .px(px(SP_1))
                                    .py(px(1.5))
                                    .rounded(px(RAD_XS))
                                    .bg(rgb(p.accent_strong))
                                    .child(
                                        text(tr(l, "今天", "Today"))
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.text_on_accent)),
                                    )
                            },
                        ))
                        .child(when(
                            move || !is_today && is_cross_month_start,
                            move || {
                                view()
                                    .px(px(SP_1))
                                    .py(px(1.5))
                                    .rounded(px(RAD_XS))
                                    .bg(rgba(p.accent_soft))
                                    .child(
                                        text(cross_month_tag.clone())
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.accent_text)),
                                    )
                            },
                        )),
                )
                .child(when(
                    move || total > 0,
                    move || {
                        let cnt = if l == Locale::En {
                            format!("{total}")
                        } else {
                            format!("{total}部")
                        };
                        text(cnt)
                            .text_size(px(TEXT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_today {
                                rgb(p.accent_text)
                            } else {
                                rgb(p.text_muted)
                            })
                    },
                )),
        );

    if visible_items.is_empty() {
        let empty_tl = if s.calendar_only_my_subs.get() {
            tr(l, "暂无我的订阅", "No subscribed releases")
        } else {
            tr(l, "当天无更新", "No releases")
        };
        col = col.child(
            view().flex_1().items_center().justify_center().child(
                text(empty_tl)
                    .text_size(px(TEXT_SM))
                    .text_color(rgb(p.text_muted)),
            ),
        );
    } else {
        let mut body = view().flex_1().gap(px(SP_2));
        for item in visible_items {
            body = body.child(timeline_item_row(s, item));
        }
        col = col.child(body);
    }

    if overflow > 0 {
        let more_txt = if l == Locale::En {
            format!("View all {total}")
        } else {
            format!("查看全部 {total} 部")
        };
        col = col.child(
            view()
                .w_full()
                .h(px(32.0))
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(SP_1))
                .rounded(px(inner_r))
                .bg(rgba(p.accent_soft))
                .transition()
                .duration(DUR_FAST)
                .ease_bezier(
                    EASE_OUT_STRONG[0],
                    EASE_OUT_STRONG[1],
                    EASE_OUT_STRONG[2],
                    EASE_OUT_STRONG[3],
                )
                .active(|style| style.scale(0.96).opacity(0.82))
                .on_press(move || open_calendar_day(s, day_for_more.clone()))
                .child(
                    text(more_txt)
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.accent_text)),
                )
                .child(kubai_icon(IconName::ArrowRight, 12.0, IconTone::Accent, dk)),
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

fn month_stepper_pill(
    dk: bool,
    show_nav: impl Fn() -> bool + Copy + 'static,
    label: impl Fn() -> String + 'static,
    on_prev: impl Fn() + Copy + 'static,
    on_next: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let p = palette(dk);
    view()
        .h(px(36.0))
        .px(px(SP_1))
        .flex_row()
        .items_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.border_subtle))
        .bg(rgba(p.surface_subtle))
        .child(when(show_nav, move || {
            press_transition(
                view()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded(px(RAD_PILL))
                    .items_center()
                    .justify_center(),
            )
            .active(|style| style.scale(0.9).opacity(0.65))
            .on_press(on_prev)
            .child(kubai_icon(IconName::ChevronLeft, 14.0, IconTone::Primary, dk))
        }))
        .child(
            text(label)
                .px(px(SP_1))
                .number_of_lines(1u32)
                .text_size(px(TEXT_SM))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text_primary)),
        )
        .child(when(show_nav, move || {
            press_transition(
                view()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded(px(RAD_PILL))
                    .items_center()
                    .justify_center(),
            )
            .active(|style| style.scale(0.9).opacity(0.65))
            .on_press(on_next)
            .child(kubai_icon(IconName::ChevronRight, 14.0, IconTone::Primary, dk))
        }))
}

fn home_calendar_section(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    view().child(when(
        move || !calendar_effective_days(s).is_empty(),
        move || {
            view()
                .pb(px(SP_5))
                .gap(px(SP_3))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(PAGE_X))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_2))
                                .child(
                                    text(tr(l, "放送日历", "Calendar"))
                                        .text_size(px(TEXT_XL))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(p.text_primary)),
                                )
                                .child(
                                    press_transition(
                                        view()
                                            .h(px(26.0))
                                            .px(px(SP_2))
                                            .flex_row()
                                            .items_center()
                                            .gap(px(2.0))
                                            .rounded(px(RAD_PILL))
                                            .border_1()
                                            .border_color(rgba(p.accent_border))
                                            .bg(rgba(p.accent_soft)),
                                    )
                                    .active(|style| style.scale(0.95).opacity(0.82))
                                    .on_press(move || open_calendar_screen(s))
                                    .child(
                                        text(tr(l, "完整日历", "Full"))
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.accent_text)),
                                    )
                                    .child(kubai_icon(
                                        IconName::ArrowRight,
                                        11.0,
                                        IconTone::Accent,
                                        dk,
                                    )),
                                ),
                        )
                        .child(
                            segment_track(dk)
                                .child(segment_item(
                                    dk,
                                    tr(l, "月历", "Month"),
                                    Some(IconName::Calendar),
                                    move || s.calendar_mode.get() != "timeline",
                                    false,
                                    move || set_calendar_mode(s, "calendar"),
                                ))
                                .child(segment_item(
                                    dk,
                                    tr(l, "时间轴", "Timeline"),
                                    Some(IconName::Clock),
                                    move || s.calendar_mode.get() == "timeline",
                                    false,
                                    move || set_calendar_mode(s, "timeline"),
                                )),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(PAGE_X))
                        .child(month_stepper_pill(
                            dk,
                            move || !s.calendar_month.get().is_empty(),
                            move || {
                                let disp = calendar_displayed_month(s);
                                let label = if !disp.is_empty() {
                                    format_month_label_loc(l, &disp)
                                } else {
                                    s.calendar_month_label.get()
                                };
                                if !label.is_empty() {
                                    label
                                } else {
                                    tr(l, "本周排期", "Schedule").to_string()
                                }
                            },
                            move || {
                                let base = calendar_displayed_month(s);
                                if let Some(prev) = shift_month_str(&base, -1) {
                                    if s.calendar_mode.get() == "timeline"
                                        && timeline_scroll_to_date(s, &format!("{prev}-01"), true)
                                    {
                                        s.calendar_timeline_user_scrolled.set(true);
                                        load_timeline_prev_month(s);
                                    } else {
                                        load_home_calendar_month(s, Some(prev), false);
                                    }
                                }
                            },
                            move || {
                                let base = calendar_displayed_month(s);
                                if let Some(next) = shift_month_str(&base, 1) {
                                    if s.calendar_mode.get() == "timeline"
                                        && timeline_scroll_to_date(s, &format!("{next}-01"), true)
                                    {
                                        s.calendar_timeline_user_scrolled.set(true);
                                        load_timeline_next_month(s);
                                    } else {
                                        load_home_calendar_month(s, Some(next), false);
                                    }
                                }
                            },
                        ))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .flex_shrink_0()
                                .gap(px(SP_2))
                                .child(when(
                                    move || {
                                        let today = s.calendar_today_date.get();
                                        if today.is_empty() {
                                            return false;
                                        }
                                        let disp_month = calendar_displayed_month(s);
                                        if s.calendar_mode.get() == "timeline" {
                                            let centered = s.calendar_timeline_centered_date.get();
                                            (!centered.is_empty() && centered != today)
                                                || (!disp_month.is_empty()
                                                    && !today.starts_with(&disp_month))
                                        } else {
                                            let sel = s.calendar_selected_date.get();
                                            (!disp_month.is_empty()
                                                && !today.starts_with(&disp_month))
                                                || (!sel.is_empty() && sel != today)
                                        }
                                    },
                                    move || {
                                        enter_fade(
                                            view()
                                                .h(px(36.0))
                                                .px(px(SP_2 + 2.0))
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(RAD_PILL))
                                                .border_1()
                                                .border_color(rgba(p.accent_border))
                                                .bg(rgba(p.accent_soft))
                                                .transition()
                                                .duration(DUR_FAST)
                                                .ease_bezier(
                                                    EASE_OUT_STRONG[0],
                                                    EASE_OUT_STRONG[1],
                                                    EASE_OUT_STRONG[2],
                                                    EASE_OUT_STRONG[3],
                                                )
                                                .active(|style| style.scale(0.95).opacity(0.82))
                                                .on_press(move || {
                                                    let today = s.calendar_today_date.get();
                                                    let cur_month = s.calendar_month.get();
                                                    if s.calendar_mode.get() == "timeline"
                                                        && !today.is_empty()
                                                        && timeline_scroll_to_date(
                                                            s, &today, true,
                                                        )
                                                    {
                                                        s.calendar_timeline_user_scrolled
                                                            .set(false);
                                                        s.calendar_timeline_anchor_date
                                                            .set(today.clone());
                                                        s.calendar_selected_date.set(today);
                                                        return;
                                                    }
                                                    s.calendar_timeline_visible_month
                                                        .set(String::new());
                                                    s.calendar_timeline_centered_date
                                                        .set(String::new());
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
                                                    text(tr(l, "返回今天", "Today"))
                                                        .text_size(px(TEXT_SM))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.accent_text)),
                                                ),
                                            DUR_FAST,
                                        )
                                    },
                                ))
                                .child(
                                    view()
                                        .h(px(36.0))
                                        .px(px(SP_3))
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(SP_1))
                                        .rounded(px(RAD_PILL))
                                        .border_1()
                                        .border_color(move || {
                                            if s.calendar_only_my_subs.get() {
                                                rgba(p.accent_border)
                                            } else {
                                                rgba(p.border_subtle)
                                            }
                                        })
                                        .bg(move || {
                                            if s.calendar_only_my_subs.get() {
                                                rgba(p.accent_soft)
                                            } else {
                                                rgba(p.surface_subtle)
                                            }
                                        })
                                        .transition()
                                        .duration(DUR_FAST)
                                        .ease_bezier(
                                            EASE_OUT_STRONG[0],
                                            EASE_OUT_STRONG[1],
                                            EASE_OUT_STRONG[2],
                                            EASE_OUT_STRONG[3],
                                        )
                                        .active(|style| style.scale(0.95).opacity(0.82))
                                        .on_press(move || toggle_calendar_only_my_subs(s))
                                        .child(when(
                                            move || s.calendar_only_my_subs.get(),
                                            move || {
                                                kubai_icon_filled(
                                                    IconName::Bookmark,
                                                    14.0,
                                                    IconTone::Accent,
                                                    dk,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || !s.calendar_only_my_subs.get(),
                                            move || {
                                                kubai_icon(
                                                    IconName::Bookmark,
                                                    14.0,
                                                    IconTone::Muted,
                                                    dk,
                                                )
                                            },
                                        ))
                                        .child(
                                            text(tr(l, "我的订阅", "My Subs"))
                                                .text_size(px(TEXT_SM))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(move || {
                                                    if s.calendar_only_my_subs.get() {
                                                        rgb(p.accent_text)
                                                    } else {
                                                        rgb(p.text_secondary)
                                                    }
                                                }),
                                        ),
                                ),
                        ),
                )
                .child(when(
                    move || s.calendar_mode.get() != "timeline",
                    move || {
                        view()
                            .gap(px(SP_3))
                            .child(
                                surface_card(dk, SurfaceKind::GlassStrong, RAD_XL, SP_2)
                                    .mx(px(PAGE_X))
                                    .gap(px(SP_1))
                                    .child(
                                        view()
                                            .flex_row()
                                            .gap(px(SP_1))
                                            .pb(px(SP_1))
                                            .children((1..=7).map(|wd| {
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .items_center()
                                                    .child(
                                                        text(weekday_short(l, wd))
                                                            .text_size(px(TEXT_XS))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(p.text_muted)),
                                                    )
                                            })),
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
                                                        sig.push('#');
                                                        sig.push_str(&d.items.len().to_string());
                                                        if let Some(first) = d.items.first() {
                                                            sig.push(':');
                                                            sig.push_str(&first.title);
                                                        }
                                                    }
                                                    CalendarGridCell::Adjacent { date, day, .. } => {
                                                        sig.push('|');
                                                        sig.push_str(date);
                                                        if let Some(ad) = day {
                                                            sig.push('#');
                                                            sig.push_str(&ad.items.len().to_string());
                                                            if let Some(first) = ad.items.first() {
                                                                sig.push(':');
                                                                sig.push_str(&first.title);
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            sig
                                        },
                                        move |row, _| {
                                            let (_, week) = row.get();
                                            view()
                                                .flex_row()
                                                .gap(px(SP_1))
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
                                    .px(px(PAGE_X))
                                    .child(
                                        text(move || {
                                            if let Some(day) = calendar_selected_day(s) {
                                                let sd = calendar_day_short_date_loc(l, &day);
                                                let wd = weekday_label(l, day.weekday);
                                                format!("{sd} · {wd}")
                                            } else {
                                                tr(l, "当日更新", "Releases").to_string()
                                            }
                                        })
                                        .text_size(px(TEXT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary)),
                                    )
                                    .child(when(
                                        move || {
                                            calendar_selected_day(s)
                                                .map(|d| !d.items.is_empty())
                                                .unwrap_or(false)
                                        },
                                        move || {
                                            press_transition(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(2.0))
                                                    .px(px(SP_2))
                                                    .py(px(SP_1))
                                                    .rounded(px(RAD_PILL))
                                                    .bg(rgba(p.accent_soft)),
                                            )
                                            .active(|style| style.scale(0.95).opacity(0.82))
                                            .on_press(move || {
                                                if let Some(day) = calendar_selected_day(s) {
                                                    open_calendar_day(s, day);
                                                }
                                            })
                                            .child(
                                                text(move || {
                                                    let count = calendar_selected_day(s)
                                                        .map(|d| d.items.len())
                                                        .unwrap_or(0);
                                                    if l == Locale::En {
                                                        format!("View all {count}")
                                                    } else {
                                                        format!("查看全部 {count} 部")
                                                    }
                                                })
                                                .text_size(px(TEXT_XS))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.accent_text)),
                                            )
                                            .child(kubai_icon(
                                                IconName::ArrowRight,
                                                11.0,
                                                IconTone::Accent,
                                                dk,
                                            ))
                                        },
                                    )),
                            )
                            .child(when(
                                move || {
                                    calendar_selected_day(s)
                                        .map(|d| d.items.is_empty())
                                        .unwrap_or(true)
                                },
                                move || {
                                    surface_card(dk, SurfaceKind::Glass, RAD_LG, SP_4)
                                        .mx(px(PAGE_X))
                                        .items_center()
                                        .child(
                                            text(move || {
                                                if s.calendar_only_my_subs.get() {
                                                    tr(
                                                        l,
                                                        "当天暂无我的订阅更新",
                                                        "No updates from your subscriptions",
                                                    )
                                                } else {
                                                    tr(l, "当天无更新", "No releases on this day")
                                                }
                                            })
                                            .text_size(px(TEXT_SM))
                                            .text_color(rgb(p.text_muted)),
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
                                        .h(px(220.0))
                                        .child(
                                            view()
                                                .flex_row()
                                                .gap(px(SP_3))
                                                .px(px(PAGE_X))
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
                                move || {
                                    calendar_timeline_columns(s).is_empty()
                                        && s.calendar_loading.get()
                                },
                                move || {
                                    view()
                                        .flex_row()
                                        .items_stretch()
                                        .gap(px(TIMELINE_COLUMN_GAP))
                                        .px(px(PAGE_X))
                                        .overflow_hidden()
                                        .child(calendar_timeline_skeleton_column(dk))
                                        .child(calendar_timeline_skeleton_column(dk))
                                },
                            ))
                            .child(when(
                                move || {
                                    calendar_timeline_columns(s).is_empty()
                                        && !s.calendar_loading.get()
                                },
                                move || {
                                    surface_card(dk, SurfaceKind::Glass, RAD_LG, SP_5)
                                        .mx(px(PAGE_X))
                                        .items_center()
                                        .child(
                                            text(tr(
                                                l,
                                                "本月暂无排期影视，可切换月份查看",
                                                "No scheduled releases this month. Switch months to browse.",
                                            ))
                                            .text_size(px(TEXT_SM))
                                            .text_color(rgb(p.text_muted)),
                                        )
                                },
                            ))
                            .child(when(
                                move || !calendar_timeline_columns(s).is_empty(),
                                move || {
                                    scroll()
                                        .element_ref(&s.calendar_timeline_scroll_ref)
                                        .horizontal()
                                        .scrollbar(false)
                                        .w_full()
                                        .h(px(TIMELINE_COLUMN_HEIGHT + SP_2))
                                        .on_scroll(move |ev: &ScrollEvent| {
                                            let offset_x = ev.offset.x.0.max(0.0);
                                            if (offset_x - s.calendar_timeline_scroll_x.get()).abs()
                                                > 2.0
                                            {
                                                s.calendar_timeline_user_scrolled.set(true);
                                            }
                                            s.calendar_timeline_scroll_x.set(offset_x);

                                            let step =
                                                TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
                                            let view_w = if ev.size.width.0 > 0.0 {
                                                ev.size.width.0
                                            } else {
                                                timeline_viewport_width()
                                            };
                                            let cols = calendar_timeline_columns(s);
                                            if !cols.is_empty() {
                                                let idx = timeline_centered_col_index(
                                                    offset_x,
                                                    view_w,
                                                    timeline_has_leading_skeleton(s),
                                                );
                                                let vis_col = cols
                                                    .get(idx)
                                                    .or_else(|| cols.last());
                                                if let Some(day) = vis_col {
                                                    if s.calendar_timeline_centered_date.get()
                                                        != day.date
                                                    {
                                                        s.calendar_timeline_centered_date
                                                            .set(day.date.clone());
                                                    }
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

                                            let edge_px = (TIMELINE_PRELOAD_DAYS as f32) * step;
                                            if offset_x <= edge_px
                                                && !s.calendar_timeline_loading_prev.get()
                                            {
                                                load_timeline_prev_month(s);
                                            }
                                            let content_w = ev.content_size.width.0;
                                            if content_w > 0.0
                                                && offset_x + view_w + edge_px >= content_w
                                                && !s.calendar_timeline_loading_next.get()
                                            {
                                                load_timeline_next_month(s);
                                            }
                                        })
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_stretch()
                                                .gap(px(TIMELINE_COLUMN_GAP))
                                                .px(px(PAGE_X))
                                                .child(when(
                                                    move || timeline_has_leading_skeleton(s),
                                                    move || calendar_timeline_skeleton_column(dk),
                                                ))
                                                .child(each(
                                                    move || calendar_timeline_columns(s),
                                                    move |day| {
                                                        let titles: String = day
                                                            .items
                                                            .iter()
                                                            .take(4)
                                                            .map(|i| i.title.as_str())
                                                            .collect::<Vec<_>>()
                                                            .join(",");
                                                        format!(
                                                            "tl-col-{}-{}-{}-{}",
                                                            s.calendar_only_my_subs.get(),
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
                                                    move || s.calendar_timeline_loading_next.get(),
                                                    move || calendar_timeline_skeleton_column(dk),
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
    let p = pal(s);
    let l = loc(s);
    view().child(when(
        move || !items.get().is_empty(),
        move || {
            view()
                .pb(px(SP_5))
                .gap(px(SP_3))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(PAGE_X))
                        .child(
                            text(title)
                                .text_size(px(TEXT_XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(chevron_pill(s, tr(l, "全部", "All"), move || {
                            open_category_more(s, category)
                        })),
                )
                .child(
                    scroll()
                        .horizontal()
                        .scrollbar(false)
                        .w_full()
                        .h(px(220.0))
                        .child(
                            view()
                                .flex_row()
                                .gap(px(SP_3))
                                .px(px(PAGE_X))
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
    let dk = is_dark(s);
    let l = loc(s);
    view()
        .flex_1()
        .child(page_header(
            s,
            tr(l, "热门影视", "Discover"),
            move || {
                if s.home_loading.get() && !s.home_loaded.get() {
                    tr(l, "正在同步追剧日历与榜单…", "Syncing schedule & trending…").to_string()
                } else {
                    tr(l, "追剧日历 · 发现热门电影与剧集", "Schedule · Trending movies & series")
                        .to_string()
                }
            },
            move || load_home_all(s, true),
        ))
        .child(error_banner(s, s.home_error, move || load_home_all(s, true)))
        .child(
            scroll().flex_1().child(
                view()
                    .pt(px(SP_1))
                    .pb(px(DOCK_CLEARANCE))
                    .child(isolated(when(
                        move || {
                            s.home_loading.get()
                                && s.home_all.get().is_empty()
                                && calendar_effective_days(s).is_empty()
                        },
                        move || {
                            view()
                                .px(px(PAGE_X))
                                .gap(px(SP_5))
                                .child(skeleton_home_rail(dk))
                                .child(skeleton_home_rail(dk))
                        },
                    )))
                    .child(isolated(when(
                        move || s.home_unsupported.get(),
                        move || {
                            view().px(px(PAGE_X)).pb(px(SP_4)).child(empty_state_card(
                                dk,
                                DuotoneIcon::Upgrade,
                                tr(l, "服务端插件待升级", "Plugin Upgrade Required"),
                                tr(
                                    l,
                                    "更新 MoviePilot 里的「公众号订阅」插件到 v1.0.6 及以上版本后，首页将自动展示放送日历与热门影视。",
                                    "Upgrade WechatSubscribe plugin to v1.0.6+ to enable the Broadcast Calendar and Discover rails.",
                                ),
                                Some((
                                    tr(l, "去搜索订阅", "Search & Subscribe").to_string(),
                                    Box::new(move || open_search(s)),
                                )),
                                Some((
                                    tr(l, "查看订阅", "Subscriptions").to_string(),
                                    Box::new(move || switch_main_tab(s, Tab::Subscriptions)),
                                )),
                            ))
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
                            view().px(px(PAGE_X)).pb(px(SP_4)).child(empty_state_card(
                                dk,
                                DuotoneIcon::Flame,
                                tr(l, "暂无热门影视数据", "Nothing Trending Yet"),
                                tr(
                                    l,
                                    "可点击刷新重新拉取，或直接搜索片名订阅。",
                                    "Refresh to try again, or search directly to subscribe.",
                                ),
                                Some((
                                    tr(l, "去搜索", "Search").to_string(),
                                    Box::new(move || open_search(s)),
                                )),
                                Some((
                                    tr(l, "刷新重试", "Refresh").to_string(),
                                    Box::new(move || load_home_all(s, true)),
                                )),
                            ))
                        },
                    )))
                    .child(home_calendar_section(s))
                    .child(home_category_rail(
                        s,
                        "all",
                        localize_category_title(l, "all"),
                        s.home_all,
                    ))
                    .child(home_category_rail(
                        s,
                        "movie",
                        localize_category_title(l, "movie"),
                        s.home_movie,
                    ))
                    .child(home_category_rail(
                        s,
                        "tv",
                        localize_category_title(l, "tv"),
                        s.home_tv,
                    ))
                    .child(home_category_rail(
                        s,
                        "showing",
                        localize_category_title(l, "showing"),
                        s.home_showing,
                    )),
            ),
        )
}

// ---------- Category "全部" Paginated Grid screen ----------

fn category_more_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    enter_rise(view().flex_1(), DUR_MD)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(header_kubai_button(s, IconName::ChevronLeft, move || {
                    pop_subpage(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .gap(px(SP_1))
                        .child(
                            text(move || trending_category_label(s, &s.more_category.get()))
                                .text_size(px(TEXT_XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || {
                                let n = s.more_items.get().len();
                                if l == Locale::En {
                                    format!("{n} titles loaded")
                                } else {
                                    format!("已加载 {n} 部")
                                }
                            })
                            .number_of_lines(1u32)
                            .text_size(px(TEXT_SM))
                            .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(refresh_icon_button(s, move || {
                    load_category_more_page(s, s.more_category.get(), 1, false, true);
                })),
        )
        .child(error_banner(s, s.more_error, move || {
            load_category_more_page(s, s.more_category.get(), 1, false, true);
        }))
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
                        .px(px(PAGE_X))
                        .pb(px(DOCK_CLEARANCE))
                        .gap(px(SP_4))
                        .child(isolated(when(
                            move || s.more_loading.get() && s.more_items.get().is_empty(),
                            move || skeleton_poster_grid(dk, 3),
                        )))
                        .child(isolated(when(
                            move || {
                                !s.more_loading.get()
                                    && s.more_items.get().is_empty()
                                    && s.more_error.get().trim().is_empty()
                            },
                            move || {
                                empty_state_card(
                                    dk,
                                    DuotoneIcon::Clapperboard,
                                    tr(l, "暂无内容", "No Titles Available"),
                                    tr(
                                        l,
                                        "当前分类还没有可展示的数据，可以刷新重试。",
                                        "Nothing to show in this category yet. Refresh to retry.",
                                    ),
                                    Some((
                                        tr(l, "刷新重试", "Refresh").to_string(),
                                        Box::new(move || {
                                            load_category_more_page(
                                                s,
                                                s.more_category.get(),
                                                1,
                                                false,
                                                true,
                                            );
                                        }),
                                    )),
                                    None,
                                )
                            },
                        )))
                        .child(view().gap(px(SP_4)).child(each(
                            move || three_col_rows(s.more_items.get()),
                            |row| three_col_key(row, candidate_key),
                            move |row, _| {
                                let (first, second, third) = row.get();
                                view()
                                    .flex_row()
                                    .gap(px(SP_3))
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
                            s,
                            s.more_has_more,
                            s.more_loading,
                            move || s.more_items.get().len(),
                            move || {
                                let next_page = s.more_page.get() + 1;
                                load_category_more_page(
                                    s,
                                    s.more_category.get(),
                                    next_page,
                                    true,
                                    false,
                                );
                            },
                        )),
                ),
        )
}

fn calendar_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    enter_rise(view().flex_1(), DUR_MD)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(header_kubai_button(s, IconName::ChevronLeft, move || {
                    pop_subpage(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(SP_1))
                        .child(
                            text(tr(l, "放送日历", "Broadcast Calendar"))
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || {
                                let total_items: usize = calendar_effective_days(s)
                                    .iter()
                                    .map(|d| d.items.len())
                                    .sum();
                                if l == Locale::En {
                                    format!("{total_items} releases this month")
                                } else {
                                    format!("本月共 {total_items} 部排期")
                                }
                            })
                            .number_of_lines(1u32)
                            .text_size(px(TEXT_SM))
                            .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(refresh_icon_button(s, move || {
                    let cur = s.calendar_month.get();
                    load_home_calendar_month(
                        s,
                        if cur.is_empty() { None } else { Some(cur) },
                        true,
                    );
                })),
        )
        .child(
            scroll()
                .flex_1()
                .child(
                    view()
                        .pb(px(DOCK_CLEARANCE))
                        .gap(px(SP_3))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(PAGE_X))
                                .child(month_stepper_pill(
                                    dk,
                                    move || !s.calendar_month.get().is_empty(),
                                    move || {
                                        let cur = s.calendar_month.get();
                                        let label = if !cur.is_empty() {
                                            format_month_label_loc(l, &cur)
                                        } else {
                                            s.calendar_month_label.get()
                                        };
                                        if !label.is_empty() {
                                            label
                                        } else {
                                            tr(l, "本月排期", "Schedule").to_string()
                                        }
                                    },
                                    move || {
                                        let base = s.calendar_month.get();
                                        if let Some(prev) = shift_month_str(&base, -1) {
                                            load_home_calendar_month(s, Some(prev), false);
                                        }
                                    },
                                    move || {
                                        let base = s.calendar_month.get();
                                        if let Some(next) = shift_month_str(&base, 1) {
                                            load_home_calendar_month(s, Some(next), false);
                                        }
                                    },
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .flex_shrink_0()
                                        .gap(px(SP_2))
                                        .child(when(
                                            move || {
                                                let today = s.calendar_today_date.get();
                                                if today.is_empty() {
                                                    return false;
                                                }
                                                let cur_month = s.calendar_month.get();
                                                let sel = s.calendar_selected_date.get();
                                                (!cur_month.is_empty()
                                                    && !today.starts_with(&cur_month))
                                                    || (!sel.is_empty() && sel != today)
                                            },
                                            move || {
                                                enter_fade(
                                                    view()
                                                        .h(px(36.0))
                                                        .px(px(SP_2 + 2.0))
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(px(RAD_PILL))
                                                        .border_1()
                                                        .border_color(rgba(p.accent_border))
                                                        .bg(rgba(p.accent_soft))
                                                        .transition()
                                                        .duration(DUR_FAST)
                                                        .ease_bezier(
                                                            EASE_OUT_STRONG[0],
                                                            EASE_OUT_STRONG[1],
                                                            EASE_OUT_STRONG[2],
                                                            EASE_OUT_STRONG[3],
                                                        )
                                                        .active(|style| {
                                                            style.scale(0.95).opacity(0.82)
                                                        })
                                                        .on_press(move || {
                                                            let today =
                                                                s.calendar_today_date.get();
                                                            let cur_month = s.calendar_month.get();
                                                            if !today.is_empty()
                                                                && !cur_month.is_empty()
                                                                && !today.starts_with(&cur_month)
                                                            {
                                                                let today_ym: String = today
                                                                    .chars()
                                                                    .take(7)
                                                                    .collect();
                                                                load_home_calendar_month(
                                                                    s,
                                                                    Some(today_ym),
                                                                    false,
                                                                );
                                                            } else if !today.is_empty() {
                                                                s.calendar_selected_date
                                                                    .set(today);
                                                            }
                                                        })
                                                        .child(
                                                            text(tr(l, "返回今天", "Today"))
                                                                .text_size(px(TEXT_SM))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(rgb(p.accent_text)),
                                                        ),
                                                    DUR_FAST,
                                                )
                                            },
                                        ))
                                        .child(
                                            view()
                                                .h(px(36.0))
                                                .px(px(SP_3))
                                                .flex_row()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(SP_1))
                                                .rounded(px(RAD_PILL))
                                                .border_1()
                                                .border_color(move || {
                                                    if s.calendar_only_my_subs.get() {
                                                        rgba(p.accent_border)
                                                    } else {
                                                        rgba(p.border_subtle)
                                                    }
                                                })
                                                .bg(move || {
                                                    if s.calendar_only_my_subs.get() {
                                                        rgba(p.accent_soft)
                                                    } else {
                                                        rgba(p.surface_subtle)
                                                    }
                                                })
                                                .transition()
                                                .duration(DUR_FAST)
                                                .ease_bezier(
                                                    EASE_OUT_STRONG[0],
                                                    EASE_OUT_STRONG[1],
                                                    EASE_OUT_STRONG[2],
                                                    EASE_OUT_STRONG[3],
                                                )
                                                .active(|style| style.scale(0.95).opacity(0.82))
                                                .on_press(move || toggle_calendar_only_my_subs(s))
                                                .child(when(
                                                    move || s.calendar_only_my_subs.get(),
                                                    move || {
                                                        kubai_icon_filled(
                                                            IconName::Bookmark,
                                                            14.0,
                                                            IconTone::Accent,
                                                            dk,
                                                        )
                                                    },
                                                ))
                                                .child(when(
                                                    move || !s.calendar_only_my_subs.get(),
                                                    move || {
                                                        kubai_icon(
                                                            IconName::Bookmark,
                                                            14.0,
                                                            IconTone::Muted,
                                                            dk,
                                                        )
                                                    },
                                                ))
                                                .child(
                                                    text(tr(l, "我的订阅", "My Subs"))
                                                        .text_size(px(TEXT_SM))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(move || {
                                                            if s.calendar_only_my_subs.get() {
                                                                rgb(p.accent_text)
                                                            } else {
                                                                rgb(p.text_secondary)
                                                            }
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            surface_card(dk, SurfaceKind::GlassStrong, RAD_XL, SP_2)
                                .mx(px(PAGE_X))
                                .gap(px(SP_1))
                                .child(
                                    view()
                                        .flex_row()
                                        .gap(px(SP_1))
                                        .pb(px(SP_1))
                                        .children((1..=7).map(|wd| {
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .items_center()
                                                .child(
                                                    text(weekday_short(l, wd))
                                                        .text_size(px(TEXT_XS))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.text_muted)),
                                                )
                                        })),
                                )
                                .child(each(
                                    move || {
                                        calendar_month_weeks(s)
                                            .into_iter()
                                            .enumerate()
                                            .collect::<Vec<_>>()
                                    },
                                    |(idx, week)| {
                                        let mut sig = format!("cal-page-wk-{idx}");
                                        for cell in week {
                                            match cell {
                                                CalendarGridCell::Current(d) => {
                                                    sig.push('|');
                                                    sig.push_str(&d.date);
                                                    sig.push('#');
                                                    sig.push_str(&d.items.len().to_string());
                                                    if let Some(first) = d.items.first() {
                                                        sig.push(':');
                                                        sig.push_str(&first.title);
                                                    }
                                                }
                                                CalendarGridCell::Adjacent { date, day, .. } => {
                                                    sig.push('|');
                                                    sig.push_str(date);
                                                    if let Some(ad) = day {
                                                        sig.push('#');
                                                        sig.push_str(&ad.items.len().to_string());
                                                        if let Some(first) = ad.items.first() {
                                                            sig.push(':');
                                                            sig.push_str(&first.title);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        sig
                                    },
                                    move |row, _| {
                                        let (_, week) = row.get();
                                        view()
                                            .flex_row()
                                            .gap(px(SP_1))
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
                                .px(px(PAGE_X))
                                .pt(px(SP_1))
                                .child(
                                    text(move || {
                                        if let Some(day) = calendar_selected_day(s) {
                                            let sd = calendar_day_short_date_loc(l, &day);
                                            let wd = weekday_label(l, day.weekday);
                                            format!("{sd} · {wd}")
                                        } else {
                                            tr(l, "当日更新", "Releases").to_string()
                                        }
                                    })
                                    .text_size(px(TEXT_MD))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_primary)),
                                )
                                .child(
                                    text(move || {
                                        let count = calendar_selected_day(s)
                                            .map(|d| d.items.len())
                                            .unwrap_or(0);
                                        if count > 0 {
                                            if l == Locale::En {
                                                format!("{count} releases")
                                            } else {
                                                format!("共 {count} 部更新")
                                            }
                                        } else {
                                            String::new()
                                        }
                                    })
                                    .text_size(px(TEXT_SM))
                                    .text_color(rgb(p.text_muted)),
                                ),
                        )
                        .child(isolated(when(
                            move || {
                                calendar_selected_day(s)
                                    .map(|d| d.items.is_empty())
                                    .unwrap_or(true)
                            },
                            move || {
                                let only_mine = s.calendar_only_my_subs.get();
                                let action: Option<(String, Box<dyn Fn() + 'static>)> =
                                    if only_mine {
                                        Some((
                                            tr(l, "查看当日全部", "Show All").to_string(),
                                            Box::new(move || toggle_calendar_only_my_subs(s)),
                                        ))
                                    } else {
                                        None
                                    };
                                view().px(px(PAGE_X)).child(empty_state_card(
                                    dk,
                                    DuotoneIcon::Popcorn,
                                    if only_mine {
                                        tr(l, "当天暂无我的订阅更新", "No Subscribed Releases")
                                    } else {
                                        tr(l, "当天无更新", "No Releases")
                                    },
                                    if only_mine {
                                        tr(
                                            l,
                                            "关闭「我的订阅」可查看当日全站排期。",
                                            "Turn off My Subs to see all releases for this day.",
                                        )
                                    } else {
                                        tr(
                                            l,
                                            "这一天没有安排更新的影视作品。",
                                            "No scheduled releases on this day.",
                                        )
                                    },
                                    action,
                                    None,
                                ))
                            },
                        )))
                        .child(
                            view()
                                .px(px(PAGE_X))
                                .gap(px(SP_4))
                                .child(each(
                                    move || {
                                        let items = calendar_selected_day(s)
                                            .map(|d| d.items)
                                            .unwrap_or_default();
                                        three_col_rows(items)
                                    },
                                    |row| three_col_key(row, candidate_key),
                                    move |row, _| {
                                        let (first, second, third) = row.get();
                                        view()
                                            .flex_row()
                                            .gap(px(SP_3))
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
                        ),
                ),
        )
}

fn calendar_day_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    enter_rise(view().flex_1(), DUR_MD)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(header_kubai_button(s, IconName::ChevronLeft, move || {
                    pop_subpage(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(SP_1))
                        .child(
                            text(move || {
                                if let Some(day) = resolve_calendar_day_detail(s) {
                                    let sd = calendar_day_short_date_loc(l, &day);
                                    let wd = weekday_label(l, day.weekday);
                                    format!("{sd} · {wd}")
                                } else {
                                    tr(l, "当日排期", "Daily Schedule").to_string()
                                }
                            })
                            .number_of_lines(1u32)
                            .text_size(px(TEXT_XL))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || {
                                let count = resolve_calendar_day_detail(s)
                                    .map(|d| d.items.len())
                                    .unwrap_or(0);
                                if l == Locale::En {
                                    format!("{count} releases")
                                } else {
                                    format!("共 {count} 部更新")
                                }
                            })
                            .number_of_lines(1u32)
                            .text_size(px(TEXT_SM))
                            .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(
                    view()
                        .h(px(36.0))
                        .px(px(SP_3))
                        .flex_shrink_0()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap(px(SP_1))
                        .rounded(px(RAD_PILL))
                        .border_1()
                        .border_color(move || {
                            if s.calendar_only_my_subs.get() {
                                rgba(p.accent_border)
                            } else {
                                rgba(p.border_subtle)
                            }
                        })
                        .bg(move || {
                            if s.calendar_only_my_subs.get() {
                                rgba(p.accent_soft)
                            } else {
                                rgba(p.surface_subtle)
                            }
                        })
                        .transition()
                        .duration(DUR_FAST)
                        .ease_bezier(
                            EASE_OUT_STRONG[0],
                            EASE_OUT_STRONG[1],
                            EASE_OUT_STRONG[2],
                            EASE_OUT_STRONG[3],
                        )
                        .active(|style| style.scale(0.95).opacity(0.82))
                        .on_press(move || toggle_calendar_only_my_subs(s))
                        .child(when(
                            move || s.calendar_only_my_subs.get(),
                            move || {
                                kubai_icon_filled(
                                    IconName::Bookmark,
                                    14.0,
                                    IconTone::Accent,
                                    dk,
                                )
                            },
                        ))
                        .child(when(
                            move || !s.calendar_only_my_subs.get(),
                            move || {
                                kubai_icon(IconName::Bookmark, 14.0, IconTone::Muted, dk)
                            },
                        ))
                        .child(
                            text(tr(l, "我的订阅", "My Subs"))
                                .text_size(px(TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    if s.calendar_only_my_subs.get() {
                                        rgb(p.accent_text)
                                    } else {
                                        rgb(p.text_secondary)
                                    }
                                }),
                        ),
                ),
        )
        .child(
            scroll()
                .flex_1()
                .child(
                    view()
                        .px(px(PAGE_X))
                        .pb(px(DOCK_CLEARANCE))
                        .gap(px(SP_4))
                        .child(isolated(when(
                            move || {
                                resolve_calendar_day_detail(s)
                                    .map(|d| d.items.is_empty())
                                    .unwrap_or(true)
                            },
                            move || {
                                let only_mine = s.calendar_only_my_subs.get();
                                let action: Option<(String, Box<dyn Fn() + 'static>)> =
                                    if only_mine {
                                        Some((
                                            tr(l, "查看当日全部", "Show All").to_string(),
                                            Box::new(move || toggle_calendar_only_my_subs(s)),
                                        ))
                                    } else {
                                        None
                                    };
                                empty_state_card(
                                    dk,
                                    DuotoneIcon::Popcorn,
                                    if only_mine {
                                        tr(l, "当天暂无我的订阅更新", "No Subscribed Releases")
                                    } else {
                                        tr(l, "当天无更新", "No Releases")
                                    },
                                    if only_mine {
                                        tr(
                                            l,
                                            "关闭「我的订阅」可查看当日全站排期。",
                                            "Turn off My Subs to see all releases for this day.",
                                        )
                                    } else {
                                        tr(
                                            l,
                                            "这一天没有安排更新的影视作品。",
                                            "No scheduled releases on this day.",
                                        )
                                    },
                                    action,
                                    None,
                                )
                            },
                        )))
                        .child(view().gap(px(SP_4)).child(each(
                            move || {
                                let items = resolve_calendar_day_detail(s)
                                    .map(|d| d.items)
                                    .unwrap_or_default();
                                three_col_rows(items)
                            },
                            |row| three_col_key(row, candidate_key),
                            move |row, _| {
                                let (first, second, third) = row.get();
                                view()
                                    .flex_row()
                                    .gap(px(SP_3))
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
                        ))),
                ),
        )
}

fn trending_grid_card(s: State, candidate: Candidate) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let mut meta_parts: Vec<String> = Vec::new();
    if !candidate.year.trim().is_empty() {
        meta_parts.push(candidate.year.clone());
    }
    let media_label = i18n::localize_media_type(l, &candidate.media_type);
    if !media_label.is_empty() && media_label != "未知" {
        meta_parts.push(media_label);
    }
    let meta = meta_parts.join(" · ");
    let vote_val = vote_positive(candidate.vote);

    let cand_for_press = candidate.clone();
    let cand_for_sub = candidate.clone();

    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(dk, candidate.poster.as_deref(), &candidate.title))
        .child(when(
            move || is_candidate_subscribed(s, &cand_for_sub),
            move || {
                view()
                    .absolute()
                    .top(px(SP_2))
                    .left(px(SP_2))
                    .px(px(SP_2))
                    .py(px(SP_1))
                    .rounded(px(inner_radius(RAD_MD, SP_2)))
                    .bg(rgb(p.accent_strong))
                    .child(
                        text(tr(l, "已订", "Sub"))
                            .text_size(px(TEXT_XS))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text_on_accent)),
                    )
            },
        ));
    let ep_badge = candidate.episode_label.trim().to_string();
    let has_ep_badge = !ep_badge.is_empty();
    if has_ep_badge {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .bottom(px(SP_2))
                .left(px(SP_2))
                .max_w(px(96.0))
                .overflow_hidden()
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(inner_radius(RAD_MD, SP_2)))
                .bg(rgba(p.scrim_strong))
                .child(
                    text(ep_badge)
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(0x6ee7b7)),
                ),
        );
    }
    if let Some(v) = vote_val {
        if has_ep_badge {
            poster_wrap = poster_wrap.child(poster_score_badge_top(dk, v));
        } else {
            poster_wrap = poster_wrap.child(poster_score_badge(dk, v));
        }
    }

    press_transition(view().gap(px(SP_2)))
        .active(|style| style.scale(0.97).opacity(0.86))
        .on_press(move || open_candidate_detail(s, cand_for_press.clone()))
        .child(poster_wrap)
        .child(
            view()
                .gap(px(SP_1))
                .child(
                    text(candidate.title.clone())
                        .number_of_lines(2u32)
                        .text_size(px(TEXT_MD))
                        .line_height(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(
                    text(meta)
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_XS))
                        .line_height(px(15.0))
                        .text_color(rgb(p.text_muted)),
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
    let multi = is_tv && detail_season_numbers(&info).len() > 1;
    let my_sub = info.my_subscribed
        || (!multi && is_media_subscribed(s, &info.media_id, &info.title));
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
        subscribed: info.subscribed || my_sub,
        my_subscribed: my_sub,
    };
    if my_sub {
        unsubscribe_candidate(
            s,
            candidate,
            season,
            s.detail_sub_busy,
            s.detail_sub_feedback,
            s.detail_sub_ok,
        );
    } else {
        subscribe_candidate(
            s,
            candidate,
            season,
            s.detail_sub_busy,
            s.detail_sub_feedback,
            s.detail_sub_ok,
        );
    }
}

fn detail_hero_icon_button(
    icon: IconName,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .w(px(SP_10))
        .h(px(SP_10))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(0xffffff36))
        .bg(rgba(0x14192388))
        .backdrop_blur(px(12.0))
        .backdrop_saturate(1.4)
        .shadow_sm()
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.90).opacity(0.78))
        .on_press(on_press)
        .child(kubai_icon(icon, 18.0, IconTone::OnSolid, true))
}

fn copy_external_link(s: State, url: &str, toast: &str) {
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
    show_toast(s, ToastTone::Success, toast);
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
    if info.media_source.eq_ignore_ascii_case("tmdb")
        || info.media_source.eq_ignore_ascii_case("themoviedb")
    {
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

    let l = loc(s);

    enter_rise(view().flex_1().bg(rgb(DETAIL_BG)), DUR_MD)
        .child(
            scroll().flex_1().child(
                view()
                    .pb(px(DOCK_CLEARANCE))
                    .gap(px(SP_4))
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
                                            .top(px(SP_4))
                                            .left(px(PAGE_X))
                                            .right(px(PAGE_X))
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(detail_hero_icon_button(
                                                IconName::ChevronLeft,
                                                move || pop_subpage(s),
                                            ))
                                            .child(detail_hero_icon_button(
                                                IconName::Refresh,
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
                                            .left(px(PAGE_X))
                                            .right(px(PAGE_X))
                                            .bottom(px(SP_3))
                                            .items_center()
                                            .gap(px(SP_2))
                                            .child(
                                                text(move || resolve_detail(s).title)
                                                    .number_of_lines(2u32)
                                                    .text_center()
                                                    .text_size(px(TEXT_2XL))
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
                                                        .text_size(px(TEXT_SM))
                                                        .text_color(rgba(0xffffffa8))
                                                },
                                            ))
                                            // Pipe-separated metadata line with Kubai Star icon
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap(px(SP_2))
                                                    .child(when(
                                                        move || {
                                                            resolve_detail(s)
                                                                .vote
                                                                .is_some_and(|v| v > 0.0)
                                                        },
                                                        move || {
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(SP_1))
                                                                .child(kubai_icon_filled(
                                                                    IconName::Star,
                                                                    12.0,
                                                                    IconTone::Amber,
                                                                    true,
                                                                ))
                                                                .child(
                                                                    text(move || {
                                                                        vote_positive(
                                                                            resolve_detail(s).vote,
                                                                        )
                                                                        .map(|v| format!("{v:.1}"))
                                                                        .unwrap_or_default()
                                                                    })
                                                                    .text_size(px(TEXT_SM))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(rgb(0xfbbf24)),
                                                                )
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
                                                        .text_size(px(TEXT_SM))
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
                                                            parts.push(match l {
                                                                Locale::Zh => format!("共 {sc} 季"),
                                                                Locale::En => format!("{sc} Seasons"),
                                                            });
                                                        }
                                                        if let Some(ep) = info
                                                            .number_of_episodes
                                                            .filter(|v| *v > 0)
                                                        {
                                                            parts.push(match l {
                                                                Locale::Zh => format!("{ep} 集"),
                                                                Locale::En => format!("{ep} Eps"),
                                                            });
                                                        }
                                                    } else {
                                                        let label =
                                                            localize_media_type(l, &info.media_type);
                                                        if !label.is_empty() && label != "未知" {
                                                            parts.push(label);
                                                        }
                                                    }
                                                    if let Some(rt) =
                                                        info.runtime.filter(|v| *v > 0)
                                                    {
                                                        parts.push(match l {
                                                            Locale::Zh => format!("{rt} 分钟"),
                                                            Locale::En => format!("{rt} min"),
                                                        });
                                                    }
                                                    if !info.status.trim().is_empty() {
                                                        parts.push(info.status);
                                                    }
                                                    if parts.is_empty() && s.detail_loading.get() {
                                                        tr(
                                                            l,
                                                            "正在获取完整资料…",
                                                            "Loading details…",
                                                        )
                                                        .to_owned()
                                                    } else {
                                                        parts.join(" · ")
                                                    }
                                                })
                                                .number_of_lines(1u32)
                                                .text_center()
                                                .text_size(px(TEXT_SM))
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
                                                        .flex_row()
                                                        .flex_wrap()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(SP_2))
                                                        .child(when(
                                                            move || resolve_detail(s).in_library,
                                                            move || {
                                                                status_badge(
                                                                    true,
                                                                    tr(l, "已入库", "In Library"),
                                                                    BadgeTone::Accent,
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
                                                                status_badge(
                                                                    true,
                                                                    resolve_detail(s).context_badge,
                                                                    BadgeTone::Info,
                                                                )
                                                            },
                                                        ))
                                                },
                                            )),
                                    ),
                            ),
                    )
                    // 2. Centered Primary Wide Action Pill + Centered Secondary Action Row
                    .child(
                        view()
                            .px(px(PAGE_X))
                            .items_center()
                            .gap(px(SP_3))
                            .child(error_banner(s, s.detail_error, move || {
                                if let Some(target) = s.detail_target.get() {
                                    let next_seq = s.detail_req_seq.get().wrapping_add(1);
                                    s.detail_req_seq.set(next_seq);
                                    fetch_detail_for_current(s, target, next_seq, None);
                                }
                            }))
                            // Wide centered primary Liquid Glass CTA pill
                            .child(
                                view()
                                    .w(px(268.0))
                                    .h(px(SP_11))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(RAD_PILL))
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
                                    .transition()
                                    .duration(DUR_FAST)
                                    .ease_bezier(
                                        EASE_OUT_STRONG[0],
                                        EASE_OUT_STRONG[1],
                                        EASE_OUT_STRONG[2],
                                        EASE_OUT_STRONG[3],
                                    )
                                    .active(|style| style.scale(0.96).opacity(0.84))
                                    .on_press(move || submit_detail_subscribe(s))
                                    .child(
                                        text(move || {
                                            if s.detail_sub_busy.get() {
                                                return tr(l, "提交中…", "Saving…").to_owned();
                                            }
                                            let info = resolve_detail(s);
                                            let can_sub = !info.media_id.trim().is_empty()
                                                && !info.media_source.trim().is_empty();
                                            if !can_sub {
                                                return tr(l, "搜片订阅", "Search & Subscribe")
                                                    .to_owned();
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
                                                    match l {
                                                        Locale::Zh => format!("第 {sn} 季已订阅"),
                                                        Locale::En => format!("S{sn} Subscribed"),
                                                    }
                                                } else if global_sub {
                                                    match l {
                                                        Locale::Zh => {
                                                            format!("第 {sn} 季加入我的订阅")
                                                        }
                                                        Locale::En => format!("Add S{sn} to Mine"),
                                                    }
                                                } else {
                                                    match l {
                                                        Locale::Zh => format!("订阅第 {sn} 季"),
                                                        Locale::En => format!("Subscribe S{sn}"),
                                                    }
                                                }
                                            } else if my_sub {
                                                tr(l, "已订阅", "Subscribed").to_owned()
                                            } else if global_sub {
                                                tr(l, "加入我的订阅", "Add to Mine").to_owned()
                                            } else {
                                                tr(l, "订阅", "Subscribe").to_owned()
                                            }
                                        })
                                        .text_size(px(TEXT_BASE))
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
                                        .px(px(SP_3))
                                        .py(px(SP_1))
                                        .rounded(px(RAD_PILL))
                                        .border_1()
                                        .border_color(rgba(0x38bdf844))
                                        .bg(rgba(0x38bdf81c))
                                        .child(
                                            text(tr(
                                                l,
                                                "全站追更中 · 点击加入我的订阅列表",
                                                "Tracked site-wide · Tap to add to your list",
                                            ))
                                            .text_size(px(TEXT_XS))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(0xbae6fd)),
                                        )
                                },
                            ))
                            // Centered season selector underneath primary pill for multi-season TV
                            .child(when(
                                move || {
                                    let info = resolve_detail(s);
                                    detail_is_tv(&info)
                                        && detail_season_numbers(&info).len() > 1
                                },
                                move || {
                                    view()
                                        .h(px(36.0))
                                        .px(px(SP_4))
                                        .flex_row()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(SP_1))
                                        .rounded(px(RAD_PILL))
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
                                        .transition()
                                        .duration(DUR_FAST)
                                        .ease_bezier(
                                            EASE_OUT_STRONG[0],
                                            EASE_OUT_STRONG[1],
                                            EASE_OUT_STRONG[2],
                                            EASE_OUT_STRONG[3],
                                        )
                                        .active(|style| style.scale(0.95).opacity(0.82))
                                        .on_press(move || {
                                            season_drawer.set(!season_drawer.get());
                                        })
                                        .child(
                                            text(move || {
                                                if season_drawer.get() {
                                                    tr(l, "收起选季", "Hide").to_owned()
                                                } else {
                                                    tr(l, "选季", "Seasons").to_owned()
                                                }
                                            })
                                            .text_size(px(TEXT_SM))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0xffffff)),
                                        )
                                        .child(when(
                                            move || season_drawer.get(),
                                            move || {
                                                kubai_icon(
                                                    IconName::ChevronUp,
                                                    13.0,
                                                    IconTone::OnSolid,
                                                    true,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || !season_drawer.get(),
                                            move || {
                                                kubai_icon(
                                                    IconName::ChevronDown,
                                                    13.0,
                                                    IconTone::OnSolid,
                                                    true,
                                                )
                                            },
                                        ))
                                },
                            ))
                            // Progressive season picker drawer (disclosed on demand)
                            .child(when(
                                move || {
                                    season_drawer.get()
                                        && detail_season_numbers(&resolve_detail(s)).len() > 1
                                },
                                move || {
                                    enter_rise(
                                        glass_dark_card(
                                            view()
                                                .w_full()
                                                .rounded(px(RAD_XL))
                                                .p(px(SP_4))
                                                .gap(px(SP_3)),
                                        ),
                                        DUR_TAB,
                                    )
                                        .child(
                                            text(tr(
                                                l,
                                                "选择季数（同步切换分集与订阅目标）",
                                                "Select a season to switch episodes & subscribe target",
                                            ))
                                            .text_size(px(TEXT_XS))
                                            .text_color(rgba(0xffffff99)),
                                        )
                                        .child(
                                            view()
                                                .flex_row()
                                                .flex_wrap()
                                                .gap(px(SP_2))
                                                .child(each(
                                                    move || {
                                                        detail_season_numbers(&resolve_detail(s))
                                                    },
                                                    |num| format!("dseason-{num}"),
                                                    move |num, _| {
                                                        let season_num = num.get();
                                                        let sn_label = match l {
                                                            Locale::Zh => {
                                                                format!("第 {season_num} 季")
                                                            }
                                                            Locale::En => format!("S{season_num}"),
                                                        };
                                                        view()
                                                            .h(px(32.0))
                                                            .px(px(SP_3))
                                                            .items_center()
                                                            .justify_center()
                                                            .rounded(px(RAD_PILL))
                                                            .border_1()
                                                            .border_color(move || {
                                                                if s.detail_season.get()
                                                                    == season_num
                                                                {
                                                                    rgb(DARK_PALETTE.accent)
                                                                } else {
                                                                    rgba(0xffffff24)
                                                                }
                                                            })
                                                            .bg(move || {
                                                                if s.detail_season.get()
                                                                    == season_num
                                                                {
                                                                    rgb(DARK_PALETTE.accent_strong)
                                                                } else {
                                                                    rgba(0xffffff12)
                                                                }
                                                            })
                                                            .transition()
                                                            .duration(DUR_FAST)
                                                            .ease_bezier(
                                                                EASE_OUT_STRONG[0],
                                                                EASE_OUT_STRONG[1],
                                                                EASE_OUT_STRONG[2],
                                                                EASE_OUT_STRONG[3],
                                                            )
                                                            .active(|style| style.scale(0.94).opacity(0.82))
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
                                                                text(sn_label)
                                                                    .text_size(px(TEXT_SM))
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
                                    enter_rise(
                                        view()
                                            .px(px(12.0))
                                            .py(px(6.0))
                                            .rounded(px(999.0)),
                                        DUR_TAB,
                                    )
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
                                                            press_transition(glass_dark_pill(
                                                                view()
                                                                    .h(px(32.0))
                                                                    .px(px(SP_3))
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(SP_1)),
                                                            ))
                                                            .active(|style| style.scale(0.94).opacity(0.80))
                                                                .on_press(move || {
                                                                    synopsis_expanded.set(
                                                                        !synopsis_expanded.get(),
                                                                    );
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        if synopsis_expanded.get() {
                                                                            tr(l, "收起", "Less")
                                                                        } else {
                                                                            tr(l, "展开全部", "More")
                                                                        }
                                                                    })
                                                                    .text_size(px(TEXT_XS))
                                                                    .font_weight(
                                                                        FontWeight::MEDIUM,
                                                                    )
                                                                    .text_color(rgba(0xffffffd8)),
                                                                )
                                                                .child(when(
                                                                    move || synopsis_expanded.get(),
                                                                    move || {
                                                                        kubai_icon(
                                                                            IconName::ChevronUp,
                                                                            12.0,
                                                                            IconTone::OnSolid,
                                                                            true,
                                                                        )
                                                                    },
                                                                ))
                                                                .child(when(
                                                                    move || {
                                                                        !synopsis_expanded.get()
                                                                    },
                                                                    move || {
                                                                        kubai_icon(
                                                                            IconName::ChevronDown,
                                                                            12.0,
                                                                            IconTone::OnSolid,
                                                                            true,
                                                                        )
                                                                    },
                                                                )),
                                                        )
                                                },
                                            ))
                                    },
                                ))
                                // Ratings, external IDs & genre chips strip
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(SP_2))
                                        .child(when(
                                            move || {
                                                resolve_detail(s).vote.is_some_and(|v| v > 0.0)
                                            },
                                            move || {
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(SP_1))
                                                    .px(px(SP_2))
                                                    .py(px(SP_1))
                                                    .rounded(px(RAD_SM))
                                                    .border_1()
                                                    .border_color(rgba(0xfbbf2438))
                                                    .bg(rgba(0xfbbf2426))
                                                    .active(|style| style.opacity(0.75))
                                                    .on_press(move || {
                                                        let info = resolve_detail(s);
                                                        if let Some(tid) = effective_tmdb_id(&info) {
                                                            copy_external_link(
                                                                s,
                                                                &tmdb_external_url(tid, &info.media_type),
                                                                tr(
                                                                    l,
                                                                    "已复制 TMDB 链接",
                                                                    "TMDB link copied",
                                                                ),
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            let info = resolve_detail(s);
                                                            let score = vote_positive(info.vote)
                                                                .map(|v| format!("{v:.1}"))
                                                                .unwrap_or_default();
                                                            if let Some(cnt) =
                                                                info.vote_count.filter(|c| *c > 0)
                                                            {
                                                                match l {
                                                                    Locale::Zh => format!(
                                                                        "TMDB {score} · {cnt} 评"
                                                                    ),
                                                                    Locale::En => format!(
                                                                        "TMDB {score} · {cnt}"
                                                                    ),
                                                                }
                                                            } else {
                                                                format!("TMDB {score}")
                                                            }
                                                        })
                                                        .text_size(px(TEXT_XS))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xfcd34d)),
                                                    )
                                                    .child(when(
                                                        move || {
                                                            effective_tmdb_id(&resolve_detail(s))
                                                                .is_some()
                                                        },
                                                        move || {
                                                            kubai_icon(
                                                                IconName::ArrowUpRight,
                                                                11.0,
                                                                IconTone::Warning,
                                                                true,
                                                            )
                                                        },
                                                    ))
                                            },
                                        ))
                                        .child(when(
                                            move || !resolve_detail(s).imdb_id.trim().is_empty(),
                                            move || {
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(SP_1))
                                                    .px(px(SP_2))
                                                    .py(px(SP_1))
                                                    .rounded(px(RAD_SM))
                                                    .border_1()
                                                    .border_color(rgba(0xf59e0b44))
                                                    .bg(rgba(0xf59e0b26))
                                                    .active(|style| style.opacity(0.75))
                                                    .on_press(move || {
                                                        let imdb_id = resolve_detail(s).imdb_id;
                                                        if !imdb_id.trim().is_empty() {
                                                            copy_external_link(
                                                                s,
                                                                &imdb_external_url(&imdb_id),
                                                                tr(
                                                                    l,
                                                                    "已复制 IMDb 链接",
                                                                    "IMDb link copied",
                                                                ),
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            format!(
                                                                "IMDb {}",
                                                                resolve_detail(s).imdb_id
                                                            )
                                                        })
                                                        .text_size(px(TEXT_XS))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xfde68a)),
                                                    )
                                                    .child(kubai_icon(
                                                        IconName::ArrowUpRight,
                                                        11.0,
                                                        IconTone::Warning,
                                                        true,
                                                    ))
                                            },
                                        ))
                                        .child(when(
                                            move || !resolve_detail(s).douban_id.trim().is_empty(),
                                            move || {
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(SP_1))
                                                    .px(px(SP_2))
                                                    .py(px(SP_1))
                                                    .rounded(px(RAD_SM))
                                                    .border_1()
                                                    .border_color(rgba(0x10b98144))
                                                    .bg(rgba(0x10b98126))
                                                    .active(|style| style.opacity(0.75))
                                                    .on_press(move || {
                                                        let douban_id = resolve_detail(s).douban_id;
                                                        if !douban_id.trim().is_empty() {
                                                            copy_external_link(
                                                                s,
                                                                &douban_external_url(&douban_id),
                                                                tr(
                                                                    l,
                                                                    "已复制豆瓣链接",
                                                                    "Douban link copied",
                                                                ),
                                                            );
                                                        }
                                                    })
                                                    .child(
                                                        text(move || {
                                                            format!(
                                                                "{} {}",
                                                                tr(l, "豆瓣", "Douban"),
                                                                resolve_detail(s).douban_id
                                                            )
                                                        })
                                                        .text_size(px(TEXT_XS))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(0x6ee7b7)),
                                                    )
                                                    .child(kubai_icon(
                                                        IconName::ArrowUpRight,
                                                        11.0,
                                                        IconTone::Accent,
                                                        true,
                                                    ))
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
                                                            let sn = s.detail_season.get().max(1);
                                                            let n = info.episodes.len();
                                                            match l {
                                                                Locale::Zh => {
                                                                    format!("第 {sn} 季 · {n} 集")
                                                                }
                                                                Locale::En => {
                                                                    format!("Season {sn} · {n} Eps")
                                                                }
                                                            }
                                                        } else {
                                                            let n = info.seasons.len();
                                                            match l {
                                                                Locale::Zh => {
                                                                    format!("分季信息 · 共 {n} 季")
                                                                }
                                                                Locale::En => {
                                                                    format!("Seasons · {n} Total")
                                                                }
                                                            }
                                                        }
                                                    })
                                                    .text_size(px(TEXT_LG))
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
                                                        kubai_icon(
                                                            IconName::ChevronDown,
                                                            14.0,
                                                            IconTone::OnSolid,
                                                            true,
                                                        )
                                                    },
                                                )),
                                        )
                                        .child(when(
                                            move || !resolve_detail(s).seasons.is_empty(),
                                            move || {
                                                press_transition(glass_dark_pill(
                                                    view()
                                                        .h(px(32.0))
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(SP_1))
                                                        .px(px(SP_3)),
                                                ))
                                                .active(|style| style.scale(0.94).opacity(0.80))
                                                    .on_press(move || {
                                                        all_seasons_expanded.set(
                                                            !all_seasons_expanded.get(),
                                                        );
                                                    })
                                                    .child(
                                                        text(move || {
                                                            if all_seasons_expanded.get() {
                                                                tr(l, "收起分季", "Hide")
                                                            } else {
                                                                tr(l, "全部分季", "All Seasons")
                                                            }
                                                        })
                                                        .text_size(px(TEXT_SM))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgba(0xffffffd8)),
                                                    )
                                                    .child(when(
                                                        move || all_seasons_expanded.get(),
                                                        move || {
                                                            kubai_icon(
                                                                IconName::ChevronUp,
                                                                13.0,
                                                                IconTone::OnSolid,
                                                                true,
                                                            )
                                                        },
                                                    ))
                                                    .child(when(
                                                        move || !all_seasons_expanded.get(),
                                                        move || {
                                                            kubai_icon(
                                                                IconName::ChevronRight,
                                                                13.0,
                                                                IconTone::OnSolid,
                                                                true,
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
                                                                        rgb(DARK_PALETTE.accent)
                                                                    } else {
                                                                        rgba(0xffffff1a)
                                                                    }
                                                                })
                                                                .bg(rgba(0xffffff0f))
                                                                .p(px(10.0))
                                                                .transition()
                                                                .duration(DUR_FAST)
                                                                .ease_bezier(
                                                                    EASE_OUT_STRONG[0],
                                                                    EASE_OUT_STRONG[1],
                                                                    EASE_OUT_STRONG[2],
                                                                    EASE_OUT_STRONG[3],
                                                                )
                                                                .active(|style| style.scale(0.97).opacity(0.84))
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
                                    text(tr(l, "主创团队", "Crew"))
                                        .text_size(px(TEXT_LG))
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
                                            text(tr(l, "演员阵容", "Cast"))
                                                .text_size(px(TEXT_LG))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(0xffffff)),
                                        )
                                        .child(
                                            text(move || {
                                                let n = resolve_detail(s).credits.len();
                                                match l {
                                                    Locale::Zh => format!("共 {n} 人"),
                                                    Locale::En => format!("{n}"),
                                                }
                                            })
                                            .text_size(px(TEXT_SM))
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
                                    text(tr(l, "详细信息", "Details"))
                                        .pb(px(SP_1))
                                        .text_size(px(TEXT_LG))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xffffff)),
                                )
                                .child(each(
                                    move || {
                                        let info = resolve_detail(s);
                                        let is_tv = detail_is_tv(&info);
                                        let mut rows: Vec<(&'static str, String)> = Vec::new();
                                        if !info.original_title.trim().is_empty() {
                                            rows.push((
                                                tr(l, "原名", "Original Title"),
                                                info.original_title,
                                            ));
                                        }
                                        if !info.release_date.trim().is_empty() {
                                            rows.push((
                                                if is_tv {
                                                    tr(l, "首播日期", "First Aired")
                                                } else {
                                                    tr(l, "上映日期", "Release Date")
                                                },
                                                info.release_date,
                                            ));
                                        } else if !info.year.trim().is_empty() {
                                            rows.push((tr(l, "年份", "Year"), info.year));
                                        }
                                        if !info.studios.is_empty() {
                                            rows.push((
                                                tr(l, "出品 / 制片", "Studios"),
                                                info.studios.join(" · "),
                                            ));
                                        }
                                        if !info.countries.is_empty() {
                                            rows.push((
                                                tr(l, "国家 / 地区", "Countries"),
                                                info.countries.join(" · "),
                                            ));
                                        }
                                        if !info.languages.is_empty() {
                                            rows.push((
                                                tr(l, "语言", "Languages"),
                                                info.languages.join(" · "),
                                            ));
                                        } else if !info.original_language.trim().is_empty() {
                                            rows.push((
                                                tr(l, "原声语言", "Original Language"),
                                                info.original_language,
                                            ));
                                        }
                                        if let Some(rt) = info.runtime.filter(|v| *v > 0) {
                                            rows.push((
                                                if is_tv {
                                                    tr(l, "单集片长", "Episode Runtime")
                                                } else {
                                                    tr(l, "片长", "Runtime")
                                                },
                                                match l {
                                                    Locale::Zh => format!("{rt} 分钟"),
                                                    Locale::En => format!("{rt} min"),
                                                },
                                            ));
                                        }
                                        if is_tv {
                                            let mut scale: Vec<String> = Vec::new();
                                            if let Some(sc) =
                                                info.number_of_seasons.filter(|v| *v > 0)
                                            {
                                                scale.push(match l {
                                                    Locale::Zh => format!("共 {sc} 季"),
                                                    Locale::En => format!("{sc} Seasons"),
                                                });
                                            }
                                            if let Some(ep) =
                                                info.number_of_episodes.filter(|v| *v > 0)
                                            {
                                                scale.push(match l {
                                                    Locale::Zh => format!("{ep} 集"),
                                                    Locale::En => format!("{ep} Eps"),
                                                });
                                            }
                                            if !scale.is_empty() {
                                                rows.push((
                                                    tr(l, "剧集规模", "Series Length"),
                                                    scale.join(" · "),
                                                ));
                                            }
                                        }
                                        if !info.status.trim().is_empty() {
                                            rows.push((tr(l, "播出状态", "Status"), info.status));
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
                                            .gap(px(SP_3))
                                            .py(px(SP_2))
                                            .border_t_1()
                                            .border_t_color(rgba(0xffffff12))
                                            .child(
                                                text(tr(l, "外部链接", "External Links"))
                                                    .flex_shrink_0()
                                                    .pt(px(SP_1))
                                                    .text_size(px(TEXT_SM))
                                                    .text_color(rgba(0xffffff80)),
                                            )
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .justify_end()
                                                    .gap(px(SP_2))
                                                    .child(when(
                                                        move || {
                                                            effective_tmdb_id(&resolve_detail(s))
                                                                .is_some()
                                                        },
                                                        move || {
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(SP_1))
                                                                .px(px(SP_2))
                                                                .py(px(SP_1))
                                                                .rounded(px(RAD_SM))
                                                                .border_1()
                                                                .border_color(rgba(0xfbbf2438))
                                                                .bg(rgba(0xfbbf241e))
                                                                .active(|style| style.opacity(0.75))
                                                                .on_press(move || {
                                                                    let info = resolve_detail(s);
                                                                    if let Some(tid) =
                                                                        effective_tmdb_id(&info)
                                                                    {
                                                                        copy_external_link(
                                                                            s,
                                                                            &tmdb_external_url(
                                                                                tid,
                                                                                &info.media_type,
                                                                            ),
                                                                            tr(
                                                                                l,
                                                                                "已复制 TMDB 链接",
                                                                                "TMDB link copied",
                                                                            ),
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        let tid = effective_tmdb_id(
                                                                            &resolve_detail(s),
                                                                        )
                                                                        .unwrap_or_default();
                                                                        format!("TMDB #{tid}")
                                                                    })
                                                                    .text_size(px(TEXT_XS))
                                                                    .text_color(rgb(0xfcd34d)),
                                                                )
                                                                .child(kubai_icon(
                                                                    IconName::ArrowUpRight,
                                                                    11.0,
                                                                    IconTone::Warning,
                                                                    true,
                                                                ))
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
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(SP_1))
                                                                .px(px(SP_2))
                                                                .py(px(SP_1))
                                                                .rounded(px(RAD_SM))
                                                                .border_1()
                                                                .border_color(rgba(0xf59e0b44))
                                                                .bg(rgba(0xf59e0b1e))
                                                                .active(|style| style.opacity(0.75))
                                                                .on_press(move || {
                                                                    let imdb_id =
                                                                        resolve_detail(s).imdb_id;
                                                                    if !imdb_id.trim().is_empty() {
                                                                        copy_external_link(
                                                                            s,
                                                                            &imdb_external_url(
                                                                                &imdb_id,
                                                                            ),
                                                                            tr(
                                                                                l,
                                                                                "已复制 IMDb 链接",
                                                                                "IMDb link copied",
                                                                            ),
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        format!(
                                                                            "IMDb {}",
                                                                            resolve_detail(s)
                                                                                .imdb_id
                                                                        )
                                                                    })
                                                                    .text_size(px(TEXT_XS))
                                                                    .text_color(rgb(0xfde68a)),
                                                                )
                                                                .child(kubai_icon(
                                                                    IconName::ArrowUpRight,
                                                                    11.0,
                                                                    IconTone::Warning,
                                                                    true,
                                                                ))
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
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(SP_1))
                                                                .px(px(SP_2))
                                                                .py(px(SP_1))
                                                                .rounded(px(RAD_SM))
                                                                .border_1()
                                                                .border_color(rgba(0x10b98144))
                                                                .bg(rgba(0x10b9811e))
                                                                .active(|style| style.opacity(0.75))
                                                                .on_press(move || {
                                                                    let douban_id =
                                                                        resolve_detail(s).douban_id;
                                                                    if !douban_id.trim().is_empty() {
                                                                        copy_external_link(
                                                                            s,
                                                                            &douban_external_url(
                                                                                &douban_id,
                                                                            ),
                                                                            tr(
                                                                                l,
                                                                                "已复制豆瓣链接",
                                                                                "Douban link copied",
                                                                            ),
                                                                        );
                                                                    }
                                                                })
                                                                .child(
                                                                    text(move || {
                                                                        format!(
                                                                            "{} {}",
                                                                            tr(l, "豆瓣", "Douban"),
                                                                            resolve_detail(s)
                                                                                .douban_id
                                                                        )
                                                                    })
                                                                    .text_size(px(TEXT_XS))
                                                                    .text_color(rgb(0x6ee7b7)),
                                                                )
                                                                .child(kubai_icon(
                                                                    IconName::ArrowUpRight,
                                                                    11.0,
                                                                    IconTone::Accent,
                                                                    true,
                                                                ))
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

fn format_subscription_state(l: Locale, raw: &str) -> Option<(String, BadgeTone)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (label, tone) = match trimmed.to_ascii_uppercase().as_str() {
        "R" | "RUNNING" | "ACTIVE" => (tr(l, "订阅中", "Active").to_string(), BadgeTone::Accent),
        "N" | "NEW" => (tr(l, "未开始", "New").to_string(), BadgeTone::Info),
        "P" | "PENDING" => (tr(l, "待定", "Pending").to_string(), BadgeTone::Warning),
        "S" | "STOPPED" | "PAUSED" | "SUSPENDED" => {
            (tr(l, "已暂停", "Paused").to_string(), BadgeTone::Neutral)
        }
        "C" | "COMPLETED" | "DONE" => {
            (tr(l, "已入库", "In Library").to_string(), BadgeTone::Success)
        }
        _ => (i18n::localize_sub_state(l, trimmed), BadgeTone::Accent),
    };
    Some((label, tone))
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
    let l = loc(s);
    let active = s.subs_total.get().max(s.subs.get().len() as i64);
    let done = s
        .subs_history_total
        .get()
        .max(s.subs_history.get().len() as i64);
    if !s.subs_history_unsupported.get() && (done > 0 || !s.subs_history_loading.get()) {
        if l == Locale::En {
            format!("Active {active} · Library {done}")
        } else {
            format!("追更中 {active} · 已入库 {done}")
        }
    } else if l == Locale::En {
        format!("{active} subscriptions")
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
    let dk = is_dark(s);
    let p = palette(dk);
    let inner_r = inner_radius(RAD_PILL, SP_1);
    let active_bg = if dk {
        p.accent_soft
    } else {
        p.surface_elevated
    };
    let badge_show = badge_count.clone();
    view()
        .flex_1()
        .h(px(36.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(SP_1))
        .rounded(px(inner_r))
        .border_1()
        .border_color(move || {
            if s.subs_tab.get() == tab_value {
                rgba(p.accent_border)
            } else {
                rgba(0x00000000)
            }
        })
        .bg(move || {
            if s.subs_tab.get() == tab_value {
                rgba(active_bg)
            } else {
                rgba(0x00000000)
            }
        })
        .on_press(move || switch_subs_tab(s, tab_value))
        .child(
            text(label)
                .text_size(px(TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if s.subs_tab.get() == tab_value {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_muted)
                    }
                }),
        )
        .child(when(
            move || badge_show() > 0,
            move || {
                let badge_text = badge_count.clone();
                view()
                    .px(px(SP_2))
                    .py(px(1.0))
                    .rounded(px(RAD_PILL))
                    .bg(rgb(p.danger_text))
                    .child(
                        text(move || {
                            let n = badge_text();
                            if n > 99 {
                                String::from("99+")
                            } else {
                                format!("+{n}")
                            }
                        })
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_on_accent)),
                    )
            },
        ))
}

fn subscriptions_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(
                    view()
                        .flex_1()
                        .gap(px(SP_1))
                        .child(
                            text(move || {
                                if s.subs_scope.get() == "all" {
                                    tr(l, "全站订阅", "All Subscriptions")
                                } else {
                                    tr(l, "我的订阅", "My Subscriptions")
                                }
                            })
                            .text_size(px(TEXT_2XL))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || subscriptions_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_SM))
                                .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_2))
                        .child(
                            // Intuitive 2-state icon segmented control showing current active mode (Tip 020)
                            segment_track(dk)
                                .child(segment_item(
                                    dk,
                                    "",
                                    Some(IconName::LayoutGrid),
                                    move || s.subs_grid.get(),
                                    false,
                                    move || {
                                        if !s.subs_grid.get() {
                                            toggle_subs_view(s);
                                        }
                                    },
                                ))
                                .child(segment_item(
                                    dk,
                                    "",
                                    Some(IconName::LayoutList),
                                    move || !s.subs_grid.get(),
                                    false,
                                    move || {
                                        if s.subs_grid.get() {
                                            toggle_subs_view(s);
                                        }
                                    },
                                )),
                        )
                        .child(refresh_icon_button(s, move || refresh_all_subscriptions(s)))
                        .child(search_icon_button(s, move || open_search(s))),
                ),
        )
        // Segmented controls: (追更中 | 已入库) + (我的 | 全部)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_2))
                .px(px(PAGE_X))
                .pb(px(SP_3))
                .child(
                    segment_track(dk)
                        .flex_1()
                        .child(subs_segment_button(
                            s,
                            "active",
                            move || {
                                let n = s.subs_total.get().max(s.subs.get().len() as i64);
                                if l == Locale::En {
                                    format!("Active {n}")
                                } else {
                                    format!("追更中 {n}")
                                }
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
                                    tr(l, "已入库", "Library").to_string()
                                } else if l == Locale::En {
                                    format!("Library {n}")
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
                    segment_track(dk)
                        .flex_shrink_0()
                        .child(segment_item(
                            dk,
                            tr(l, "我的", "Mine"),
                            None,
                            move || s.subs_scope.get() != "all",
                            false,
                            move || switch_subs_scope(s, "mine"),
                        ))
                        .child(segment_item(
                            dk,
                            tr(l, "全部", "All"),
                            None,
                            move || s.subs_scope.get() == "all",
                            false,
                            move || switch_subs_scope(s, "all"),
                        )),
                ),
        )
        .child(isolated(when(
            move || s.subs_scope_unsupported.get() && s.subs_scope.get() == "mine",
            move || {
                styled_surface(view().p(px(SP_3)), dk, SurfaceKind::Warning, RAD_LG)
                    .mx(px(PAGE_X))
                    .mb(px(SP_3))
                    .flex_row()
                    .items_center()
                    .gap(px(SP_2))
                    .child(kubai_icon(IconName::Info, 16.0, IconTone::Warning, dk))
                    .child(
                        text(tr(
                            l,
                            "服务端插件版本过旧，暂未启用个人订阅隔离（当前为全站订阅）。请升级「公众号订阅」至 v1.0.9+。",
                            "Plugin version does not support personal scope isolation yet (showing all). Upgrade to v1.0.9+.",
                        ))
                        .flex_1()
                        .text_size(px(TEXT_SM))
                        .line_height(px(18.0))
                        .text_color(rgb(p.warning_text)),
                    )
            },
        )))
        .child(isolated(when(
            move || s.subs_tab.get() == "active",
            move || error_banner(s, s.subs_error, move || load_subscriptions(s)),
        )))
        .child(isolated(when(
            move || s.subs_tab.get() == "completed",
            move || {
                error_banner(s, s.subs_history_error, move || {
                    load_subscription_history(s)
                })
            },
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
                        .px(px(PAGE_X))
                        .pb(px(DOCK_CLEARANCE))
                        .gap(px(SP_3))
                        // Skeleton loading matching grid vs list geometry (Tip 017 + Tip 028)
                        .child(isolated(when(
                            move || {
                                (s.subs_tab.get() == "active"
                                    && s.subs_loading.get()
                                    && s.subs.get().is_empty())
                                    || (s.subs_tab.get() == "completed"
                                        && s.subs_history_loading.get()
                                        && s.subs_history.get().is_empty())
                            },
                            move || {
                                if s.subs_grid.get() {
                                    skeleton_poster_grid(dk, 3)
                                } else {
                                    skeleton_media_list(dk, 4)
                                }
                            },
                        )))
                        // Actionable new-arrivals banner on active tab
                        .child(when(
                            move || {
                                s.subs_scope.get() == "mine"
                                    && s.subs_tab.get() == "active"
                                    && s.subs_history_unseen.get() > 0
                            },
                            move || {
                                enter_rise(
                                    press_transition(
                                        styled_surface(
                                            view().p(px(SP_3)),
                                            dk,
                                            SurfaceKind::GlassTint,
                                            RAD_LG,
                                        )
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(SP_3)),
                                    ),
                                    DUR_TAB,
                                )
                                .active(|st| st.scale(0.98).opacity(0.84))
                                .on_press(move || switch_subs_tab(s, "completed"))
                                .child(kubai_icon(IconName::CheckCircle, 18.0, IconTone::Accent, dk))
                                .child(
                                    text(move || {
                                        let n = s.subs_history_unseen.get();
                                        if l == Locale::En {
                                            format!("{n} subscriptions added to library")
                                        } else {
                                            format!("最近有 {n} 部订阅已完成入库")
                                        }
                                    })
                                    .flex_1()
                                    .text_size(px(TEXT_SM))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.accent_text)),
                                )
                                .child(
                                    view()
                                        .px(px(SP_3))
                                        .py(px(SP_1))
                                        .rounded(px(RAD_PILL))
                                        .bg(rgb(p.accent_strong))
                                        .child(
                                            text(tr(l, "查看", "View"))
                                                .text_size(px(TEXT_XS))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(p.text_on_accent)),
                                        ),
                                )
                            },
                        ))
                        // Active subscriptions tab body
                        .child(when(
                            move || s.subs_tab.get() == "active",
                            move || {
                                view()
                                    .gap(px(SP_3))
                                    .child(when(
                                        move || {
                                            !s.subs_loading.get()
                                                && s.subs.get().is_empty()
                                                && s.subs_error.get().trim().is_empty()
                                        },
                                        move || {
                                            let secondary: Option<(String, Box<dyn Fn() + 'static>)> =
                                                if s.subs_scope.get() == "mine" {
                                                    Some((
                                                        tr(l, "看全站订阅", "View All").to_string(),
                                                        Box::new(move || {
                                                            switch_subs_scope(s, "all")
                                                        }),
                                                    ))
                                                } else {
                                                    None
                                                };
                                            empty_state_card(
                                                dk,
                                                DuotoneIcon::Popcorn,
                                                tr(l, "当前没有追更中的订阅", "No Active Subscriptions"),
                                                tr(
                                                    l,
                                                    "已入库的影片可切换到上方「已入库」查看，或去搜索添加新订阅。",
                                                    "Completed items appear under Library, or search to add a new subscription.",
                                                ),
                                                Some((
                                                    tr(l, "去搜索", "Search Titles").to_string(),
                                                    Box::new(move || open_search(s)),
                                                )),
                                                secondary,
                                            )
                                        },
                                    ))
                                    .child(when(
                                        move || s.subs_grid.get(),
                                        move || {
                                            view().gap(px(SP_4)).child(each(
                                                move || three_col_rows(s.subs.get()),
                                                |row| three_col_key(row, subscription_key),
                                                move |row, _| {
                                                    let (first, second, third) = row.get();
                                                    view()
                                                        .flex_row()
                                                        .gap(px(SP_3))
                                                        .child(
                                                            view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, first,
                                                                )),
                                                        )
                                                        .child(match second {
                                                            Some(item) => view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, item,
                                                                )),
                                                            None => view().flex_1().min_w(px(0.0)),
                                                        })
                                                        .child(match third {
                                                            Some(item) => view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, item,
                                                                )),
                                                            None => view().flex_1().min_w(px(0.0)),
                                                        })
                                                },
                                            ))
                                        },
                                    ))
                                    .child(when(
                                        move || !s.subs_grid.get(),
                                        move || {
                                            view().gap(px(SP_3)).child(each(
                                                move || s.subs.get(),
                                                subscription_key,
                                                move |item, _| subscription_card(s, item.get()),
                                            ))
                                        },
                                    ))
                                    .child(load_more_footer(
                                        s,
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
                                    .gap(px(SP_3))
                                    .child(when(
                                        move || s.subs_history_unsupported.get(),
                                        move || {
                                            empty_state_card(
                                                dk,
                                                DuotoneIcon::Upgrade,
                                                tr(l, "请更新后端插件", "Plugin Upgrade Required"),
                                                tr(
                                                    l,
                                                    "当前 MoviePilot 后端插件暂不支持已入库历史，请升级 WechatSubscribe 插件至 v1.0.7 及以上版本。",
                                                    "Upgrade WechatSubscribe plugin to v1.0.7+ to view completed library history.",
                                                ),
                                                None,
                                                None,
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
                                            empty_state_card(
                                                dk,
                                                DuotoneIcon::Inbox,
                                                tr(l, "暂无已入库记录", "No Completed Items Yet"),
                                                tr(
                                                    l,
                                                    "订阅的电影或剧集完成整理入库后会自动展示在这里。",
                                                    "Movies and series will appear here once downloaded and organized into your library.",
                                                ),
                                                Some((
                                                    tr(l, "去搜索订阅", "Search & Subscribe")
                                                        .to_string(),
                                                    Box::new(move || open_search(s)),
                                                )),
                                                Some((
                                                    tr(l, "查看追更中", "View Active").to_string(),
                                                    Box::new(move || switch_subs_tab(s, "active")),
                                                )),
                                            )
                                        },
                                    ))
                                    .child(when(
                                        move || {
                                            !s.subs_history_unsupported.get() && s.subs_grid.get()
                                        },
                                        move || {
                                            view().gap(px(SP_4)).child(each(
                                                move || three_col_rows(s.subs_history.get()),
                                                |row| three_col_key(row, subscription_key),
                                                move |row, _| {
                                                    let (first, second, third) = row.get();
                                                    view()
                                                        .flex_row()
                                                        .gap(px(SP_3))
                                                        .child(
                                                            view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, first,
                                                                )),
                                                        )
                                                        .child(match second {
                                                            Some(item) => view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, item,
                                                                )),
                                                            None => view().flex_1().min_w(px(0.0)),
                                                        })
                                                        .child(match third {
                                                            Some(item) => view()
                                                                .flex_1()
                                                                .min_w(px(0.0))
                                                                .child(subscription_grid_card(
                                                                    s, item,
                                                                )),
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
                                            view().gap(px(SP_3)).child(each(
                                                move || s.subs_history.get(),
                                                subscription_key,
                                                move |item, _| subscription_card(s, item.get()),
                                            ))
                                        },
                                    ))
                                    .child(load_more_footer(
                                        s,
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
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let completed = is_completed_subscription(&sub);
    let title = if sub.name.trim().is_empty() {
        tr(l, "未命名订阅", "Untitled").to_string()
    } else {
        sub.name.clone()
    };
    let subtitle = if completed {
        let date_short = short_date_text(&sub.date);
        if !date_short.is_empty() {
            if l == Locale::En {
                format!("Added {date_short}")
            } else {
                format!("入库 {date_short}")
            }
        } else if let Some(total) = sub.total_episode.filter(|v| *v > 0) {
            if l == Locale::En {
                format!("{total} eps")
            } else {
                format!("全 {total} 集")
            }
        } else {
            sub.year.clone()
        }
    } else {
        let progress = match (sub.total_episode, sub.lack_episode) {
            (Some(total), Some(lack)) if total > 0 => {
                let have = (total - lack).max(0);
                if l == Locale::En {
                    format!("{have}/{total} eps")
                } else {
                    format!("已入库 {have}/{total} 集")
                }
            }
            (Some(total), _) if total > 0 => {
                if l == Locale::En {
                    format!("Target {total} eps")
                } else {
                    format!("目标 {total} 集")
                }
            }
            (_, Some(lack)) if lack > 0 => {
                if l == Locale::En {
                    format!("{lack} eps left")
                } else {
                    format!("还差 {lack} 集")
                }
            }
            _ => String::new(),
        };
        if !progress.is_empty() {
            progress
        } else {
            let mut parts: Vec<String> = Vec::new();
            if !sub.year.trim().is_empty() {
                parts.push(sub.year.clone());
            }
            if sub.media_type == "电视剧" || sub.media_type.eq_ignore_ascii_case("tv") {
                if let Some(season) = sub.season {
                    parts.push(if l == Locale::En {
                        format!("S{season}")
                    } else {
                        format!("第 {season} 季")
                    });
                } else {
                    parts.push(i18n::localize_media_type(l, &sub.media_type));
                }
            } else if !sub.media_type.trim().is_empty() {
                parts.push(i18n::localize_media_type(l, &sub.media_type));
            }
            parts.join(" · ")
        }
    };

    let vote_val = vote_positive(sub.vote);
    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(dk, sub.poster.as_deref(), &title));
    if let Some((label, tone)) = format_subscription_state(l, &sub.state) {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(SP_2))
                .left(px(SP_2))
                .child(status_badge(dk, label, tone)),
        );
    }
    if sub.my_subscribed && s.subs_scope.get() == "all" {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .bottom(px(SP_2))
                .left(px(SP_2))
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(RAD_XS))
                .bg(rgb(p.accent_strong))
                .child(
                    text(tr(l, "我的", "Mine"))
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_on_accent)),
                ),
        );
    }
    if let Some(v) = vote_val {
        poster_wrap = poster_wrap.child(poster_score_badge(dk, v));
    }

    let mut info = view().gap(px(SP_1)).child(
        text(title)
            .number_of_lines(2u32)
            .text_size(px(TEXT_MD))
            .line_height(px(18.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text_primary)),
    );
    if !subtitle.is_empty() {
        info = info.child(
            text(subtitle)
                .number_of_lines(1u32)
                .text_size(px(TEXT_XS))
                .line_height(px(15.0))
                .text_color(if completed {
                    rgb(p.accent_text)
                } else {
                    rgb(p.text_muted)
                }),
        );
    }

    let sub_for_press = sub.clone();
    press_transition(view().gap(px(SP_2)))
        .active(|st| st.scale(0.97).opacity(0.86))
        .on_press(move || open_subscription_detail(s, sub_for_press.clone()))
        .child(poster_wrap)
        .child(info)
}

fn subscription_card(s: State, sub: Subscription) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let completed = is_completed_subscription(&sub);
    let mut meta_parts: Vec<String> = Vec::new();
    if !sub.year.trim().is_empty() {
        meta_parts.push(sub.year.clone());
    }
    meta_parts.push(if sub.media_type.trim().is_empty() {
        tr(l, "未知", "Unknown").to_string()
    } else {
        i18n::localize_media_type(l, &sub.media_type)
    });
    if sub.media_type == "电视剧" || sub.media_type.eq_ignore_ascii_case("tv") {
        if let Some(season) = sub.season {
            meta_parts.push(if l == Locale::En {
                format!("Season {season}")
            } else {
                format!("第 {season} 季")
            });
        }
    }
    let meta = meta_parts.join(" · ");
    let vote_val = vote_positive(sub.vote);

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
            .map(|total| {
                if l == Locale::En {
                    format!("All {total} episodes in library")
                } else {
                    format!("全 {total} 集已入库")
                }
            })
            .unwrap_or_default()
    } else {
        match (sub.total_episode, sub.lack_episode) {
            (Some(total), Some(lack)) if total > 0 => {
                let have = (total - lack).max(0);
                if l == Locale::En {
                    format!("{have}/{total} episodes downloaded")
                } else {
                    format!("已入库 {have}/{total} 集")
                }
            }
            (Some(total), _) if total > 0 => {
                if l == Locale::En {
                    format!("Target {total} episodes")
                } else {
                    format!("目标 {total} 集")
                }
            }
            (_, Some(lack)) if lack > 0 => {
                if l == Locale::En {
                    format!("{lack} episodes remaining")
                } else {
                    format!("还差 {lack} 集")
                }
            }
            _ => String::new(),
        }
    };

    let mut header_row = view().flex_row().items_start().gap(px(SP_2)).child(
        text(if sub.name.is_empty() {
            tr(l, "未命名订阅", "Untitled").to_string()
        } else {
            sub.name.clone()
        })
        .flex_1()
        .number_of_lines(2u32)
        .text_size(px(TEXT_LG))
        .line_height(px(22.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.text_primary)),
    );
    if sub.my_subscribed && s.subs_scope.get() == "all" {
        header_row = header_row.child(status_badge(dk, tr(l, "我的", "Mine"), BadgeTone::Accent));
    }
    if let Some((label, tone)) = format_subscription_state(l, &sub.state) {
        header_row = header_row.child(status_badge(dk, label, tone));
    }

    let mut meta_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(SP_2))
        .child(
            text(meta)
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted)),
        );
    if let Some(v) = vote_val {
        meta_row = meta_row.child(rating_inline(dk, v));
    }

    let mut info = view()
        .flex_1()
        .gap(px(SP_2))
        .child(header_row)
        .child(meta_row);

    if !progress.is_empty() {
        info = info.child(
            text(progress)
                .text_size(px(TEXT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.accent_text)),
        );
    }
    if let Some((have, total)) = progress_ratio {
        let remain = (total - have).max(0);
        info = info.child(
            view()
                .w_full()
                .h(px(SP_1))
                .flex_row()
                .rounded(px(RAD_PILL))
                .overflow_hidden()
                .bg(rgba(p.surface_muted))
                .child(
                    view()
                        .h_full()
                        .bg(rgb(p.accent_strong))
                        .flex_grow(have as f32),
                )
                .child(view().h_full().flex_grow(remain as f32)),
        );
    }
    if !sub.description.trim().is_empty() {
        info = info.child(
            text(sub.description.clone())
                .number_of_lines(2u32)
                .text_size(px(TEXT_XS))
                .line_height(px(16.0))
                .text_color(rgb(p.text_secondary)),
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
        let prefix = if completed {
            tr(l, "入库于", "Added")
        } else {
            tr(l, "更新于", "Updated")
        };
        info = info.child(
            text(format!("{prefix} {updated}"))
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted)),
        );
    }

    let sub_for_press = sub.clone();
    let card_r = RAD_XL;
    let card_pad = SP_3;
    let poster_r = inner_radius(card_r, card_pad);
    press_transition(glass_list_card(
        dk,
        view()
            .flex_row()
            .gap(px(SP_3))
            .rounded(px(card_r))
            .p(px(card_pad)),
    ))
    .active(|st| st.scale(0.98).opacity(0.86))
    .on_press(move || open_subscription_detail(s, sub_for_press.clone()))
    .child(poster_box(dk, sub.poster.as_deref(), 72.0, 108.0, poster_r))
    .child(info)
}

// ---------- Emby screen ----------

fn emby_subtitle(s: State) -> String {
    let l = loc(s);
    if s.emby_search_mode.get() {
        let kw = s.emby_search_keyword.get();
        return if l == Locale::En {
            format!("Results for \"{kw}\"")
        } else {
            format!("“{kw}”的库内搜索结果")
        };
    }
    if s.selected_server.get().is_empty() {
        return tr(l, "Emby 媒体资源", "Emby Media").to_string();
    }
    let library_id = s.selected_library.get();
    let library_name = if library_id == "latest" {
        tr(l, "最近入库", "Recently Added").to_string()
    } else {
        s.emby_libraries
            .get()
            .into_iter()
            .find(|library| library.id == library_id)
            .map(|library| library.name)
            .unwrap_or_else(|| tr(l, "媒体库", "Library").to_string())
    };
    format!("{} · {}", s.selected_server.get(), library_name)
}

fn emby_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(
                    view()
                        .flex_1()
                        .gap(px(SP_1))
                        .child(
                            text(tr(l, "媒体库", "Library"))
                                .text_size(px(TEXT_2XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || emby_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_SM))
                                .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_2))
                        .child(refresh_icon_button(s, move || refresh_emby(s)))
                        .child(
                            view()
                                .w(px(SP_10))
                                .h(px(SP_10))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .rounded(px(RAD_PILL))
                                .border_1()
                                .border_color(move || {
                                    if s.emby_search_open.get() || s.emby_search_mode.get() {
                                        rgba(p.accent_border)
                                    } else {
                                        rgba(p.border)
                                    }
                                })
                                .bg(move || {
                                    if s.emby_search_open.get() || s.emby_search_mode.get() {
                                        rgba(p.accent_soft)
                                    } else {
                                        rgba(p.surface_glass_strong)
                                    }
                                })
                                .shadow_xs()
                                .transition()
                                .duration(DUR_FAST)
                                .ease_bezier(
                                    EASE_OUT_STRONG[0],
                                    EASE_OUT_STRONG[1],
                                    EASE_OUT_STRONG[2],
                                    EASE_OUT_STRONG[3],
                                )
                                .active(|style| style.scale(0.90).opacity(0.78))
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
                                .child(when(
                                    move || s.emby_search_open.get() || s.emby_search_mode.get(),
                                    move || kubai_icon(IconName::Search, 18.0, IconTone::Accent, dk),
                                ))
                                .child(when(
                                    move || !s.emby_search_open.get() && !s.emby_search_mode.get(),
                                    move || {
                                        kubai_icon(IconName::Search, 18.0, IconTone::Primary, dk)
                                    },
                                )),
                        ),
                ),
        )
        .child(error_banner(s, s.emby_error, move || refresh_emby(s)))
        .child(isolated(when(
            move || !s.selected_server.get().is_empty(),
            move || {
                let drawer_open = move || s.emby_search_open.get() || s.emby_search_mode.get();
                view()
                    .pb(px(SP_3))
                    .child(
                        layout_drawer_transition(
                            view()
                                .w_full()
                                .overflow_hidden()
                                .h(px(SP_11 + SP_2))
                                .opacity(1.0_f32)
                                .translate_y(px(0.0))
                                .scale(1.0_f32)
                                .style_when(
                                    move || !drawer_open(),
                                    |st| {
                                        st.h(px(0.0))
                                            .opacity(0.0)
                                            .translate_y(px(-10.0))
                                            .scale(0.98)
                                    },
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_2))
                                .px(px(PAGE_X))
                                .pb(px(SP_2))
                                .child(
                                    glass_input_surface(
                                        dk,
                                        view()
                                            .flex_1()
                                            .h(px(SP_11))
                                            .pl(px(SP_3))
                                            .pr(px(SP_2))
                                            .flex_row()
                                            .items_center()
                                            .gap(px(SP_2)),
                                    )
                                    .child(kubai_icon(IconName::Search, 16.0, IconTone::Muted, dk))
                                    .child(when(
                                        move || drawer_open(),
                                        move || {
                                            input()
                                                .value(s.emby_query)
                                                .on_change(move |text: &str| {
                                                    s.emby_query.set(text.to_owned())
                                                })
                                                .on_submit(move |text: &str| {
                                                    run_emby_search(s, text.to_owned())
                                                })
                                                .placeholder(tr(
                                                    l,
                                                    "筛选当前 Emby 媒体库…",
                                                    "Search inside Emby library…",
                                                ))
                                                .placeholder_color(rgb(p.text_muted))
                                                .caret_color(rgb(p.accent))
                                                .text_color(rgb(p.text_primary))
                                                .text_size(px(TEXT_BASE))
                                                .flex_1()
                                                .h(px(SP_11))
                                        },
                                    ))
                                    .child(when(
                                        move || !drawer_open(),
                                        move || {
                                            text(tr(
                                                l,
                                                "筛选当前 Emby 媒体库…",
                                                "Search inside Emby library…",
                                            ))
                                            .number_of_lines(1u32)
                                            .flex_1()
                                            .text_size(px(TEXT_BASE))
                                            .text_color(rgb(p.text_muted))
                                        },
                                    ))
                                    .child(when(
                                        move || {
                                            drawer_open()
                                                && (!s.emby_query.get().is_empty()
                                                    || s.emby_search_mode.get())
                                        },
                                        move || {
                                            compact_icon_button(
                                                dk,
                                                IconName::Close,
                                                IconTone::Muted,
                                                RAD_PILL,
                                                move || {
                                                    if s.emby_search_mode.get() {
                                                        clear_emby_search(s);
                                                    } else {
                                                        s.emby_query.set(String::new());
                                                    }
                                                },
                                            )
                                        },
                                    )),
                                )
                                .child(
                                    // Fixed width prevents horizontal jitter on loading (Tip 028)
                                    press_transition(glass_primary_pill(
                                        dk,
                                        view()
                                            .w(px(76.0))
                                            .h(px(SP_11))
                                            .items_center()
                                            .justify_center(),
                                    ))
                                    .opacity(move || {
                                        if s.emby_loading.get() {
                                            0.6_f32
                                        } else {
                                            1.0_f32
                                        }
                                    })
                                    .active(|style| style.scale(0.96).opacity(0.82))
                                    .on_press(move || {
                                        if !drawer_open() {
                                            return;
                                        }
                                        let keyword = s.emby_query.get();
                                        if s.emby_search_mode.get() && keyword.trim().is_empty() {
                                            clear_emby_search(s);
                                        } else {
                                            run_emby_search(s, keyword);
                                        }
                                    })
                                    .child(
                                        text(move || {
                                            if s.emby_loading.get() && s.emby_search_mode.get() {
                                                tr(l, "查询中", "…").to_string()
                                            } else {
                                                tr(l, "搜库", "Find").to_string()
                                            }
                                        })
                                        .text_size(px(TEXT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_on_accent)),
                                    ),
                                ),
                        ),
                    )
                    .child(
                        layout_drawer_transition(view().gap(px(SP_2)))
                            .child(when(
                                move || s.emby_servers.get().len() > 1,
                                move || {
                                    scroll()
                                        .horizontal()
                                        .scrollbar(false)
                                        .w_full()
                                        .h(px(SP_11))
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(SP_2))
                                                .px(px(PAGE_X))
                                                .py(px(SP_1))
                                                .child(each(
                                                    move || s.emby_servers.get(),
                                                    |server| server.name.clone(),
                                                    move |server, _| {
                                                        let item = server.get();
                                                        let name = item.name.clone();
                                                        choice_chip(
                                                            dk,
                                                            item.name.clone(),
                                                            s.selected_server,
                                                            item.name.clone(),
                                                            move || {
                                                                select_emby_server(s, name.clone())
                                                            },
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
                                    .h(px(SP_11))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(SP_2))
                                            .px(px(PAGE_X))
                                            .py(px(SP_1))
                                            .child(choice_chip(
                                                dk,
                                                tr(l, "最近入库", "Recently Added").to_string(),
                                                s.selected_library,
                                                String::from("latest"),
                                                move || {
                                                    let server = s.selected_server.get();
                                                    apply_emby_library(
                                                        s,
                                                        server,
                                                        String::from("latest"),
                                                    );
                                                },
                                            ))
                                            .child(each(
                                                move || s.emby_libraries.get(),
                                                |library| {
                                                    format!("{}|{}", library.id, library.name)
                                                },
                                                move |library, _| {
                                                    let item = library.get();
                                                    let server = s.selected_server.get();
                                                    let name = item.name.clone();
                                                    choice_chip(
                                                        dk,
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
                            ),
                    )
            },
        )))
        .child(isolated(when(
            move || s.emby_search_mode.get(),
            move || {
                enter_rise(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(PAGE_X))
                        .pb(px(SP_2)),
                    DUR_TAB,
                )
                .child(
                    text(move || {
                        let kw = s.emby_search_keyword.get();
                        if l == Locale::En {
                            format!("Searching \"{kw}\" in Emby")
                        } else {
                            format!("在全部媒体库中搜索“{kw}”")
                        }
                    })
                    .text_size(px(TEXT_SM))
                    .text_color(rgb(p.text_muted)),
                )
                .child(text_link(
                    s,
                    tr(l, "返回媒体库", "Back to Library"),
                    move || clear_emby_search(s),
                ))
            },
        )))
        .child(
            layout_drawer_transition(view().flex_1()).child(
                scroll()
                    .flex_1()
                    .on_scroll(move |ev: &ScrollEvent| {
                        if is_near_scroll_bottom(ev) {
                            load_more_emby(s);
                        }
                    })
                .child(
                    view()
                        .px(px(PAGE_X))
                        .pb(px(DOCK_CLEARANCE))
                        .gap(px(SP_4))
                        .child(isolated(when(
                            move || {
                                s.emby_loading.get()
                                    && s.emby_items.get().is_empty()
                                    && s.emby_error.get().trim().is_empty()
                            },
                            move || skeleton_poster_grid(dk, 3),
                        )))
                        .child(when(
                            move || {
                                s.emby_loaded.get()
                                    && !s.emby_loading.get()
                                    && s.emby_servers.get().is_empty()
                                    && s.emby_error.get().trim().is_empty()
                            },
                            move || {
                                empty_state_card(
                                    dk,
                                    DuotoneIcon::Server,
                                    tr(l, "还没有可用的 Emby 媒体库", "No Emby Servers Configured"),
                                    tr(
                                        l,
                                        "请在 MoviePilot 中配置并启用 Emby 媒体服务器后重试。",
                                        "Configure and enable an Emby server in MoviePilot, then refresh.",
                                    ),
                                    Some((
                                        tr(l, "刷新重试", "Refresh").to_string(),
                                        Box::new(move || refresh_emby(s)),
                                    )),
                                    None,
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
                            move || {
                                empty_state_card(
                                    dk,
                                    DuotoneIcon::Popcorn,
                                    tr(l, "这里还没有内容", "This Library is Empty"),
                                    tr(
                                        l,
                                        "换一个媒体库看看，或者去搜索添加新影片。",
                                        "Switch to another library, or search to subscribe new titles.",
                                    ),
                                    Some((
                                        tr(l, "去搜索订阅", "Search Titles").to_string(),
                                        Box::new(move || open_search(s)),
                                    )),
                                    Some((
                                        tr(l, "刷新", "Refresh").to_string(),
                                        Box::new(move || refresh_emby(s)),
                                    )),
                                )
                            },
                        ))
                        .child(when(
                            move || {
                                !s.emby_loading.get()
                                    && s.emby_search_mode.get()
                                    && s.emby_items.get().is_empty()
                                    && s.emby_error.get().trim().is_empty()
                            },
                            move || {
                                empty_state_card(
                                    dk,
                                    DuotoneIcon::Search,
                                    tr(l, "媒体库里没有找到", "Not Found in Library"),
                                    tr(
                                        l,
                                        "换个关键词试试，也可以直接去全站搜索订阅这部影片。",
                                        "Try another keyword, or search globally to subscribe this title.",
                                    ),
                                    Some((
                                        tr(l, "去全站搜片订阅", "Search & Subscribe").to_string(),
                                        Box::new(move || {
                                            open_in_search(s, s.emby_search_keyword.get())
                                        }),
                                    )),
                                    Some((
                                        tr(l, "清空筛选", "Clear Search").to_string(),
                                        Box::new(move || clear_emby_search(s)),
                                    )),
                                )
                            },
                        ))
                        .child(view().gap(px(SP_4)).child(each(
                            move || three_col_rows(s.emby_items.get()),
                            |row| three_col_key(row, emby_item_key),
                            move |row, _| {
                                let (first, second, third) = row.get();
                                view()
                                    .flex_row()
                                    .gap(px(SP_3))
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
                            s,
                            s.emby_has_more,
                            s.emby_loading_more,
                            move || s.emby_items.get().len(),
                            move || load_more_emby(s),
                        )),
                ),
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


fn emby_grid_card(s: State, item: EmbyCard) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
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
            (Some(s_num), Some(e_num)) => meta_parts.push(format!("S{s_num}E{e_num}")),
            (Some(s_num), None) => meta_parts.push(if l == Locale::En {
                format!("S{s_num}")
            } else {
                format!("第 {s_num} 季")
            }),
            (None, Some(e_num)) => meta_parts.push(if l == Locale::En {
                format!("E{e_num}")
            } else {
                format!("第 {e_num} 集")
            }),
            (None, None) => {
                let media_label = i18n::localize_media_type(l, &item.media_type);
                if !media_label.is_empty() {
                    meta_parts.push(media_label);
                }
            }
        }
    }
    let meta = meta_parts.join(" · ");
    let vote_val = vote_positive(item.rating);
    let progress = item
        .played_percentage
        .or(item.percent)
        .filter(|value| *value > 0.0)
        .map(|value| {
            let pct = value.round() as i64;
            if l == Locale::En {
                format!("{pct}%")
            } else {
                format!("已看 {pct}%")
            }
        });

    let mut poster_wrap = view()
        .relative()
        .child(grid_poster(dk, item.image.as_deref(), &item.title));
    if let Some(progress_label) = progress {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(SP_2))
                .left(px(SP_2))
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(inner_radius(RAD_MD, SP_2)))
                .bg(rgb(p.accent_strong))
                .child(
                    text(progress_label)
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_on_accent)),
                ),
        );
    } else if item.played == Some(true) {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .top(px(SP_2))
                .left(px(SP_2))
                .px(px(SP_2))
                .py(px(SP_1))
                .rounded(px(inner_radius(RAD_MD, SP_2)))
                .bg(rgba(p.scrim_strong))
                .child(
                    text(tr(l, "已看", "Watched"))
                        .text_size(px(TEXT_XS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_on_accent)),
                ),
        );
    }
    if let Some(v) = vote_val {
        poster_wrap = poster_wrap.child(poster_score_badge(dk, v));
    }

    let mut info = view().gap(px(SP_1)).child(
        text(item.title.clone())
            .number_of_lines(2u32)
            .text_size(px(TEXT_MD))
            .line_height(px(18.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(p.text_primary)),
    );
    if !meta.is_empty() {
        info = info.child(
            text(meta)
                .number_of_lines(1u32)
                .text_size(px(TEXT_XS))
                .line_height(px(15.0))
                .text_color(rgb(p.text_muted)),
        );
    }

    let item_for_press = item.clone();
    press_transition(view().gap(px(SP_2)))
        .active(|style| style.scale(0.97).opacity(0.86))
        .on_press(move || open_emby_detail(s, item_for_press.clone()))
        .child(poster_wrap)
        .child(info)
}

// ---------- Search screen ----------

fn search_subtitle(s: State) -> String {
    let l = loc(s);
    if s.search_searched.get() {
        let total = s.search_results.get().len();
        let filter = s.search_filter.get();
        let shown = filtered_search_results(s).len();
        let kw = s.search_keyword.get();
        if filter != "all" && shown != total {
            match l {
                Locale::Zh => format!("“{kw}” · 当前 {shown} / 共 {total} 个结果"),
                Locale::En => format!("\"{kw}\" · {shown} of {total} results"),
            }
        } else {
            match l {
                Locale::Zh => format!("“{kw}” · 找到 {total} 个结果"),
                Locale::En => format!("\"{kw}\" · {total} results"),
            }
        }
    } else {
        tr(
            l,
            "输入电影或剧集片名，一键添加追更",
            "Search movies or series to subscribe in one tap",
        )
        .to_owned()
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
    let fallbacks = match loc(s) {
        Locale::Zh => ["三体", "沙丘", "繁花", "奥本海默", "星际穿越", "庆余年"],
        Locale::En => [
            "Dune",
            "Oppenheimer",
            "Interstellar",
            "3 Body Problem",
            "Frieren",
            "Shogun",
        ],
    };
    for fallback in fallbacks {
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
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    enter_rise(view().flex_1(), DUR_MD)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(icon_button(dk, IconName::ChevronLeft, IconTone::Primary, move || {
                    close_search(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .gap(px(SP_1))
                        .child(
                            text(tr(l, "搜索订阅", "Search"))
                                .text_size(px(TEXT_2XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || search_subtitle(s))
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_SM))
                                .text_color(rgb(p.text_muted)),
                        ),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_2))
                .px(px(PAGE_X))
                .pb(px(SP_3))
                .child(
                    styled_surface(
                        view()
                            .flex_1()
                            .h(px(SP_11))
                            .flex_row()
                            .items_center()
                            .gap(px(SP_2))
                            .pl(px(SP_4))
                            .pr(px(SP_2)),
                        dk,
                        SurfaceKind::GlassStrong,
                        RAD_PILL,
                    )
                    .child(kubai_icon(IconName::Search, 16.0, IconTone::Muted, dk))
                    .child(
                        input()
                            .value(s.search_query)
                            .on_change(move |text: &str| s.search_query.set(text.to_owned()))
                            .on_submit(move |text: &str| run_search(s, text.to_owned()))
                            .placeholder(tr(l, "输入片名，例如：三体", "Search title, e.g. Dune"))
                            .placeholder_color(rgb(p.text_muted))
                            .caret_color(rgb(p.accent))
                            .text_color(rgb(p.text_primary))
                            .text_size(px(TEXT_BASE))
                            .flex_1()
                            .h(px(SP_10)),
                    )
                    .child(when(
                        move || !s.search_query.get().is_empty() || s.search_searched.get(),
                        move || {
                            view()
                                .w(px(32.0))
                                .h(px(32.0))
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .rounded(px(RAD_PILL))
                                .bg(rgba(p.surface_subtle))
                                .transition()
                                .duration(DUR_FAST)
                                .ease_bezier(
                                    EASE_OUT_STRONG[0],
                                    EASE_OUT_STRONG[1],
                                    EASE_OUT_STRONG[2],
                                    EASE_OUT_STRONG[3],
                                )
                                .active(|style| style.scale(0.90).opacity(0.78))
                                .on_press(move || reset_search_input(s))
                                .child(kubai_icon(IconName::Close, 14.0, IconTone::Muted, dk))
                        },
                    )),
                )
                .child(
                    view()
                        .w(px(80.0))
                        .h(px(SP_11))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(px(RAD_PILL))
                        .border_1()
                        .border_color(rgba(p.accent_border))
                        .bg_linear_to_b()
                        .gradient_from(rgba(p.accent_grad_from))
                        .gradient_to(rgba(p.accent_grad_to))
                        .shadow_sm()
                        .opacity(move || if s.search_loading.get() { 0.6_f32 } else { 1.0_f32 })
                        .transition()
                        .duration(DUR_FAST)
                        .ease_bezier(
                            EASE_OUT_STRONG[0],
                            EASE_OUT_STRONG[1],
                            EASE_OUT_STRONG[2],
                            EASE_OUT_STRONG[3],
                        )
                        .active(|style| style.scale(0.96).opacity(0.82))
                        .on_press(move || {
                            if !s.search_loading.get() {
                                run_search(s, s.search_query.get());
                            }
                        })
                        .child(
                            text(move || {
                                if s.search_loading.get() {
                                    tr(l, "搜索中", "Busy").to_owned()
                                } else {
                                    tr(l, "搜索", "Search").to_owned()
                                }
                            })
                            .text_size(px(TEXT_MD))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_on_accent)),
                        ),
                ),
        )
        .child(isolated(when(
            move || s.search_searched.get() && !s.search_results.get().is_empty(),
            move || search_filter_bar(s),
        )))
        .child(error_banner(s, s.search_error, move || {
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
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(PAGE_X))
                    .pb(px(DOCK_CLEARANCE))
                    .gap(px(SP_3))
                    .child(when(
                        move || s.search_loading.get() && s.search_results.get().is_empty(),
                        move || skeleton_media_list(dk, 4),
                    ))
                    .child(when(
                        move || !s.search_searched.get() && !s.search_loading.get(),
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
                            empty_state_card(
                                dk,
                                DuotoneIcon::Search,
                                tr(l, "没有找到匹配的影片", "No Matching Titles"),
                                tr(
                                    l,
                                    "试试完整片名、英文原名，或换一个关键词重新搜索。",
                                    "Try the full title, original name, or a different keyword.",
                                ),
                                Some((
                                    tr(l, "清空重试", "Clear Search").to_owned(),
                                    Box::new(move || reset_search_input(s)),
                                )),
                                None,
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
                            empty_state_card(
                                dk,
                                DuotoneIcon::Clapperboard,
                                tr(l, "当前分类下暂无结果", "No Matches in This Category"),
                                tr(
                                    l,
                                    "切换回「全部」可查看所有匹配的电影与剧集。",
                                    "Switch back to All to see every matching movie and series.",
                                ),
                                Some((
                                    tr(l, "查看全部", "Show All").to_owned(),
                                    Box::new(move || s.search_filter.set(String::from("all"))),
                                )),
                                None,
                            )
                        },
                    ))
                    .child(view().gap(px(SP_3)).child(each(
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
    let l = loc(s);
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
        .gap(px(SP_2))
        .px(px(PAGE_X))
        .pb(px(SP_3))
        .child(search_filter_pill(s, "all", move || {
            format!("{} {}", tr(l, "全部", "All"), counts().0)
        }))
        .child(when(
            move || counts().1 > 0,
            move || {
                search_filter_pill(s, "movie", move || {
                    format!("{} {}", tr(l, "电影", "Movies"), counts().1)
                })
            },
        ))
        .child(when(
            move || counts().2 > 0,
            move || {
                search_filter_pill(s, "tv", move || {
                    format!("{} {}", tr(l, "剧集", "Series"), counts().2)
                })
            },
        ))
}

fn search_filter_pill(
    s: State,
    value: &'static str,
    label: impl Fn() -> String + 'static,
) -> impl IntoElement {
    let p = pal(s);
    view()
        .h(px(36.0))
        .px(px(SP_4))
        .items_center()
        .justify_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(move || {
            if s.search_filter.get() == value {
                rgba(p.accent_border)
            } else {
                rgba(p.border)
            }
        })
        .bg(move || {
            if s.search_filter.get() == value {
                rgba(p.accent_soft_strong)
            } else {
                rgba(p.surface_glass)
            }
        })
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.95).opacity(0.82))
        .on_press(move || s.search_filter.set(String::from(value)))
        .child(
            text(label)
                .text_size(px(TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if s.search_filter.get() == value {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_secondary)
                    }
                }),
        )
}

fn search_discovery(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    view()
        .gap(px(SP_4))
        .child(when(
            move || !s.search_history.get().is_empty(),
            move || {
                surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                    .gap(px(SP_3))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(SP_2))
                                    .child(kubai_icon(IconName::Clock, 15.0, IconTone::Muted, dk))
                                    .child(
                                        text(tr(l, "最近搜索", "Recent Searches"))
                                            .text_size(px(TEXT_MD))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.text_primary)),
                                    ),
                            )
                            .child(
                                view()
                                    .h(px(32.0))
                                    .px(px(SP_2))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(RAD_SM))
                                    .transition()
                                    .duration(DUR_FAST)
                                    .ease_bezier(
                                        EASE_OUT_STRONG[0],
                                        EASE_OUT_STRONG[1],
                                        EASE_OUT_STRONG[2],
                                        EASE_OUT_STRONG[3],
                                    )
                                    .active(|style| style.scale(0.94).opacity(0.78))
                                    .on_press(move || clear_search_history(s))
                                    .child(
                                        text(tr(l, "清空", "Clear"))
                                            .text_size(px(TEXT_SM))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(p.text_muted)),
                                    ),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(SP_2))
                            .child(each(
                                move || s.search_history.get(),
                                |kw| kw.clone(),
                                move |kw, _| quick_search_chip(s, kw.get(), false),
                            )),
                    )
            },
        ))
        .child(
            surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                .gap(px(SP_3))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_2))
                        .child(kubai_icon(IconName::Search, 15.0, IconTone::Accent, dk))
                        .child(
                            text(tr(l, "热门搜索", "Trending Searches"))
                                .text_size(px(TEXT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary)),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(SP_2))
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
                    .gap(px(SP_3))
                    .child(
                        text(tr(l, "热门发现", "Popular Right Now"))
                            .text_size(px(TEXT_LG))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text_primary)),
                    )
                    .child(
                        view()
                            .gap(px(SP_3))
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
                                        .gap(px(SP_3))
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
    let p = pal(s);
    let kw_press = keyword.clone();
    view()
        .h(px(36.0))
        .px(px(SP_3))
        .items_center()
        .justify_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(if accent {
            rgba(p.accent_border)
        } else {
            rgba(p.border_subtle)
        })
        .bg(if accent {
            rgba(p.accent_soft)
        } else {
            rgba(p.surface_subtle)
        })
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.95).opacity(0.82))
        .on_press(move || {
            s.search_query.set(kw_press.clone());
            run_search(s, kw_press.clone());
        })
        .child(
            text(keyword)
                .text_size(px(TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if accent {
                    rgb(p.accent_text)
                } else {
                    rgb(p.text_primary)
                }),
        )
}

fn search_result_card(s: State, candidate: Candidate) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    let is_tv = candidate.media_type == "电视剧";
    let season_count = candidate.number_of_seasons.unwrap_or(1).clamp(1, 30);
    let selected_season = signal(1_i64);
    let show_seasons = signal(false);
    let busy = signal(false);
    let feedback = signal(String::new());
    let feedback_ok = signal(true);

    let type_label = if candidate.media_type.trim().is_empty() {
        tr(l, "影视", "Media").to_owned()
    } else {
        localize_media_type(l, &candidate.media_type)
    };
    let vote_val = vote_positive(candidate.vote);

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
    let sub_media_id_press = sub_media_id.clone();
    let sub_title_press = sub_title.clone();
    let cand_my_sub = candidate.my_subscribed;
    let cand_global_sub = candidate.subscribed;

    let mut meta_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(SP_2))
        .child(status_badge(dk, type_label, BadgeTone::Neutral));
    if !candidate.year.trim().is_empty() {
        meta_row = meta_row.child(
            text(candidate.year.clone())
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted)),
        );
    }
    if is_tv && season_count > 1 {
        let seasons_text = match l {
            Locale::Zh => format!("共 {season_count} 季"),
            Locale::En => format!("{season_count} Seasons"),
        };
        meta_row = meta_row.child(
            text(seasons_text)
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted)),
        );
    }
    meta_row = meta_row
        .child(when(
            move || {
                search_card_sub_flags(s, &sub_media_id, &sub_title, cand_global_sub, cand_my_sub).1
            },
            move || status_badge(dk, tr(l, "已订阅", "Subscribed"), BadgeTone::Accent),
        ))
        .child(when(
            move || {
                let (global_sub, my_sub) = search_card_sub_flags(
                    s,
                    &sub_media_id_global,
                    &sub_title_global,
                    cand_global_sub,
                    cand_my_sub,
                );
                global_sub && !my_sub
            },
            move || status_badge(dk, tr(l, "全站追更中", "Site Tracking"), BadgeTone::Info),
        ));

    let cand_for_head = candidate.clone();
    let cand_for_poster = candidate.clone();
    let cand_for_button = candidate.clone();

    let mut top_clickable = view()
        .gap(px(SP_2))
        .on_press(move || open_candidate_detail(s, cand_for_head.clone()))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_2))
                .child(
                    text(candidate.title.clone())
                        .flex_1()
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_LG))
                        .line_height(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(kubai_icon(IconName::ChevronRight, 14.0, IconTone::Muted, dk)),
        )
        .child(meta_row);

    let overview = clean_overview_snippet(&candidate.overview);
    if !overview.is_empty() {
        top_clickable = top_clickable.child(
            text(overview)
                .number_of_lines(2u32)
                .text_size(px(TEXT_SM))
                .line_height(px(18.0))
                .text_color(rgb(p.text_muted)),
        );
    }

    let mut action_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(SP_2))
        .pt(px(SP_1))
        .child(
            view()
                .h(px(36.0))
                .px(px(SP_4))
                .items_center()
                .justify_center()
                .rounded(px(RAD_PILL))
                .border_1()
                .border_color(move || {
                    let (_, my_sub) = search_card_sub_flags(
                        s,
                        &sub_media_id_bd,
                        &sub_title_bd,
                        cand_global_sub,
                        cand_my_sub,
                    );
                    if !(is_tv && season_count > 1) && my_sub {
                        rgba(p.accent_border)
                    } else {
                        rgb(p.accent_strong)
                    }
                })
                .bg(move || {
                    let (_, my_sub) = search_card_sub_flags(
                        s,
                        &sub_media_id_bg,
                        &sub_title_bg,
                        cand_global_sub,
                        cand_my_sub,
                    );
                    if !(is_tv && season_count > 1) && my_sub {
                        rgba(p.accent_soft)
                    } else {
                        rgb(p.accent_strong)
                    }
                })
                .shadow_xs()
                .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
                .transition()
                .duration(DUR_FAST)
                .ease_bezier(
                    EASE_OUT_STRONG[0],
                    EASE_OUT_STRONG[1],
                    EASE_OUT_STRONG[2],
                    EASE_OUT_STRONG[3],
                )
                .active(|style| style.scale(0.96).opacity(0.82))
                .on_press(move || {
                    if busy.get() {
                        return;
                    }
                    let season = if is_tv {
                        Some(selected_season.get())
                    } else {
                        None
                    };
                    let (global_sub, my_sub) = search_card_sub_flags(
                        s,
                        &sub_media_id_press,
                        &sub_title_press,
                        cand_global_sub,
                        cand_my_sub,
                    );
                    let mut target = cand_for_button.clone();
                    target.subscribed = global_sub;
                    target.my_subscribed = my_sub;
                    if !(is_tv && season_count > 1) && my_sub {
                        unsubscribe_candidate(s, target, season, busy, feedback, feedback_ok);
                    } else {
                        subscribe_candidate(s, target, season, busy, feedback, feedback_ok);
                    }
                })
                .child(
                    text(move || {
                        if busy.get() {
                            return tr(l, "提交中…", "Saving…").to_owned();
                        }
                        let (global_sub, my_sub) = search_card_sub_flags(
                            s,
                            &sub_media_id_btn,
                            &sub_title_btn,
                            cand_global_sub,
                            cand_my_sub,
                        );
                        if is_tv && season_count > 1 {
                            let sn = selected_season.get();
                            if global_sub && !my_sub {
                                match l {
                                    Locale::Zh => format!("第 {sn} 季加入我的订阅"),
                                    Locale::En => format!("Add S{sn} to Mine"),
                                }
                            } else {
                                match l {
                                    Locale::Zh => format!("订阅第 {sn} 季"),
                                    Locale::En => format!("Subscribe S{sn}"),
                                }
                            }
                        } else if my_sub {
                            tr(l, "已订阅", "Subscribed").to_owned()
                        } else if global_sub {
                            tr(l, "加入我的订阅", "Add to Mine").to_owned()
                        } else {
                            tr(l, "订阅", "Subscribe").to_owned()
                        }
                    })
                    .text_size(px(TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        let (_, my_sub) = search_card_sub_flags(
                            s,
                            &sub_media_id_fg,
                            &sub_title_fg,
                            cand_global_sub,
                            cand_my_sub,
                        );
                        if !(is_tv && season_count > 1) && my_sub {
                            rgb(p.accent_text)
                        } else {
                            rgb(p.text_on_accent)
                        }
                    }),
                ),
        );

    if is_tv && season_count > 1 {
        action_row = action_row.child(
            view()
                .h(px(36.0))
                .px(px(SP_3))
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(SP_1))
                .rounded(px(RAD_PILL))
                .border_1()
                .border_color(move || {
                    if show_seasons.get() {
                        rgba(p.accent_border)
                    } else {
                        rgba(p.border)
                    }
                })
                .bg(move || {
                    if show_seasons.get() {
                        rgba(p.accent_soft)
                    } else {
                        rgba(p.surface_subtle)
                    }
                })
                .transition()
                .duration(DUR_FAST)
                .ease_bezier(
                    EASE_OUT_STRONG[0],
                    EASE_OUT_STRONG[1],
                    EASE_OUT_STRONG[2],
                    EASE_OUT_STRONG[3],
                )
                .active(|style| style.scale(0.95).opacity(0.82))
                .on_press(move || show_seasons.set(!show_seasons.get()))
                .child(
                    text(move || {
                        if show_seasons.get() {
                            tr(l, "收起选季", "Hide").to_owned()
                        } else {
                            tr(l, "选季", "Seasons").to_owned()
                        }
                    })
                    .text_size(px(TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if show_seasons.get() {
                            rgb(p.accent_text)
                        } else {
                            rgb(p.text_primary)
                        }
                    }),
                )
                .child(when(
                    move || show_seasons.get(),
                    move || kubai_icon(IconName::ChevronUp, 13.0, IconTone::Accent, dk),
                ))
                .child(when(
                    move || !show_seasons.get(),
                    move || kubai_icon(IconName::ChevronDown, 13.0, IconTone::Muted, dk),
                )),
        );
    }

    let mut info = view()
        .flex_1()
        .justify_between()
        .gap(px(SP_2))
        .child(top_clickable)
        .child(action_row);

    if is_tv && season_count > 1 {
        info = info.child(when(
            move || show_seasons.get(),
            move || {
                enter_rise(
                    view()
                        .pt(px(SP_1))
                        .flex_row()
                        .flex_wrap()
                        .gap(px(SP_2)),
                    DUR_TAB,
                )
                    .child(each(
                        move || (1..=season_count).collect::<Vec<i64>>(),
                        |season| season.to_string(),
                        move |season, _| {
                            let season_number = season.get();
                            let sn_label = match l {
                                Locale::Zh => format!("第 {season_number} 季"),
                                Locale::En => format!("S{season_number}"),
                            };
                            view()
                                .h(px(32.0))
                                .px(px(SP_3))
                                .items_center()
                                .justify_center()
                                .rounded(px(RAD_PILL))
                                .border_1()
                                .border_color(move || {
                                    if selected_season.get() == season_number {
                                        rgba(p.accent_border)
                                    } else {
                                        rgba(p.border)
                                    }
                                })
                                .bg(move || {
                                    if selected_season.get() == season_number {
                                        rgb(p.accent_strong)
                                    } else {
                                        rgba(p.surface_elevated)
                                    }
                                })
                                .transition()
                                .duration(DUR_FAST)
                                .ease_bezier(
                                    EASE_OUT_STRONG[0],
                                    EASE_OUT_STRONG[1],
                                    EASE_OUT_STRONG[2],
                                    EASE_OUT_STRONG[3],
                                )
                                .active(|style| style.scale(0.94).opacity(0.82))
                                .on_press(move || selected_season.set(season_number))
                                .child(
                                    text(sn_label)
                                        .text_size(px(TEXT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || {
                                            if selected_season.get() == season_number {
                                                rgb(p.text_on_accent)
                                            } else {
                                                rgb(p.text_primary)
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
                .text_size(px(TEXT_XS))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if feedback_ok.get() {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.danger_text)
                    }
                })
        },
    ));

    let poster_r = inner_radius(RAD_XL, SP_3);
    let mut poster_wrap = view()
        .relative()
        .flex_shrink_0()
        .on_press(move || open_candidate_detail(s, cand_for_poster.clone()))
        .child(poster_box(dk, candidate.poster.as_deref(), 84.0, 124.0, poster_r));
    if let Some(v) = vote_val {
        poster_wrap = poster_wrap.child(
            view()
                .absolute()
                .left(px(SP_1))
                .bottom(px(SP_1))
                .child(rating_pill(dk, v)),
        );
    }

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_3)
        .flex_row()
        .gap(px(SP_3))
        .child(poster_wrap)
        .child(info)
}

// ---------- Profile screen ----------

fn is_real_emby_user(user: &User) -> bool {
    if user.emby_bound {
        return true;
    }
    let name = user.username.trim();
    !name.is_empty() && name != "已授权用户"
}

fn current_user_avatar_url(s: State) -> Option<String> {
    s.user
        .get()
        .and_then(|user| api::image_url(user.avatar.as_deref()))
}

fn available_emby_servers(s: State) -> Vec<String> {
    if let Some(user) = s.user.get() {
        if !user.emby_servers.is_empty() {
            return user.emby_servers;
        }
    }
    s.emby_servers
        .get()
        .into_iter()
        .map(|server| server.name)
        .collect()
}

fn resolved_server_name(s: State) -> String {
    if let Some(user) = s.user.get() {
        let server = user.server.trim();
        if !server.is_empty() {
            return server.to_owned();
        }
    }
    let servers = available_emby_servers(s);
    if !servers.is_empty() {
        return servers.join(" / ");
    }
    String::new()
}

fn emby_account_card(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);
    // 0 = closed, 1 = bind existing, 2 = direct register with one-time invite code
    let form_mode = signal(0_u8);
    let busy = signal(false);
    let emby_username = signal(String::new());
    let emby_password = signal(String::new());
    let selected_srv = signal(String::new());
    let reg_invite = signal(String::new());
    let reg_username = signal(String::new());
    let reg_password = signal(String::new());
    let reg_password_confirm = signal(String::new());
    let error = signal(String::new());

    let open_bind_form = move || {
        if busy.get() {
            return;
        }
        let servers = available_emby_servers(s);
        let current_srv = s
            .user
            .get()
            .map(|u| u.server.trim().to_owned())
            .unwrap_or_default();
        if !current_srv.is_empty() && (servers.is_empty() || servers.iter().any(|n| n == &current_srv)) {
            selected_srv.set(current_srv);
        } else if let Some(first) = servers.first() {
            selected_srv.set(first.clone());
        } else {
            selected_srv.set(String::new());
        }
        emby_username.set(String::new());
        emby_password.set(String::new());
        error.set(String::new());
        close_confirm(s);
        form_mode.set(1);
    };

    let open_register_form = move || {
        if busy.get() {
            return;
        }
        reg_invite.set(String::new());
        reg_username.set(String::new());
        reg_password.set(String::new());
        reg_password_confirm.set(String::new());
        error.set(String::new());
        close_confirm(s);
        form_mode.set(2);
    };

    let close_form = move || {
        if busy.get() {
            return;
        }
        emby_password.set(String::new());
        reg_password.set(String::new());
        reg_password_confirm.set(String::new());
        error.set(String::new());
        form_mode.set(0);
    };

    let submit_bind = move || {
        if busy.get() {
            return;
        }
        let username = emby_username.get().trim().to_owned();
        let password = emby_password.get();
        if username.is_empty() {
            error.set(tr(l, "请输入 Emby 用户名", "Please enter your Emby username").to_owned());
            return;
        }
        let token = s.token.get();
        if token.is_empty() {
            return;
        }
        let srv = selected_srv.get().trim().to_owned();
        busy.set(true);
        error.set(String::new());
        spawn_app(async move {
            let srv_opt = if srv.is_empty() { None } else { Some(srv.as_str()) };
            match api::bind_emby(&token, &username, &password, srv_opt).await {
                Ok(updated) => {
                    let display_name = updated.username.clone();
                    s.user.set(Some(updated));
                    emby_username.try_set(String::new());
                    emby_password.try_set(String::new());
                    form_mode.try_set(0);
                    error.try_set(String::new());
                    let msg = match l {
                        Locale::Zh => format!("已绑定 Emby 账号 {display_name}"),
                        Locale::En => format!("Linked Emby account {display_name}"),
                    };
                    show_toast(s, ToastTone::Success, msg);
                }
                Err(err) if err.unauthorized => {
                    handle_unauthorized(s, err);
                }
                Err(err) => {
                    error.try_set(err.message.clone());
                    show_toast(s, ToastTone::Error, err.message);
                }
            }
            busy.try_set(false);
        });
    };

    let submit_register = move || {
        if busy.get() {
            return;
        }
        let invite_raw = reg_invite.get();
        let user_raw = reg_username.get();
        let password = reg_password.get();
        let confirm = reg_password_confirm.get();
        let (invite, username) = match validate_emby_register_form(
            l, &invite_raw, &user_raw, &password, &confirm,
        ) {
            Ok(pair) => pair,
            Err(msg) => {
                error.set(msg);
                return;
            }
        };
        let token = s.token.get();
        if token.is_empty() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        spawn_app(async move {
            match api::register_emby_me(&token, &invite, &username, &password).await {
                Ok(data) => {
                    let mut updated = data.user;
                    if updated.emby_url.trim().is_empty() && !data.emby_url.trim().is_empty() {
                        updated.emby_url = data.emby_url;
                    }
                    let display_name = updated.username.clone();
                    s.user.set(Some(updated));
                    reg_invite.try_set(String::new());
                    reg_username.try_set(String::new());
                    reg_password.try_set(String::new());
                    reg_password_confirm.try_set(String::new());
                    form_mode.try_set(0);
                    error.try_set(String::new());
                    let msg = match l {
                        Locale::Zh => format!("Emby 账号 {display_name} 注册成功并已绑定"),
                        Locale::En => format!("Created & linked Emby account {display_name}"),
                    };
                    show_toast(s, ToastTone::Success, msg);
                }
                Err(err) if err.unauthorized => {
                    handle_unauthorized(s, err);
                }
                Err(err) => {
                    error.try_set(err.message.clone());
                    show_toast(s, ToastTone::Error, err.message);
                }
            }
            busy.try_set(false);
        });
    };

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
        .gap(px(SP_3))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_2))
                        .child(kubai_icon_filled(IconName::User, 16.0, IconTone::Accent, dk))
                        .child(
                            text(tr(l, "Emby 账号绑定", "Emby Account"))
                                .text_size(px(TEXT_BASE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_primary)),
                        ),
                )
                .child(when(
                    move || s.user.get().as_ref().is_some_and(is_real_emby_user),
                    move || status_badge(dk, tr(l, "已绑定", "Linked"), BadgeTone::Accent),
                ))
                .child(when(
                    move || !s.user.get().as_ref().is_some_and(is_real_emby_user),
                    move || status_badge(dk, tr(l, "未绑定", "Not Linked"), BadgeTone::Neutral),
                )),
        )
        .child(when(
            move || form_mode.get() == 0,
            move || {
                view()
                    .gap(px(SP_3))
                    .child(
                        text(move || {
                            if let Some(user) = s.user.get().filter(is_real_emby_user) {
                                let srv = user.server.trim();
                                match (l, srv.is_empty()) {
                                    (Locale::Zh, false) => {
                                        format!("当前已绑定 {}（{}），已同步个人用户名与头像。", user.username, srv)
                                    }
                                    (Locale::Zh, true) => {
                                        format!("当前已绑定 Emby 账号 {}。", user.username)
                                    }
                                    (Locale::En, false) => {
                                        format!("Linked as {} ({}). Profile name and avatar synced.", user.username, srv)
                                    }
                                    (Locale::En, true) => {
                                        format!("Linked as Emby user {}.", user.username)
                                    }
                                }
                            } else {
                                tr(
                                    l,
                                    "可绑定已有 Emby 账号实时验证身份，或凭管理员提供的一次性邀请码直接注册新账号。",
                                    "Link an existing Emby account or create a new one with a one-time invite code.",
                                )
                                .to_owned()
                            }
                        })
                        .text_size(px(TEXT_SM))
                        .line_height(px(18.0))
                        .text_color(rgb(p.text_muted)),
                    )
                    .child(when(
                        move || {
                            s.user.get().as_ref().is_some_and(|u| {
                                is_real_emby_user(u) && !u.emby_url.trim().is_empty()
                            })
                        },
                        move || {
                            styled_surface(
                                view().px(px(SP_3)).py(px(SP_2)),
                                dk,
                                SurfaceKind::Subtle,
                                RAD_LG,
                            )
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(SP_2))
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap(px(2.0))
                                    .child(
                                        text(tr(l, "Emby 客户端地址", "Emby Server URL"))
                                            .text_size(px(TEXT_XS))
                                            .text_color(rgb(p.text_muted)),
                                    )
                                    .child(
                                        text(move || {
                                            s.user
                                                .get()
                                                .map(|u| u.emby_url)
                                                .unwrap_or_default()
                                        })
                                        .text_size(px(TEXT_SM))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_primary))
                                        .number_of_lines(1u32),
                                    ),
                            )
                            .child(
                                press_transition(glass_secondary_pill(
                                    dk,
                                    view()
                                        .h(px(30.0))
                                        .px(px(SP_3))
                                        .items_center()
                                        .justify_center(),
                                ))
                                .active(|st| st.scale(0.95).opacity(0.80))
                                .on_press(move || {
                                    if let Some(url) = s.user.get().map(|u| u.emby_url) {
                                        copy_external_link(
                                            s,
                                            &url,
                                            tr(l, "已复制 Emby 地址", "Copied Emby URL"),
                                        );
                                    }
                                })
                                .child(
                                    text(tr(l, "复制地址", "Copy"))
                                        .text_size(px(TEXT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.accent)),
                                ),
                            )
                        },
                    ))
                    .child(when(
                        move || !s.user.get().as_ref().is_some_and(is_real_emby_user),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_2))
                                .child(
                                    action_button(
                                        dk,
                                        tr(l, "绑定 Emby 账号", "Link Emby"),
                                        None,
                                        ButtonVariant::Primary,
                                        true,
                                        open_bind_form,
                                    )
                                    .flex_1(),
                                )
                                .child(
                                    action_button(
                                        dk,
                                        tr(l, "邀请码注册", "Register"),
                                        None,
                                        ButtonVariant::Secondary,
                                        true,
                                        open_register_form,
                                    )
                                    .flex_1(),
                                )
                        },
                    ))
                    .child(when(
                        move || s.user.get().as_ref().is_some_and(is_real_emby_user),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_2))
                                .child(
                                    action_button(
                                        dk,
                                        tr(l, "更换账号", "Switch Account"),
                                        None,
                                        ButtonVariant::Secondary,
                                        true,
                                        open_bind_form,
                                    )
                                    .flex_1(),
                                )
                                .child(when(
                                    move || s.user.get().is_some_and(|u| u.can_unbind_emby),
                                    move || {
                                        action_button(
                                            dk,
                                            tr(l, "解除绑定", "Unlink"),
                                            None,
                                            ButtonVariant::Danger,
                                            true,
                                            move || {
                                                if !busy.get() {
                                                    error.set(String::new());
                                                    open_confirm(s, ConfirmAction::UnbindEmby);
                                                }
                                            },
                                        )
                                    },
                                ))
                        },
                    ))
            },
        ))
        .child(when(
            move || form_mode.get() == 1,
            move || {
                enter_rise(view().gap(px(SP_3)), DUR_MD)
                    .child(when(
                        move || available_emby_servers(s).len() > 1,
                        move || {
                            view()
                                .gap(px(SP_2))
                                .child(
                                    text(tr(l, "选择 Emby 服务器", "Emby Server"))
                                        .text_size(px(TEXT_XS))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_muted)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .gap(px(SP_2))
                                        .child(each(
                                            move || available_emby_servers(s),
                                            |name| name.clone(),
                                            move |name, _| {
                                                view()
                                                    .h(px(32.0))
                                                    .px(px(SP_3))
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(px(RAD_PILL))
                                                    .border_1()
                                                    .border_color(rgba(p.border_strong))
                                                    .bg(rgba(p.surface_elevated))
                                                    .transition()
                                                    .duration(DUR_FAST)
                                                    .ease_bezier(
                                                        EASE_OUT_STRONG[0],
                                                        EASE_OUT_STRONG[1],
                                                        EASE_OUT_STRONG[2],
                                                        EASE_OUT_STRONG[3],
                                                    )
                                                    .style_when(
                                                        move || selected_srv.get() == name.get(),
                                                        move |st| {
                                                            st.border_color(rgba(p.accent_border))
                                                                .bg(rgba(p.accent_soft))
                                                        },
                                                    )
                                                    .active(|st| st.scale(0.95).opacity(0.82))
                                                    .on_press(move || {
                                                        selected_srv.set(name.get());
                                                    })
                                                    .child(
                                                        text(move || name.get())
                                                            .text_size(px(TEXT_SM))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(p.text_primary)),
                                                    )
                                            },
                                        )),
                                )
                        },
                    ))
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(emby_username)
                                .on_change(move |val: &str| {
                                    emby_username.set(val.to_owned());
                                })
                                .placeholder(tr(l, "Emby 用户名", "Emby username"))
                                .max_length(128u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(emby_password)
                                .on_change(move |val: &str| {
                                    emby_password.set(val.to_owned());
                                })
                                .masked(true)
                                .placeholder(tr(
                                    l,
                                    "Emby 密码（无密码可留空）",
                                    "Emby password (blank if none)",
                                ))
                                .max_length(256u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        text(tr(
                            l,
                            "密码仅用于向 Emby 服务器实时校验，不会被保存。",
                            "Verified directly against Emby; your password is never saved.",
                        ))
                        .text_size(px(TEXT_XS))
                        .line_height(px(16.0))
                        .text_color(rgb(p.text_muted)),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(SP_2))
                            .child(action_button(
                                dk,
                                tr(l, "取消", "Cancel"),
                                None,
                                ButtonVariant::Secondary,
                                true,
                                close_form,
                            ))
                            .child(when(
                                move || !busy.get(),
                                move || {
                                    action_button(
                                        dk,
                                        tr(l, "验证并绑定", "Verify & Link"),
                                        Some(IconName::Check),
                                        ButtonVariant::Primary,
                                        true,
                                        submit_bind,
                                    )
                                    .flex_1()
                                },
                            ))
                            .child(when(
                                move || busy.get(),
                                move || {
                                    action_button(
                                        dk,
                                        tr(l, "正在验证…", "Verifying…"),
                                        None,
                                        ButtonVariant::Primary,
                                        true,
                                        move || {},
                                    )
                                    .flex_1()
                                    .opacity(0.65)
                                },
                            )),
                    )
            },
        ))
        .child(when(
            move || form_mode.get() == 2,
            move || {
                enter_rise(view().gap(px(SP_3)), DUR_MD)
                    .child(
                        text(tr(
                            l,
                            "输入管理员提供的一次性邀请码，直接创建新的 Emby 账号并绑定到当前门户账号（限用 1 次）。",
                            "Enter a one-time invite code to create and link a new Emby account.",
                        ))
                        .text_size(px(TEXT_XS))
                        .line_height(px(16.0))
                        .text_color(rgb(p.text_muted)),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(reg_invite)
                                .on_change(move |val: &str| {
                                    reg_invite.set(val.trim().to_ascii_uppercase());
                                })
                                .placeholder(tr(l, "一次性邀请码", "One-time invite code"))
                                .max_length(64u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(reg_username)
                                .on_change(move |val: &str| {
                                    reg_username.set(val.to_owned());
                                })
                                .placeholder(tr(l, "Emby 用户名（2-32 位）", "Emby username (2–32 chars)"))
                                .max_length(32u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(reg_password)
                                .on_change(move |val: &str| {
                                    reg_password.set(val.to_owned());
                                })
                                .masked(true)
                                .placeholder(tr(l, "设置密码（至少 6 位）", "Password (min 6 chars)"))
                                .max_length(64u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(reg_password_confirm)
                                .on_change(move |val: &str| {
                                    reg_password_confirm.set(val.to_owned());
                                })
                                .masked(true)
                                .placeholder(tr(l, "再次输入密码确认", "Confirm password"))
                                .max_length(64u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_BASE))
                                .w_full()
                                .h(px(SP_11))
                                .px(px(SP_4)),
                        ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(SP_2))
                            .child(action_button(
                                dk,
                                tr(l, "取消", "Cancel"),
                                None,
                                ButtonVariant::Secondary,
                                true,
                                close_form,
                            ))
                            .child(when(
                                move || !busy.get(),
                                move || {
                                    action_button(
                                        dk,
                                        tr(l, "立即注册", "Create Account"),
                                        Some(IconName::Check),
                                        ButtonVariant::Primary,
                                        true,
                                        submit_register,
                                    )
                                    .flex_1()
                                },
                            ))
                            .child(when(
                                move || busy.get(),
                                move || {
                                    action_button(
                                        dk,
                                        tr(l, "正在创建…", "Creating…"),
                                        None,
                                        ButtonVariant::Primary,
                                        true,
                                        move || {},
                                    )
                                    .flex_1()
                                    .opacity(0.65)
                                },
                            )),
                    )
            },
        ))
        .child(when(
            move || !error.get().is_empty(),
            move || {
                text(move || error.get())
                    .text_size(px(TEXT_SM))
                    .line_height(px(18.0))
                    .text_color(rgb(p.danger_text))
            },
        ))
}

fn profile_stat_card(
    s: State,
    value: impl IntoReactive<SharedString> + 'static,
    label: impl IntoReactive<SharedString> + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let dk = is_dark(s);
    let p = pal(s);
    press_transition(
        surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
            .flex_1()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(SP_3)),
    )
    .active(|style| style.scale(0.98).opacity(0.84))
    .on_press(on_press)
        .child(
            view()
                .gap(px(SP_1))
                .child(
                    text(value)
                        .text_size(px(TEXT_2XL))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(
                    text(label)
                        .text_size(px(TEXT_SM))
                        .text_color(rgb(p.text_muted)),
                ),
        )
        .child(kubai_icon(IconName::ChevronRight, 16.0, IconTone::Muted, dk))
}

fn profile_info_row(
    s: State,
    label: &'static str,
    value: impl IntoReactive<SharedString> + 'static,
    accent: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    let p = pal(s);
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(SP_3))
        .py(px(SP_3))
        .child(
            text(label)
                .text_size(px(TEXT_MD))
                .text_color(rgb(p.text_muted)),
        )
        .child(
            text(value)
                .number_of_lines(1u32)
                .text_size(px(TEXT_MD))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if accent() {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_primary)
                    }
                }),
        )
}

fn wechat_account(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
        .gap(px(SP_3))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(tr(l, "微信一键登录", "WeChat One-Tap Sign-In"))
                        .text_size(px(TEXT_BASE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                )
                .child(status_badge(dk, tr(l, "已开启", "Enabled"), BadgeTone::Accent)),
        )
        .child(
            text(tr(
                l,
                "下次打开免绑定码登录；普通退出登录会保留微信关联。",
                "Skip the bind code next time. Regular sign-out keeps your WeChat link.",
            ))
            .text_size(px(TEXT_SM))
            .line_height(px(18.0))
            .text_color(rgb(p.text_muted)),
        )
        .child(view().flex_row().child(action_button(
            dk,
            tr(l, "解除微信关联", "Unlink WeChat"),
            None,
            ButtonVariant::Danger,
            true,
            move || open_confirm(s, ConfirmAction::UnlinkWechat),
        )))
}

fn profile_preferences_card(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
        .gap(px(SP_4))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_2))
                .child(kubai_icon(IconName::Sliders, 16.0, IconTone::Accent, dk))
                .child(
                    text(tr(l, "显示与语言", "Appearance & Language"))
                        .text_size(px(TEXT_BASE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.text_primary)),
                ),
        )
        .child(
            view()
                .gap(px(SP_2))
                .child(
                    text(tr(l, "外观主题", "Appearance"))
                        .text_size(px(TEXT_SM))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.text_muted)),
                )
                .child(
                    segment_track(dk)
                        .child(segment_item(
                            dk,
                            tr(l, "跟随系统", "System"),
                            Some(IconName::Monitor),
                            move || s.theme_pref.get() == ThemePref::System,
                            true,
                            move || set_theme_pref(s, ThemePref::System),
                        ))
                        .child(segment_item(
                            dk,
                            tr(l, "浅色", "Light"),
                            Some(IconName::Sun),
                            move || s.theme_pref.get() == ThemePref::Light,
                            true,
                            move || set_theme_pref(s, ThemePref::Light),
                        ))
                        .child(segment_item(
                            dk,
                            tr(l, "深色", "Dark"),
                            Some(IconName::Moon),
                            move || s.theme_pref.get() == ThemePref::Dark,
                            true,
                            move || set_theme_pref(s, ThemePref::Dark),
                        )),
                ),
        )
        .child(
            view()
                .gap(px(SP_2))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_1))
                        .child(kubai_icon(IconName::Globe, 13.0, IconTone::Muted, dk))
                        .child(
                            text(tr(l, "界面语言", "Language"))
                                .text_size(px(TEXT_SM))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(
                    segment_track(dk)
                        .child(segment_item(
                            dk,
                            "中文",
                            None,
                            move || s.locale.get() == Locale::Zh,
                            true,
                            move || set_locale(s, Locale::Zh),
                        ))
                        .child(segment_item(
                            dk,
                            "English",
                            None,
                            move || s.locale.get() == Locale::En,
                            true,
                            move || set_locale(s, Locale::En),
                        )),
                ),
        )
}

fn profile_screen(s: State) -> impl IntoElement {
    cleanup(move || {
        s.logout_busy.set(false);
        s.confirm_busy.set(false);
        s.confirm_action.set(None);
        s.confirm_error.set(String::new());
    });
    let dk = is_dark(s);
    let l = loc(s);
    let p = pal(s);

    view()
        .flex_1()
        .child(page_header(
            s,
            tr(l, "我的", "Profile"),
            move || {
                if s.profile_loading.get() {
                    tr(l, "正在刷新账号信息…", "Refreshing account…").to_owned()
                } else {
                    tr(l, "个人账号、外观与语言设置", "Account, appearance & language").to_owned()
                }
            },
            move || refresh_profile(s),
        ))
        .child(error_banner(s, s.profile_error, move || refresh_profile(s)))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(PAGE_X))
                    .pb(px(DOCK_CLEARANCE))
                    .gap(px(SP_4))
                    .child(
                        surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                            .flex_row()
                            .items_center()
                            .gap(px(SP_4))
                            .child(
                                view()
                                    .h(px(56.0))
                                    .w(px(56.0))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .overflow_hidden()
                                    .rounded(px(RAD_PILL))
                                    .border_1()
                                    .border_color(rgba(p.accent_border))
                                    .bg_linear_to_b()
                                    .gradient_from(rgba(p.accent_grad_from))
                                    .gradient_to(rgba(p.accent_grad_to))
                                    .shadow_sm()
                                    .child(each(
                                        move || current_user_avatar_url(s).into_iter().collect::<Vec<_>>(),
                                        |url| url.clone(),
                                        move |url, _| {
                                            image(url.get())
                                                .w(px(56.0))
                                                .h(px(56.0))
                                                .object_fit(ResizeMode::Cover)
                                                .rounded(px(RAD_PILL))
                                        },
                                    ))
                                    .child(when(
                                        move || current_user_avatar_url(s).is_none(),
                                        move || {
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
                                            .text_size(px(TEXT_2XL))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(p.text_on_accent))
                                        },
                                    )),
                            )
                            .child(
                                view()
                                    .flex_1()
                                    .gap(px(SP_1))
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(SP_2))
                                            .child(
                                                text(move || {
                                                    let name = s
                                                        .user
                                                        .get()
                                                        .map(|u| u.username.trim().to_owned())
                                                        .unwrap_or_default();
                                                    if name.is_empty() {
                                                        tr(l, "Emby 用户", "Emby User").to_owned()
                                                    } else {
                                                        name
                                                    }
                                                })
                                                .number_of_lines(1u32)
                                                .text_size(px(TEXT_XL))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(rgb(p.text_primary)),
                                            )
                                            .child(when(
                                                move || {
                                                    s.user
                                                        .get()
                                                        .as_ref()
                                                        .is_some_and(|u| u.is_admin)
                                                },
                                                move || {
                                                    status_badge(
                                                        dk,
                                                        tr(l, "管理员", "Admin"),
                                                        BadgeTone::Info,
                                                    )
                                                },
                                            ))
                                            .child(when(
                                                move || {
                                                    s.user
                                                        .get()
                                                        .as_ref()
                                                        .is_some_and(is_real_emby_user)
                                                },
                                                move || {
                                                    status_badge(
                                                        dk,
                                                        tr(l, "Emby 账号", "Emby"),
                                                        BadgeTone::Accent,
                                                    )
                                                },
                                            ))
                                            .child(when(
                                                move || {
                                                    !s.user
                                                        .get()
                                                        .as_ref()
                                                        .is_some_and(is_real_emby_user)
                                                },
                                                move || {
                                                    status_badge(
                                                        dk,
                                                        tr(l, "白名单授权", "Allowlist"),
                                                        BadgeTone::Neutral,
                                                    )
                                                },
                                            )),
                                    )
                                    .child(
                                        text(move || {
                                            let server = resolved_server_name(s);
                                            if !server.is_empty() {
                                                match l {
                                                    Locale::Zh => format!("Emby 服务器：{server}"),
                                                    Locale::En => format!("Emby Server: {server}"),
                                                }
                                            } else if s
                                                .user
                                                .get()
                                                .as_ref()
                                                .is_some_and(is_real_emby_user)
                                            {
                                                tr(l, "已关联 Emby 账号", "Linked to Emby account")
                                                    .to_owned()
                                            } else {
                                                tr(
                                                    l,
                                                    "尚未绑定 Emby 账号，可在下方验证绑定",
                                                    "Emby not linked yet — verify below to link",
                                                )
                                                .to_owned()
                                            }
                                        })
                                        .number_of_lines(2u32)
                                        .text_size(px(TEXT_SM))
                                        .line_height(px(18.0))
                                        .text_color(rgb(p.text_muted)),
                                    ),
                            ),
                    )
                    .child(when(
                        move || s.user.get().as_ref().is_some_and(|u| u.is_admin),
                        move || {
                            press_transition(
                                surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(SP_3)),
                            )
                            .active(|st| st.scale(0.985).opacity(0.92))
                            .on_press(move || open_admin_center(s))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(SP_3))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .child(
                                        view()
                                            .h(px(40.0))
                                            .w(px(40.0))
                                            .flex_shrink_0()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(RAD_LG))
                                            .border_1()
                                            .border_color(rgba(p.accent_border))
                                            .bg(rgba(p.accent_soft))
                                            .child(kubai_icon(
                                                IconName::Sliders,
                                                20.0,
                                                IconTone::Accent,
                                                dk,
                                            )),
                                    )
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap(px(2.0))
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(SP_2))
                                                    .child(
                                                        text(tr(l, "管理中心", "Admin Center"))
                                                            .text_size(px(TEXT_MD))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(p.text_primary)),
                                                    )
                                                    .child(status_badge(
                                                        dk,
                                                        tr(l, "管理员", "Admin"),
                                                        BadgeTone::Accent,
                                                    )),
                                            )
                                            .child(
                                                text(tr(
                                                    l,
                                                    "管理 Emby 用户、改密、启停与一次性邀请码",
                                                    "Manage Emby users, passwords & one-time invites",
                                                ))
                                                .number_of_lines(1u32)
                                                .text_size(px(TEXT_XS))
                                                .text_color(rgb(p.text_muted)),
                                            ),
                                    ),
                            )
                            .child(kubai_icon(
                                IconName::ChevronRight,
                                18.0,
                                IconTone::Muted,
                                dk,
                            ))
                        },
                    ))
                    .child(
                        view().flex_row().child(profile_stat_card(
                            s,
                            move || s.my_subs_total.get().to_string(),
                            tr(l, "我的订阅", "My Subscriptions"),
                            move || switch_main_tab(s, Tab::Subscriptions),
                        )),
                    )
                    .child(emby_account_card(s))
                    .child(profile_preferences_card(s))
                    .child(
                        surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                            .child(
                                view().pb(px(SP_1)).child(
                                    text(tr(l, "账号信息", "Account Details"))
                                        .text_size(px(TEXT_BASE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary)),
                                ),
                            )
                            .child(profile_info_row(
                                s,
                                tr(l, "Emby 账号", "Emby Account"),
                                move || match s.user.get() {
                                    Some(user) if is_real_emby_user(&user) => user.username,
                                    _ => tr(l, "未绑定（白名单模式）", "Not linked (Allowlist)")
                                        .to_owned(),
                                },
                                move || false,
                            ))
                            .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                            .child(profile_info_row(
                                s,
                                tr(l, "媒体服务器", "Media Server"),
                                move || {
                                    let server = resolved_server_name(s);
                                    if server.is_empty() {
                                        tr(l, "进入媒体库后同步", "Syncs when opening Library")
                                            .to_owned()
                                    } else {
                                        server
                                    }
                                },
                                move || false,
                            ))
                            .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                            .child(profile_info_row(
                                s,
                                tr(l, "授权方式", "Authorization"),
                                move || match s.user.get() {
                                    Some(user) if is_real_emby_user(&user) => {
                                        match user.emby_source.as_str() {
                                            "manual" => tr(l, "Emby 账号验证绑定", "Emby Verified").to_owned(),
                                            "emby_register" => tr(l, "邀请码直连注册", "Invite Registration").to_owned(),
                                            _ => tr(l, "Emby 账号关联", "Emby Account").to_owned(),
                                        }
                                    }
                                    _ => tr(l, "公众号白名单", "WeChat Allowlist").to_owned(),
                                },
                                move || false,
                            ))
                            .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                            .child(profile_info_row(
                                s,
                                tr(l, "登录方式", "Sign-In Method"),
                                move || {
                                    if s.user.get().is_some_and(|u| u.wechat_linked) {
                                        tr(l, "微信一键登录", "WeChat One-Tap").to_owned()
                                    } else {
                                        tr(l, "绑定码登录", "Bind Code").to_owned()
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
                            surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
                                .gap(px(SP_2))
                                .child(
                                    text(tr(l, "未开启微信一键登录", "WeChat One-Tap Not Enabled"))
                                        .text_size(px(TEXT_BASE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary)),
                                )
                                .child(
                                    text(tr(
                                        l,
                                        "退出后选择「绑定微信并登录」，下次打开即可免绑定码直接登录。",
                                        "Sign out and choose Link WeChat to sign in without a bind code next time.",
                                    ))
                                    .text_size(px(TEXT_SM))
                                    .line_height(px(18.0))
                                    .text_color(rgb(p.text_muted)),
                                )
                        },
                    ))
                    .child(
                        action_button(
                            dk,
                            tr(l, "退出登录", "Sign Out"),
                            Some(IconName::LogOut),
                            ButtonVariant::Danger,
                            false,
                            move || open_confirm(s, ConfirmAction::Logout),
                        )
                        .w_full(),
                    )
                    .child(
                        view().items_center().pt(px(SP_1)).child(
                            text(match l {
                                Locale::Zh => format!("Emby 门户 · v{APP_VERSION}"),
                                Locale::En => format!("Emby Portal · v{APP_VERSION}"),
                            })
                            .text_size(px(TEXT_XS))
                            .text_color(rgb(p.text_muted)),
                        ),
                    ),
            ),
        )
}

fn filter_admin_users(users: &[AdminUser], query: &str) -> Vec<AdminUser> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return users.to_vec();
    }
    users
        .iter()
        .filter(|u| {
            u.username.to_lowercase().contains(&q)
                || u.source.to_lowercase().contains(&q)
                || u.openid.to_lowercase().contains(&q)
        })
        .cloned()
        .collect()
}

fn format_admin_time(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.len() >= 16 && trimmed.as_bytes()[4] == b'-' && trimmed.as_bytes()[7] == b'-' {
        let date = &trimmed[0..10];
        let time_part = &trimmed[11..16];
        return format!("{date} {time_part}");
    }
    trimmed.chars().take(16).collect()
}

fn admin_source_label(l: Locale, u: &AdminUser) -> &'static str {
    if !u.portal_linked {
        return tr(l, "仅 Emby 账号", "Emby only");
    }
    match u.source.as_str() {
        "emby_register" => tr(l, "小程序直连注册", "Direct register"),
        "admin_bind" => tr(l, "管理员绑定", "Admin bound"),
        "manual" => tr(l, "手动绑定", "Manual bind"),
        "wizarr" => tr(l, "Wizarr 邀请", "Wizarr"),
        _ => tr(l, "已关联门户", "Portal linked"),
    }
}

fn open_admin_center(s: State) {
    s.admin_users_error.set(String::new());
    s.admin_invites_error.set(String::new());
    s.admin_pw_user_id.set(String::new());
    s.admin_pw_value.set(String::new());
    s.admin_pw_confirm.set(String::new());
    s.admin_pw_error.set(String::new());
    s.admin_bind_user_id.set(String::new());
    s.admin_bind_openid.set(String::new());
    s.admin_bind_error.set(String::new());
    push_subpage(s, Tab::Admin);
    load_admin_users(s, None);
    load_admin_invites(s);
}

fn load_admin_users(s: State, server_override: Option<String>) {
    let token = s.token.get();
    if token.is_empty() || s.admin_users_loading.get() {
        return;
    }
    let srv = server_override.unwrap_or_else(|| s.admin_server.get());
    s.admin_users_loading.set(true);
    s.admin_users_error.set(String::new());
    spawn_app(async move {
        let srv_arg = if srv.trim().is_empty() {
            None
        } else {
            Some(srv.as_str())
        };
        match api::admin_users(&token, None, srv_arg).await {
            Ok(data) => {
                s.admin_server.set(data.server);
                s.admin_servers.set(data.servers);
                s.admin_user_stats.set(data.stats);
                s.admin_users.set(data.items);
                s.admin_users_loading.set(false);
            }
            Err(err) => {
                s.admin_users_loading.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.admin_users_error.set(msg);
                }
            }
        }
    });
}

fn load_admin_invites(s: State) {
    let token = s.token.get();
    if token.is_empty() || s.admin_invites_loading.get() {
        return;
    }
    s.admin_invites_loading.set(true);
    s.admin_invites_error.set(String::new());
    spawn_app(async move {
        match api::admin_invites(&token).await {
            Ok(data) => {
                s.admin_invite_stats.set(data.stats);
                s.admin_invites.set(data.items);
                s.admin_invites_loading.set(false);
            }
            Err(err) => {
                s.admin_invites_loading.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.admin_invites_error.set(msg);
                }
            }
        }
    });
}

fn do_admin_toggle_user(s: State, user: AdminUser) {
    let token = s.token.get();
    if token.is_empty() || !s.admin_action_busy_id.get().is_empty() {
        return;
    }
    let l = loc(s);
    let target_disabled = !user.is_disabled;
    let uid = user.id.clone();
    let uname = user.username.clone();
    let srv = user.server.clone();
    s.admin_action_busy_id.set(uid.clone());
    spawn_app(async move {
        let srv_arg = if srv.is_empty() { None } else { Some(srv.as_str()) };
        match api::admin_user_toggle(&token, &uid, target_disabled, srv_arg).await {
            Ok(_) => {
                s.admin_action_busy_id.set(String::new());
                let msg = if target_disabled {
                    match l {
                        Locale::Zh => format!("已禁用用户 {uname}"),
                        Locale::En => format!("Disabled {uname}"),
                    }
                } else {
                    match l {
                        Locale::Zh => format!("已启用用户 {uname}"),
                        Locale::En => format!("Enabled {uname}"),
                    }
                };
                show_toast(s, ToastTone::Success, msg);
                load_admin_users(s, None);
            }
            Err(err) => {
                s.admin_action_busy_id.set(String::new());
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    show_toast(s, ToastTone::Error, msg);
                }
            }
        }
    });
}

fn do_admin_reset_password(s: State, user: AdminUser) {
    let token = s.token.get();
    if token.is_empty() || !s.admin_action_busy_id.get().is_empty() {
        return;
    }
    let l = loc(s);
    let pw = s.admin_pw_value.get();
    let confirm = s.admin_pw_confirm.get();
    if pw.len() < 6 || pw.len() > 64 {
        s.admin_pw_error.set(
            tr(l, "新密码长度需为 6-64 位", "Password must be 6–64 characters").to_owned(),
        );
        return;
    }
    if pw != confirm {
        s.admin_pw_error.set(
            tr(l, "两次输入的密码不一致", "Passwords do not match").to_owned(),
        );
        return;
    }
    let uid = user.id.clone();
    let uname = user.username.clone();
    let srv = user.server.clone();
    s.admin_pw_error.set(String::new());
    s.admin_action_busy_id.set(uid.clone());
    spawn_app(async move {
        let srv_arg = if srv.is_empty() { None } else { Some(srv.as_str()) };
        match api::admin_user_password(&token, &uid, &pw, srv_arg).await {
            Ok(_) => {
                s.admin_action_busy_id.set(String::new());
                s.admin_pw_user_id.set(String::new());
                s.admin_pw_value.set(String::new());
                s.admin_pw_confirm.set(String::new());
                s.admin_pw_error.set(String::new());
                let msg = match l {
                    Locale::Zh => format!("已重置 {uname} 的密码"),
                    Locale::En => format!("Password reset for {uname}"),
                };
                show_toast(s, ToastTone::Success, msg);
            }
            Err(err) => {
                s.admin_action_busy_id.set(String::new());
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.admin_pw_error.set(msg);
                }
            }
        }
    });
}

fn do_admin_delete_user(s: State) {
    let token = s.token.get();
    let Some(user) = s.admin_pending_delete_user.get() else {
        close_confirm(s);
        return;
    };
    if token.is_empty() || s.confirm_busy.get() {
        return;
    }
    let l = loc(s);
    s.confirm_busy.set(true);
    s.confirm_error.set(String::new());
    spawn_app(async move {
        let srv_arg = if user.server.is_empty() {
            None
        } else {
            Some(user.server.as_str())
        };
        match api::admin_user_delete(&token, &user.id, srv_arg).await {
            Ok(_) => {
                s.admin_pending_delete_user.set(None);
                s.confirm_busy.set(false);
                close_confirm(s);
                let msg = match l {
                    Locale::Zh => format!("已删除用户 {}", user.username),
                    Locale::En => format!("Deleted {}", user.username),
                };
                show_toast(s, ToastTone::Success, msg);
                load_admin_users(s, None);
            }
            Err(err) => {
                s.confirm_busy.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.confirm_error.set(msg);
                }
            }
        }
    });
}

fn do_admin_bind_user(s: State, user: AdminUser, clear: bool) {
    let token = s.token.get();
    if token.is_empty() || !s.admin_action_busy_id.get().is_empty() {
        return;
    }
    let l = loc(s);
    let raw_openid = s.admin_bind_openid.get().trim().to_owned();
    if !clear {
        if raw_openid.is_empty() {
            s.admin_bind_error.set(
                tr(l, "请输入公众号 OpenID", "Please enter WeChat Official Account OpenID")
                    .to_owned(),
            );
            return;
        }
        if raw_openid.len() < 4
            || raw_openid.len() > 128
            || raw_openid.chars().any(char::is_whitespace)
        {
            s.admin_bind_error.set(
                tr(
                    l,
                    "公众号 OpenID 格式无效（需 4-128 位且不含空格）",
                    "Invalid OpenID (4-128 chars, no spaces)",
                )
                .to_owned(),
            );
            return;
        }
        if raw_openid.to_ascii_lowercase().starts_with("mini:") {
            s.admin_bind_error.set(
                tr(
                    l,
                    "请输入公众号 OpenID，不能填写内部 mini: 标识",
                    "Enter an Official Account OpenID, not an internal mini: ID",
                )
                .to_owned(),
            );
            return;
        }
    }
    let uid = user.id.clone();
    let uname = user.username.clone();
    let srv = user.server.clone();
    s.admin_bind_error.set(String::new());
    s.admin_action_busy_id.set(uid.clone());
    spawn_app(async move {
        let srv_arg = if srv.is_empty() { None } else { Some(srv.as_str()) };
        let openid_arg = if clear { "" } else { raw_openid.as_str() };
        match api::admin_user_bind(&token, &uid, openid_arg, clear, srv_arg).await {
            Ok(data) => {
                s.admin_action_busy_id.set(String::new());
                s.admin_bind_user_id.set(String::new());
                s.admin_bind_openid.set(String::new());
                s.admin_bind_error.set(String::new());
                let msg = if clear {
                    match l {
                        Locale::Zh => format!("已清除 {uname} 的 OpenID 绑定"),
                        Locale::En => format!("Cleared OpenID binding for {uname}"),
                    }
                } else if data.migrated_wechat {
                    match l {
                        Locale::Zh => format!("已绑定 {uname} 并迁移小程序微信关联"),
                        Locale::En => format!("Bound {uname} & migrated WeChat link"),
                    }
                } else if data.wechat_linked {
                    match l {
                        Locale::Zh => format!("已绑定 {uname}，且已连通小程序微信"),
                        Locale::En => format!("Bound {uname} (WeChat already linked)"),
                    }
                } else {
                    match l {
                        Locale::Zh => format!("已绑定 {uname}，用户发「绑定」即可连通小程序"),
                        Locale::En => format!("Bound {uname}; user can send Bind in Official Account"),
                    }
                };
                show_toast(s, ToastTone::Success, msg);
                load_admin_users(s, None);
            }
            Err(err) => {
                s.admin_action_busy_id.set(String::new());
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.admin_bind_error.set(msg);
                }
            }
        }
    });
}

fn do_admin_unlink_user(s: State) {
    let token = s.token.get();
    let Some(user) = s.admin_pending_unlink_user.get() else {
        close_confirm(s);
        return;
    };
    if token.is_empty() || s.confirm_busy.get() {
        return;
    }
    let l = loc(s);
    s.confirm_busy.set(true);
    s.confirm_error.set(String::new());
    spawn_app(async move {
        let srv_arg = if user.server.is_empty() {
            None
        } else {
            Some(user.server.as_str())
        };
        match api::admin_user_unlink(&token, &user.id, &user.username, &user.openid, srv_arg).await {
            Ok(_) => {
                s.admin_pending_unlink_user.set(None);
                s.confirm_busy.set(false);
                close_confirm(s);
                let msg = match l {
                    Locale::Zh => format!("已解绑并踢下线 {}", user.username),
                    Locale::En => format!("Unlinked {}", user.username),
                };
                show_toast(s, ToastTone::Success, msg);
                load_admin_users(s, None);
            }
            Err(err) => {
                s.confirm_busy.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    s.confirm_error.set(msg);
                }
            }
        }
    });
}

fn do_admin_create_invites(s: State, count: i64) {
    let token = s.token.get();
    if token.is_empty() || s.admin_invites_busy.get() {
        return;
    }
    let l = loc(s);
    s.admin_invites_busy.set(true);
    spawn_app(async move {
        match api::admin_invites_create(&token, count).await {
            Ok(data) => {
                s.admin_invites_busy.set(false);
                if data.codes.len() == 1 {
                    let code = data.codes[0].clone();
                    let toast = match l {
                        Locale::Zh => format!("已生成并复制邀请码：{code}"),
                        Locale::En => format!("Created & copied: {code}"),
                    };
                    copy_external_link(s, &code, &toast);
                } else {
                    let msg = match l {
                        Locale::Zh => format!("已生成 {} 个一次性邀请码", data.codes.len()),
                        Locale::En => format!("Created {} invite codes", data.codes.len()),
                    };
                    show_toast(s, ToastTone::Success, msg);
                }
                load_admin_invites(s);
            }
            Err(err) => {
                s.admin_invites_busy.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    show_toast(s, ToastTone::Error, msg);
                }
            }
        }
    });
}

fn do_admin_delete_invite(s: State, code: Option<String>, clear_used: bool) {
    let token = s.token.get();
    if token.is_empty() || s.admin_invites_busy.get() {
        return;
    }
    let l = loc(s);
    s.admin_invites_busy.set(true);
    spawn_app(async move {
        match api::admin_invites_delete(&token, code.as_deref(), clear_used).await {
            Ok(_) => {
                s.admin_invites_busy.set(false);
                let msg = if clear_used {
                    tr(l, "已清理全部已使用邀请码", "Cleared used invite codes").to_owned()
                } else {
                    tr(l, "已删除邀请码", "Invite code deleted").to_owned()
                };
                show_toast(s, ToastTone::Success, msg);
                load_admin_invites(s);
            }
            Err(err) => {
                s.admin_invites_busy.set(false);
                let msg = handle_unauthorized(s, err);
                if !msg.is_empty() {
                    show_toast(s, ToastTone::Error, msg);
                }
            }
        }
    });
}

fn admin_stat_chip(dk: bool, value: impl Fn() -> String + 'static, label: &'static str) -> impl IntoElement {
    let p = palette(dk);
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .py(px(SP_2))
        .px(px(SP_2))
        .rounded(px(RAD_MD))
        .border_1()
        .border_color(rgba(p.border_subtle))
        .bg(rgba(p.surface_subtle))
        .child(
            text(value)
                .text_size(px(TEXT_LG))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(p.text_primary)),
        )
        .child(
            text(label)
                .number_of_lines(1u32)
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted)),
        )
}

fn admin_action_pill(
    dk: bool,
    label: impl Into<String>,
    danger: bool,
    accent: bool,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let p = palette(dk);
    let (bg, border, fg) = if danger {
        (p.danger_soft, p.danger_border, p.danger_text)
    } else if accent {
        (p.accent_soft, p.accent_border, p.accent_text)
    } else {
        (p.surface_subtle, p.border_subtle, p.text_primary)
    };
    press_transition(
        view()
            .h(px(32.0))
            .px(px(SP_3))
            .items_center()
            .justify_center()
            .rounded(px(RAD_PILL))
            .border_1()
            .border_color(rgba(border))
            .bg(rgba(bg)),
    )
    .active(|st| st.scale(0.95).opacity(0.84))
    .on_press(on_press)
    .child(
        text(label.into())
            .text_size(px(TEXT_XS))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(fg)),
    )
}

fn admin_user_card(s: State, user: AdminUser) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let uid = user.id.clone();
    let uid_pw = user.id.clone();
    let uid_pw_open = user.id.clone();
    let uid_bind = user.id.clone();
    let uid_bind_open = user.id.clone();
    let uid_bind_btn = user.id.clone();
    let uid_busy = user.id.clone();
    let initial = user
        .username
        .trim()
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().collect::<String>())
        .unwrap_or_else(|| String::from("U"));
    let meta_source = admin_source_label(l, &user);
    let last_active = format_admin_time(&user.last_activity);
    let meta_line = if last_active.is_empty() {
        meta_source.to_owned()
    } else {
        match l {
            Locale::Zh => format!("{meta_source} · 最近活跃 {last_active}"),
            Locale::En => format!("{meta_source} · Active {last_active}"),
        }
    };
    let can_manage = !user.is_admin && !user.is_self;
    let is_disabled = user.is_disabled;
    let show_unlink = can_manage && (user.wechat_linked || user.portal_linked);

    let user_for_toggle = user.clone();
    let user_for_pw = user.clone();
    let user_for_bind = user.clone();
    let user_for_bind_clear = user.clone();
    let user_for_unlink = user.clone();
    let user_for_delete = user.clone();
    let user_openid_display = user.openid.clone();
    let user_openid_prefill = if user.openid.to_ascii_lowercase().starts_with("mini:") {
        String::new()
    } else {
        user.openid.clone()
    };
    let user_portal_linked = user.portal_linked;

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
        .gap(px(SP_3))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(SP_3))
                .child(
                    view()
                        .h(px(40.0))
                        .w(px(40.0))
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .rounded(px(RAD_PILL))
                        .border_1()
                        .border_color(rgba(if user.is_admin {
                            p.accent_border
                        } else if is_disabled {
                            p.danger_border
                        } else {
                            p.border_subtle
                        }))
                        .bg(rgba(if user.is_admin {
                            p.accent_soft
                        } else if is_disabled {
                            p.danger_soft
                        } else {
                            p.surface_subtle
                        }))
                        .child(
                            text(initial)
                                .text_size(px(TEXT_MD))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(if user.is_admin {
                                    p.accent_text
                                } else if is_disabled {
                                    p.danger_text
                                } else {
                                    p.text_primary
                                })),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(4.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap(px(6.0))
                                .child(
                                    text(user.username.clone())
                                        .number_of_lines(1u32)
                                        .text_size(px(TEXT_MD))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary)),
                                )
                                .child(when(
                                    move || user.is_admin,
                                    move || {
                                        status_badge(
                                            dk,
                                            tr(l, "管理员", "Admin"),
                                            BadgeTone::Info,
                                        )
                                    },
                                ))
                                .child(when(
                                    move || user.is_self,
                                    move || {
                                        status_badge(
                                            dk,
                                            tr(l, "当前账号", "You"),
                                            BadgeTone::Neutral,
                                        )
                                    },
                                ))
                                .child(if is_disabled {
                                    status_badge(
                                        dk,
                                        tr(l, "已禁用", "Disabled"),
                                        BadgeTone::Danger,
                                    )
                                } else {
                                    status_badge(
                                        dk,
                                        tr(l, "正常", "Active"),
                                        BadgeTone::Accent,
                                    )
                                })
                                .child(when(
                                    move || user.wechat_linked,
                                    move || {
                                        status_badge(
                                            dk,
                                            tr(l, "微信已绑", "WeChat"),
                                            BadgeTone::Neutral,
                                        )
                                    },
                                )),
                        )
                        .child(
                            text(meta_line)
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_XS))
                                .text_color(rgb(p.text_muted)),
                        )
                        .child(when(
                            {
                                let has_oid = !user_openid_display.trim().is_empty();
                                move || has_oid
                            },
                            move || {
                                text(format!("OpenID: {user_openid_display}"))
                                    .number_of_lines(1u32)
                                    .text_size(px(TEXT_XS))
                                    .text_color(rgb(p.text_muted))
                            },
                        )),
                ),
        )
        .child(when(
            move || !can_manage,
            move || {
                text(tr(
                    l,
                    "管理员与当前账号受安全保护，无法在小程序内禁用、改密或删除。",
                    "Admin & current accounts are protected from remote disable, reset, or deletion.",
                ))
                .text_size(px(TEXT_XS))
                .text_color(rgb(p.text_muted))
            },
        ))
        .child(when(
            move || can_manage,
            move || {
                let u_toggle = user_for_toggle.clone();
                let u_unlink = user_for_unlink.clone();
                let u_delete = user_for_delete.clone();
                let uid_for_btn = uid.clone();
                let uid_bind_for_btn = uid_bind_btn.clone();
                let prefill_for_btn = user_openid_prefill.clone();
                let uid_busy_check = uid_busy.clone();
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(SP_2))
                    .child(admin_action_pill(
                        dk,
                        if is_disabled {
                            tr(l, "启用账号", "Enable")
                        } else {
                            tr(l, "禁用账号", "Disable")
                        },
                        !is_disabled,
                        is_disabled,
                        move || {
                            if s.admin_action_busy_id.get() == uid_busy_check {
                                return;
                            }
                            do_admin_toggle_user(s, u_toggle.clone());
                        },
                    ))
                    .child(admin_action_pill(
                        dk,
                        if user_portal_linked {
                            tr(l, "更换 OpenID", "Rebind OpenID")
                        } else {
                            tr(l, "绑定 OpenID", "Bind OpenID")
                        },
                        false,
                        !user_portal_linked,
                        move || {
                            s.admin_pw_user_id.set(String::new());
                            s.admin_pw_error.set(String::new());
                            if s.admin_bind_user_id.get() == uid_bind_for_btn {
                                s.admin_bind_user_id.set(String::new());
                                s.admin_bind_openid.set(String::new());
                            } else {
                                s.admin_bind_user_id.set(uid_bind_for_btn.clone());
                                s.admin_bind_openid.set(prefill_for_btn.clone());
                            }
                            s.admin_bind_error.set(String::new());
                        },
                    ))
                    .child(admin_action_pill(
                        dk,
                        tr(l, "重置密码", "Reset Password"),
                        false,
                        false,
                        move || {
                            s.admin_bind_user_id.set(String::new());
                            s.admin_bind_error.set(String::new());
                            if s.admin_pw_user_id.get() == uid_for_btn {
                                s.admin_pw_user_id.set(String::new());
                            } else {
                                s.admin_pw_user_id.set(uid_for_btn.clone());
                            }
                            s.admin_pw_value.set(String::new());
                            s.admin_pw_confirm.set(String::new());
                            s.admin_pw_error.set(String::new());
                        },
                    ))
                    .child(when(
                        move || show_unlink,
                        move || {
                            let u_un = u_unlink.clone();
                            admin_action_pill(
                                dk,
                                tr(l, "解绑踢下线", "Kick & Unlink"),
                                false,
                                false,
                                move || {
                                    s.admin_pending_unlink_user.set(Some(u_un.clone()));
                                    open_confirm(s, ConfirmAction::AdminUnlinkUser);
                                },
                            )
                        },
                    ))
                    .child(admin_action_pill(
                        dk,
                        tr(l, "删除账号", "Delete"),
                        true,
                        false,
                        move || {
                            s.admin_pending_delete_user.set(Some(u_delete.clone()));
                            open_confirm(s, ConfirmAction::AdminDeleteUser);
                        },
                    ))
            },
        ))
        .child(when(
            move || can_manage && s.admin_pw_user_id.get() == uid_pw_open,
            move || {
                let u_pw = user_for_pw.clone();
                let uid_pw_busy = uid_pw.clone();
                enter_rise(view().gap(px(SP_2)).pt(px(SP_1)), DUR_MD)
                    .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(s.admin_pw_value)
                                .on_change(move |val: &str| {
                                    s.admin_pw_value.set(val.to_owned());
                                })
                                .masked(true)
                                .placeholder(tr(l, "输入新密码（至少 6 位）", "New password (min 6 chars)"))
                                .max_length(64u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_SM))
                                .w_full()
                                .h(px(40.0))
                                .px(px(SP_3)),
                        ),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(s.admin_pw_confirm)
                                .on_change(move |val: &str| {
                                    s.admin_pw_confirm.set(val.to_owned());
                                })
                                .masked(true)
                                .placeholder(tr(l, "再次输入新密码确认", "Confirm new password"))
                                .max_length(64u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_SM))
                                .w_full()
                                .h(px(40.0))
                                .px(px(SP_3)),
                        ),
                    )
                    .child(when(
                        move || !s.admin_pw_error.get().is_empty(),
                        move || {
                            text(move || s.admin_pw_error.get())
                                .text_size(px(TEXT_XS))
                                .text_color(rgb(p.danger_text))
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(px(SP_2))
                            .child(admin_action_pill(
                                dk,
                                tr(l, "取消", "Cancel"),
                                false,
                                false,
                                move || {
                                    s.admin_pw_user_id.set(String::new());
                                    s.admin_pw_value.set(String::new());
                                    s.admin_pw_confirm.set(String::new());
                                    s.admin_pw_error.set(String::new());
                                },
                            ))
                            .child(admin_action_pill(
                                dk,
                                if s.admin_action_busy_id.get() == uid_pw_busy {
                                    tr(l, "保存中…", "Saving…")
                                } else {
                                    tr(l, "确认改密", "Save Password")
                                },
                                false,
                                true,
                                move || do_admin_reset_password(s, u_pw.clone()),
                            )),
                    )
            },
        ))
        .child(when(
            move || can_manage && s.admin_bind_user_id.get() == uid_bind_open,
            move || {
                let u_bind = user_for_bind.clone();
                let u_clear = user_for_bind_clear.clone();
                let uid_bind_busy = uid_bind.clone();
                let has_portal_bind = user_portal_linked;
                enter_rise(view().gap(px(SP_2)).pt(px(SP_1)), DUR_MD)
                    .child(view().h(px(1.0)).w_full().bg(rgba(p.divider)))
                    .child(
                        text(tr(
                            l,
                            "填入公众号 OpenID 即可直接关联该 Emby 账号；若已关联小程序微信则立刻生效，否则用户在公众号发「绑定」即可连通。",
                            "Enter the user's Official Account OpenID. Takes effect immediately if WeChat is already linked; otherwise the user sends Bind once.",
                        ))
                        .text_size(px(TEXT_XS))
                        .text_color(rgb(p.text_muted)),
                    )
                    .child(
                        glass_input_surface(
                            dk,
                            input()
                                .value(s.admin_bind_openid)
                                .on_change(move |val: &str| {
                                    s.admin_bind_openid.set(val.to_owned());
                                })
                                .placeholder(tr(l, "输入公众号 OpenID（如 oABC...）", "Official Account OpenID"))
                                .max_length(128u32)
                                .placeholder_color(rgb(p.text_muted))
                                .caret_color(rgb(p.accent))
                                .text_color(rgb(p.text_primary))
                                .text_size(px(TEXT_SM))
                                .w_full()
                                .h(px(40.0))
                                .px(px(SP_3)),
                        ),
                    )
                    .child(when(
                        move || !s.admin_bind_error.get().is_empty(),
                        move || {
                            text(move || s.admin_bind_error.get())
                                .text_size(px(TEXT_XS))
                                .text_color(rgb(p.danger_text))
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(px(SP_2))
                            .child(admin_action_pill(
                                dk,
                                tr(l, "取消", "Cancel"),
                                false,
                                false,
                                move || {
                                    s.admin_bind_user_id.set(String::new());
                                    s.admin_bind_openid.set(String::new());
                                    s.admin_bind_error.set(String::new());
                                },
                            ))
                            .child(when(
                                move || has_portal_bind,
                                move || {
                                    let uc = u_clear.clone();
                                    admin_action_pill(
                                        dk,
                                        tr(l, "清除绑定", "Unbind OpenID"),
                                        true,
                                        false,
                                        move || do_admin_bind_user(s, uc.clone(), true),
                                    )
                                },
                            ))
                            .child(admin_action_pill(
                                dk,
                                if s.admin_action_busy_id.get() == uid_bind_busy {
                                    tr(l, "保存中…", "Saving…")
                                } else {
                                    tr(l, "确认绑定", "Save Bind")
                                },
                                false,
                                true,
                                move || do_admin_bind_user(s, u_bind.clone(), false),
                            )),
                    )
            },
        ))
}

fn admin_invite_card(s: State, inv: AdminInvite) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);
    let is_unused = inv.status == "unused";
    let code_copy = inv.code.clone();
    let code_del = inv.code.clone();
    let subtitle = if is_unused {
        tr(l, "限用 1 次 · 注册后自动失效", "One-time use · Expires on redeem").to_owned()
    } else if !inv.used_by.is_empty() {
        match l {
            Locale::Zh => format!("已由 {} 注册使用", inv.used_by),
            Locale::En => format!("Redeemed by {}", inv.used_by),
        }
    } else {
        tr(l, "已使用", "Redeemed").to_owned()
    };

    surface_card(dk, SurfaceKind::Glass, RAD_XL, SP_4)
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(SP_3))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(4.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(SP_2))
                        .child(
                            text(inv.code.clone())
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_MD))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(if is_unused {
                                    p.text_primary
                                } else {
                                    p.text_muted
                                })),
                        )
                        .child(if is_unused {
                            status_badge(dk, tr(l, "可用", "Unused"), BadgeTone::Accent)
                        } else {
                            status_badge(dk, tr(l, "已用", "Used"), BadgeTone::Neutral)
                        }),
                )
                .child(
                    text(subtitle)
                        .number_of_lines(1u32)
                        .text_size(px(TEXT_XS))
                        .text_color(rgb(p.text_muted)),
                ),
        )
        .child(when(
            move || is_unused,
            move || {
                let cc = code_copy.clone();
                let cd = code_del.clone();
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_2))
                    .flex_shrink_0()
                    .child(
                        press_transition(
                            view()
                                .h(px(32.0))
                                .px(px(SP_3))
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .rounded(px(RAD_PILL))
                                .border_1()
                                .border_color(rgba(p.accent_border))
                                .bg(rgba(p.accent_soft)),
                        )
                        .active(|st| st.scale(0.95).opacity(0.84))
                        .on_press(move || {
                            let toast = match l {
                                Locale::Zh => format!("已复制邀请码：{cc}"),
                                Locale::En => format!("Copied invite code: {cc}"),
                            };
                            copy_external_link(s, &cc, &toast);
                        })
                        .child(kubai_icon(IconName::Copy, 14.0, IconTone::Accent, dk))
                        .child(
                            text(tr(l, "复制", "Copy"))
                                .text_size(px(TEXT_XS))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.accent_text)),
                        ),
                    )
                    .child(admin_action_pill(
                        dk,
                        tr(l, "删除", "Delete"),
                        true,
                        false,
                        move || do_admin_delete_invite(s, Some(cd.clone()), false),
                    ))
            },
        ))
}

fn admin_screen(s: State) -> impl IntoElement {
    let dk = is_dark(s);
    let p = palette(dk);
    let l = loc(s);

    enter_rise(view().flex_1().bg(rgb(p.bg_canvas)), DUR_MD)
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(SP_3))
                .px(px(PAGE_X))
                .pt(px(SP_4))
                .pb(px(SP_3))
                .child(header_kubai_button(s, IconName::ChevronLeft, move || {
                    pop_subpage(s)
                }))
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(2.0))
                        .child(
                            text(tr(l, "管理中心", "Admin Center"))
                                .number_of_lines(1u32)
                                .text_size(px(TEXT_XL))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(p.text_primary)),
                        )
                        .child(
                            text(move || {
                                let srv = s.admin_server.get();
                                if srv.is_empty() {
                                    tr(l, "用户管理与一次性邀请码", "Users & one-time invites").to_owned()
                                } else {
                                    match l {
                                        Locale::Zh => format!("服务器：{srv}"),
                                        Locale::En => format!("Server: {srv}"),
                                    }
                                }
                            })
                            .number_of_lines(1u32)
                            .text_size(px(TEXT_XS))
                            .text_color(rgb(p.text_muted)),
                        ),
                )
                .child(header_kubai_button(s, IconName::Refresh, move || {
                    if s.admin_tab.get() == "invites" {
                        load_admin_invites(s);
                    } else {
                        load_admin_users(s, None);
                    }
                })),
        )
        .child(
            view()
                .px(px(PAGE_X))
                .pb(px(SP_3))
                .child(
                    view()
                        .flex_row()
                        .p(px(4.0))
                        .rounded(px(RAD_PILL))
                        .border_1()
                        .border_color(rgba(p.border_subtle))
                        .bg(rgba(p.surface_subtle))
                        .child(
                            press_transition(
                                view()
                                    .flex_1()
                                    .h(px(36.0))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(RAD_PILL))
                                    .border_1()
                                    .border_color(move || {
                                        if s.admin_tab.get() == "users" {
                                            rgba(p.accent_border)
                                        } else {
                                            rgba(0x00000000)
                                        }
                                    })
                                    .bg(move || {
                                        if s.admin_tab.get() == "users" {
                                            rgba(p.accent_soft)
                                        } else {
                                            rgba(0x00000000)
                                        }
                                    }),
                            )
                            .on_press(move || {
                                s.admin_tab.set(String::from("users"));
                                if s.admin_users.get().is_empty() {
                                    load_admin_users(s, None);
                                }
                            })
                            .child(
                                text(move || {
                                    let total = s.admin_user_stats.get().total;
                                    match l {
                                        Locale::Zh => {
                                            if total > 0 {
                                                format!("用户管理 ({total})")
                                            } else {
                                                String::from("用户管理")
                                            }
                                        }
                                        Locale::En => {
                                            if total > 0 {
                                                format!("Users ({total})")
                                            } else {
                                                String::from("Users")
                                            }
                                        }
                                    }
                                })
                                .text_size(px(TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    if s.admin_tab.get() == "users" {
                                        rgb(p.accent_text)
                                    } else {
                                        rgb(p.text_muted)
                                    }
                                }),
                            ),
                        )
                        .child(
                            press_transition(
                                view()
                                    .flex_1()
                                    .h(px(36.0))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(RAD_PILL))
                                    .border_1()
                                    .border_color(move || {
                                        if s.admin_tab.get() == "invites" {
                                            rgba(p.accent_border)
                                        } else {
                                            rgba(0x00000000)
                                        }
                                    })
                                    .bg(move || {
                                        if s.admin_tab.get() == "invites" {
                                            rgba(p.accent_soft)
                                        } else {
                                            rgba(0x00000000)
                                        }
                                    }),
                            )
                            .on_press(move || {
                                s.admin_tab.set(String::from("invites"));
                                load_admin_invites(s);
                            })
                            .child(
                                text(move || {
                                    let unused = s.admin_invite_stats.get().unused;
                                    match l {
                                        Locale::Zh => {
                                            if unused > 0 {
                                                format!("邀请码 ({unused} 可用)")
                                            } else {
                                                String::from("邀请码")
                                            }
                                        }
                                        Locale::En => {
                                            if unused > 0 {
                                                format!("Invites ({unused})")
                                            } else {
                                                String::from("Invites")
                                            }
                                        }
                                    }
                                })
                                .text_size(px(TEXT_SM))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    if s.admin_tab.get() == "invites" {
                                        rgb(p.accent_text)
                                    } else {
                                        rgb(p.text_muted)
                                    }
                                }),
                            ),
                        ),
                ),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(PAGE_X))
                    .pb(px(DOCK_CLEARANCE))
                    .gap(px(SP_3))
                    .child(when(
                        move || s.admin_tab.get() == "users",
                        move || {
                            view()
                                .gap(px(SP_3))
                                .child(error_banner(s, s.admin_users_error, move || {
                                    load_admin_users(s, None)
                                }))
                                .child(when(
                                    move || s.admin_servers.get().len() > 1,
                                    move || {
                                        view().flex_row().flex_wrap().gap(px(SP_2)).child(each(
                                            move || s.admin_servers.get(),
                                            |srv| srv.clone(),
                                            move |srv, _| {
                                                let srv_name = srv.get();
                                                let srv_active = srv_name.clone();
                                                let srv_press = srv_name.clone();
                                                press_transition(
                                                    view()
                                                        .h(px(30.0))
                                                        .px(px(SP_3))
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(px(RAD_PILL))
                                                        .border_1()
                                                        .border_color(move || {
                                                            if s.admin_server.get() == srv_active {
                                                                rgba(p.accent_border)
                                                            } else {
                                                                rgba(p.border_subtle)
                                                            }
                                                        })
                                                        .bg(move || {
                                                            if s.admin_server.get() == srv_name {
                                                                rgba(p.accent_soft)
                                                            } else {
                                                                rgba(p.surface_subtle)
                                                            }
                                                        }),
                                                )
                                                .on_press(move || {
                                                    load_admin_users(s, Some(srv_press.clone()));
                                                })
                                                .child(
                                                    text(srv.get())
                                                        .text_size(px(TEXT_XS))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.text_primary)),
                                                )
                                            },
                                        ))
                                    },
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .gap(px(SP_2))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_user_stats.get().total.to_string(),
                                            tr(l, "总用户", "Total"),
                                        ))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_user_stats.get().active.to_string(),
                                            tr(l, "正常", "Active"),
                                        ))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_user_stats.get().disabled.to_string(),
                                            tr(l, "已禁用", "Disabled"),
                                        ))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_user_stats.get().linked.to_string(),
                                            tr(l, "已绑门户", "Linked"),
                                        )),
                                )
                                .child(
                                    glass_input_surface(
                                        dk,
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(SP_2))
                                            .px(px(SP_3))
                                            .h(px(42.0))
                                            .child(kubai_icon(
                                                IconName::Search,
                                                16.0,
                                                IconTone::Muted,
                                                dk,
                                            ))
                                            .child(
                                                input()
                                                    .value(s.admin_query)
                                                    .on_change(move |val: &str| {
                                                        s.admin_query.set(val.to_owned());
                                                    })
                                                    .placeholder(tr(
                                                        l,
                                                        "搜索用户名或来源…",
                                                        "Filter by username or source…",
                                                    ))
                                                    .placeholder_color(rgb(p.text_muted))
                                                    .caret_color(rgb(p.accent))
                                                    .text_color(rgb(p.text_primary))
                                                    .text_size(px(TEXT_SM))
                                                    .flex_1()
                                                    .h(px(40.0)),
                                            )
                                            .child(when(
                                                move || !s.admin_query.get().is_empty(),
                                                move || {
                                                    press_transition(view().p(px(4.0)))
                                                        .on_press(move || {
                                                            s.admin_query.set(String::new());
                                                        })
                                                        .child(kubai_icon(
                                                            IconName::Close,
                                                            16.0,
                                                            IconTone::Muted,
                                                            dk,
                                                        ))
                                                },
                                            )),
                                    ),
                                )
                                .child(when(
                                    move || {
                                        s.admin_users_loading.get() && s.admin_users.get().is_empty()
                                    },
                                    move || {
                                        view().items_center().py(px(SP_8)).child(
                                            text(tr(l, "正在加载 Emby 用户列表…", "Loading Emby users…"))
                                                .text_size(px(TEXT_SM))
                                                .text_color(rgb(p.text_muted)),
                                        )
                                    },
                                ))
                                .child(each(
                                    move || filter_admin_users(&s.admin_users.get(), &s.admin_query.get()),
                                    |u| format!("{}:{}:{}:{}:{}:{}", u.id, u.is_disabled, u.wechat_linked, u.portal_linked, u.openid, u.source),
                                    move |u, _| admin_user_card(s, u.get()),
                                ))
                                .child(when(
                                    move || {
                                        !s.admin_users_loading.get()
                                            && s.admin_users_error.get().is_empty()
                                            && filter_admin_users(
                                                &s.admin_users.get(),
                                                &s.admin_query.get(),
                                            )
                                            .is_empty()
                                    },
                                    move || {
                                        view().items_center().py(px(SP_8)).child(
                                            text(tr(l, "未找到匹配的用户", "No matching users"))
                                                .text_size(px(TEXT_SM))
                                                .text_color(rgb(p.text_muted)),
                                        )
                                    },
                                ))
                        },
                    ))
                    .child(when(
                        move || s.admin_tab.get() == "invites",
                        move || {
                            view()
                                .gap(px(SP_3))
                                .child(error_banner(s, s.admin_invites_error, move || {
                                    load_admin_invites(s)
                                }))
                                .child(
                                    view()
                                        .flex_row()
                                        .gap(px(SP_2))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_invite_stats.get().total.to_string(),
                                            tr(l, "总计", "Total"),
                                        ))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_invite_stats.get().unused.to_string(),
                                            tr(l, "可用", "Unused"),
                                        ))
                                        .child(admin_stat_chip(
                                            dk,
                                            move || s.admin_invite_stats.get().used.to_string(),
                                            tr(l, "已使用", "Used"),
                                        )),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(SP_2))
                                        .child(
                                            press_transition(
                                                view()
                                                    .flex_1()
                                                    .h(px(40.0))
                                                    .px(px(SP_3))
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(px(RAD_PILL))
                                                    .border_1()
                                                    .border_color(rgba(p.accent_border))
                                                    .bg_linear_to_b()
                                                    .gradient_from(rgba(p.accent_grad_from))
                                                    .gradient_to(rgba(p.accent_grad_to)),
                                            )
                                            .active(|st| st.scale(0.96).opacity(0.88))
                                            .on_press(move || do_admin_create_invites(s, 1))
                                            .child(
                                                text(tr(l, "生成 1 个邀请码", "Create 1 Invite"))
                                                    .number_of_lines(1u32)
                                                    .text_size(px(TEXT_SM))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(p.text_on_accent)),
                                            ),
                                        )
                                        .child(
                                            press_transition(
                                                view()
                                                    .flex_1()
                                                    .h(px(40.0))
                                                    .px(px(SP_3))
                                                    .items_center()
                                                    .justify_center()
                                                    .rounded(px(RAD_PILL))
                                                    .border_1()
                                                    .border_color(rgba(p.accent_border))
                                                    .bg(rgba(p.accent_soft)),
                                            )
                                            .active(|st| st.scale(0.96).opacity(0.86))
                                            .on_press(move || do_admin_create_invites(s, 5))
                                            .child(
                                                text(tr(l, "批量生成 5 个", "Create 5"))
                                                    .number_of_lines(1u32)
                                                    .text_size(px(TEXT_SM))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(p.accent_text)),
                                            ),
                                        )
                                        .child(when(
                                            move || s.admin_invite_stats.get().used > 0,
                                            move || {
                                                press_transition(
                                                    view()
                                                        .h(px(40.0))
                                                        .px(px(SP_3))
                                                        .flex_shrink_0()
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(px(RAD_PILL))
                                                        .border_1()
                                                        .border_color(rgba(p.border_subtle))
                                                        .bg(rgba(p.surface_subtle)),
                                                )
                                                .active(|st| st.scale(0.96).opacity(0.86))
                                                .on_press(move || do_admin_delete_invite(s, None, true))
                                                .child(
                                                    text(tr(l, "清理已用", "Clear Used"))
                                                        .number_of_lines(1u32)
                                                        .text_size(px(TEXT_SM))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(p.text_primary)),
                                                )
                                            },
                                        )),
                                )
                                .child(when(
                                    move || {
                                        s.admin_invites_loading.get()
                                            && s.admin_invites.get().is_empty()
                                    },
                                    move || {
                                        view().items_center().py(px(SP_8)).child(
                                            text(tr(l, "正在加载邀请码…", "Loading invite codes…"))
                                                .text_size(px(TEXT_SM))
                                                .text_color(rgb(p.text_muted)),
                                        )
                                    },
                                ))
                                .child(each(
                                    move || s.admin_invites.get(),
                                    |inv| format!("{}:{}", inv.code, inv.status),
                                    move |inv, _| admin_invite_card(s, inv.get()),
                                ))
                                .child(when(
                                    move || {
                                        !s.admin_invites_loading.get()
                                            && s.admin_invites_error.get().is_empty()
                                            && s.admin_invites.get().is_empty()
                                    },
                                    move || {
                                        view().items_center().py(px(SP_8)).child(
                                            text(tr(
                                                l,
                                                "暂无一次性邀请码，点击上方按钮即可生成",
                                                "No invite codes yet. Tap above to generate one.",
                                            ))
                                            .text_size(px(TEXT_SM))
                                            .text_color(rgb(p.text_muted)),
                                        )
                                    },
                                ))
                        },
                    )),
            ),
        )
}

#[cfg(test)]
mod calendar_tests {
    use super::*;

    #[test]
    fn filter_admin_users_and_format_time() {
        let users = vec![
            AdminUser {
                id: String::from("u1"),
                username: String::from("AdminOwner"),
                is_admin: true,
                source: String::from("manual"),
                ..AdminUser::default()
            },
            AdminUser {
                id: String::from("u2"),
                username: String::from("alice_mp"),
                source: String::from("emby_register"),
                ..AdminUser::default()
            },
        ];
        assert_eq!(filter_admin_users(&users, "").len(), 2);
        let filtered = filter_admin_users(&users, "ALICE");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "u2");
        assert_eq!(filter_admin_users(&users, "emby_register").len(), 1);
        assert_eq!(
            format_admin_time("2026-04-17T08:15:30.0000000Z"),
            "2026-04-17 08:15"
        );
        assert_eq!(format_admin_time(""), "");
    }

    #[test]
    fn user_emby_binding_deserializes_with_safe_defaults() {
        let legacy: User =
            serde_json::from_str(r#"{"username":"已授权用户","server":""}"#).expect("legacy user");
        assert!(!is_real_emby_user(&legacy));
        assert!(!legacy.emby_bound);
        assert!(!legacy.can_unbind_emby);
        assert!(legacy.avatar.is_none());
        assert!(legacy.emby_servers.is_empty());

        let bound: User = serde_json::from_str(
            r#"{
                "username":"AberReal",
                "server":"HomeEmby",
                "emby_bound":true,
                "emby_source":"manual",
                "can_unbind_emby":true,
                "avatar":"/api/v1/plugin/WechatSubscribe/portal/image?u=abc&s=def",
                "emby_servers":["HomeEmby","BackupEmby"]
            }"#,
        )
        .expect("bound user");
        assert!(is_real_emby_user(&bound));
        assert!(bound.can_unbind_emby);
        assert_eq!(bound.emby_source, "manual");
        assert_eq!(bound.emby_servers, vec!["HomeEmby", "BackupEmby"]);
        assert!(api::image_url(bound.avatar.as_deref())
            .expect("avatar url")
            .ends_with("/portal/image?u=abc&s=def"));
    }

    #[test]
    fn direct_emby_register_form_validation_enforces_invite_username_and_password() {
        assert!(validate_emby_register_form(Locale::Zh, "ab", "alice", "secret1", "secret1").is_err());
        assert!(validate_emby_register_form(Locale::Zh, "INVITE1234", "a", "secret1", "secret1").is_err());
        assert!(validate_emby_register_form(Locale::Zh, "INVITE1234", "bad name", "secret1", "secret1").is_err());
        assert!(validate_emby_register_form(Locale::Zh, "INVITE1234", "alice", "12345", "12345").is_err());
        assert!(validate_emby_register_form(Locale::Zh, "INVITE1234", "alice", "secret1", "secret2").is_err());
        let (code, user) = validate_emby_register_form(
            Locale::Zh,
            "  mp7k9x2q4n ",
            " alice_01 ",
            "secret123",
            "secret123",
        )
        .expect("valid credentials");
        assert_eq!(code, "MP7K9X2Q4N");
        assert_eq!(user, "alice_01");
    }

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

        // Jan 1, 2027 is Friday -> leading 4 cells must show Dec 28, 29, 30, 31 (with cached adjacent items when present)
        let dec28_day = CalendarDay {
            weekday: 1,
            label: String::from("周一"),
            short_label: String::from("一"),
            date: String::from("2026-12-28"),
            short_date: String::from("12-28"),
            day_num: 28,
            is_today: false,
            items: vec![Candidate {
                title: String::from("信号"),
                year: String::from("2026"),
                media_type: String::from("电视剧"),
                ..Candidate::default()
            }],
        };
        let cache = vec![(String::from("2026-12"), vec![dec28_day.clone()])];
        let weeks = build_month_weeks_with_adjacent(month_days, first_wd, &month, &cache);
        assert_eq!(weeks.len(), 5);
        assert_eq!(weeks[0].len(), 7);
        assert_eq!(
            weeks[0][0],
            CalendarGridCell::Adjacent {
                month: String::from("2026-12"),
                date: String::from("2026-12-28"),
                day_num: 28,
                day: Some(dec28_day),
            }
        );
        assert_eq!(
            weeks[0][3],
            CalendarGridCell::Adjacent {
                month: String::from("2026-12"),
                date: String::from("2026-12-31"),
                day_num: 31,
                day: None,
            }
        );
        assert!(matches!(weeks[0][4], CalendarGridCell::Current(ref d) if d.day_num == 1));
    }

    #[test]
    fn recent_calendar_filter_keeps_long_running_subscribed_and_current_airing_shows() {
        let items = vec![
            Candidate {
                title: String::from("Running Man"),
                year: String::from("2010"),
                release_date: String::from("2027-01-03"),
                subscribed: true,
                ..Candidate::default()
            },
            Candidate {
                title: String::from("凡人修仙传"),
                year: String::from("2020"),
                release_date: String::from("2027-01-02"),
                ..Candidate::default()
            },
            Candidate {
                title: String::from("假面骑士"),
                year: String::from("1971"),
                release_date: String::from("1971-04-03"),
                ..Candidate::default()
            },
        ];
        let filtered = filter_recent_calendar_items(items, 2027);
        let titles: Vec<&str> = filtered.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, vec!["Running Man", "凡人修仙传"]);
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

        // Starting from 2027-01 stitches BOTH backward (Dec 2026) and forward (Feb 2027) across the year boundary!
        let cols = build_timeline_columns("2027-01", jan, &cache);
        assert_eq!(cols.first().unwrap().date, "2026-12-01");
        assert_eq!(cols.last().unwrap().date, "2027-02-28");
        assert_eq!(cols.len(), 31 + 31 + 28);
        // Today (2027-01-15) sits at index 31 + 14 = 45; centered on a 390px viewport:
        let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
        let today_x = timeline_x_for_date_centered(&cols, "2027-01-15", false, 390.0).expect("today x");
        assert_eq!(
            today_x,
            PAGE_X + 45.0 * step + TIMELINE_COLUMN_WIDTH * 0.5 - 195.0
        );
        assert_eq!(timeline_centered_col_index(today_x, 390.0, false), 45);

        // Gap at 2027-03 stops forward stitching cleanly at 2027-02.
        let cross_year = build_timeline_columns("2026-12", dec, &cache);
        assert_eq!(cross_year.first().unwrap().date, "2026-12-01");
        assert_eq!(cross_year.last().unwrap().date, "2027-02-28");
        assert_eq!(cross_year.len(), 31 + 31 + 28);
    }

    #[test]
    fn filter_calendar_days_my_subs_preserves_days_and_keeps_only_user_subscriptions() {
        let mine = Candidate {
            title: String::from("凡人修仙传"),
            year: String::from("2020"),
            media_type: String::from("电视剧"),
            media_source: String::from("themoviedb"),
            media_id: String::from("106449"),
            number_of_seasons: Some(1),
            poster: None,
            backdrop: None,
            overview: String::new(),
            vote: Some(8.8),
            release_date: String::from("2027-01-02"),
            episode_label: String::from("S1E207"),
            subscribed: true,
            my_subscribed: true,
        };
        let site_only = Candidate {
            title: String::from("物理魔法使"),
            media_id: String::from("200001"),
            episode_label: String::new(),
            subscribed: true,
            my_subscribed: false,
            ..mine.clone()
        };
        let unsubscribed = Candidate {
            title: String::from("路人番剧"),
            media_id: String::from("300001"),
            episode_label: String::new(),
            subscribed: false,
            my_subscribed: false,
            ..mine.clone()
        };
        let days = vec![
            CalendarDay {
                weekday: 6,
                label: String::from("周六"),
                short_label: String::from("六"),
                date: String::from("2027-01-02"),
                short_date: String::from("01-02"),
                day_num: 2,
                is_today: true,
                items: vec![mine.clone(), site_only.clone(), unsubscribed.clone()],
            },
            CalendarDay {
                weekday: 7,
                label: String::from("周日"),
                short_label: String::from("日"),
                date: String::from("2027-01-03"),
                short_date: String::from("01-03"),
                day_num: 3,
                is_today: false,
                items: vec![site_only, unsubscribed],
            },
        ];

        // Off: preserves all items untouched
        let all = filter_calendar_days_with(days.clone(), false, |it| it.my_subscribed);
        assert_eq!(all[0].items.len(), 3);
        assert_eq!(all[1].items.len(), 2);

        // On: keeps all calendar days intact, retains only my_subscribed items
        let filtered = filter_calendar_days_with(days, true, |it| it.my_subscribed);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].items.len(), 1);
        assert_eq!(filtered[0].items[0].title, "凡人修仙传");
        assert!(filtered[1].items.is_empty());
    }
    #[test]
    fn effective_tmdb_id_accepts_both_tmdb_and_themoviedb_sources() {
        let mut info = ResolvedDetail {
            media_source: String::from("themoviedb"),
            media_id: String::from("106449"),
            ..Default::default()
        };
        assert_eq!(effective_tmdb_id(&info), Some(106449));
        info.media_source = String::from("tmdb");
        assert_eq!(effective_tmdb_id(&info), Some(106449));
        info.media_source = String::from("douban");
        assert_eq!(effective_tmdb_id(&info), None);
    }
    #[test]
    fn design_tokens_enforce_4px_grid_and_concentric_radii() {
        for sp in [
            SP_1,
            SP_2,
            SP_3,
            SP_4,
            SP_5,
            SP_6,
            SP_8,
            SP_10,
            SP_11,
            SP_12,
            PAGE_X,
            DOCK_CLEARANCE,
        ] {
            assert_eq!((sp as i32) % 4, 0, "spacing {sp} must sit on 4px grid");
        }
        assert_eq!(inner_radius(RAD_3XL, SP_4), RAD_MD);
        assert_eq!(inner_radius(RAD_XL, SP_3), RAD_SM);
        assert_eq!(inner_radius(RAD_LG, SP_1), RAD_MD);
        assert_eq!(inner_radius(RAD_MD, SP_1), RAD_SM);
        assert_eq!(inner_radius(RAD_PILL, SP_2), RAD_PILL);
        assert_eq!(inner_radius(RAD_SM, SP_3), RAD_XS);
    }

    #[test]
    fn i18n_formats_bilingual_dates_and_labels() {
        assert_eq!(Locale::from_str("zh"), Locale::Zh);
        assert_eq!(Locale::from_str("en-US"), Locale::En);
        assert_eq!(tr(Locale::Zh, "首页", "Home"), "首页");
        assert_eq!(tr(Locale::En, "首页", "Home"), "Home");
        assert_eq!(i18n::format_month_label(Locale::Zh, 2026, 4), "2026年4月");
        assert_eq!(i18n::format_month_label(Locale::En, 2026, 4), "Apr 2026");
        assert_eq!(format_short_month_day(Locale::Zh, 4, 17), "4月17日");
        assert_eq!(format_short_month_day(Locale::En, 4, 17), "Apr 17");
        assert_eq!(weekday_short(Locale::Zh, 1), "一");
        assert_eq!(weekday_short(Locale::En, 1), "Mon");
        assert_eq!(i18n::localize_media_type(Locale::En, "电视剧"), "Series");
        assert_eq!(i18n::localize_media_type(Locale::Zh, "movie"), "电影");
        assert_eq!(localize_sub_state(Locale::En, "R"), "Active");
        assert_eq!(localize_category_title(Locale::En, "showing"), "Now Playing");
    }

    #[test]
    fn kubai_icon_assets_exist_on_disk() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // Every (IconName, filled, IconTone) combination used across lib.rs & ui.rs
        let used: &[(IconName, bool, IconTone)] = &[
            (IconName::Home, false, IconTone::Muted),
            (IconName::Home, true, IconTone::Accent),
            (IconName::Bookmark, false, IconTone::Muted),
            (IconName::Bookmark, true, IconTone::Accent),
            (IconName::Film, false, IconTone::Muted),
            (IconName::Film, true, IconTone::Accent),
            (IconName::User, false, IconTone::Muted),
            (IconName::User, true, IconTone::Accent),
            (IconName::Search, false, IconTone::Primary),
            (IconName::Search, false, IconTone::Muted),
            (IconName::Search, false, IconTone::Accent),
            (IconName::Search, false, IconTone::OnSolid),
            (IconName::Refresh, false, IconTone::Primary),
            (IconName::Refresh, false, IconTone::OnSolid),
            (IconName::ChevronLeft, false, IconTone::Primary),
            (IconName::ChevronLeft, false, IconTone::OnSolid),
            (IconName::ChevronRight, false, IconTone::Primary),
            (IconName::ChevronRight, false, IconTone::Muted),
            (IconName::ChevronRight, false, IconTone::OnSolid),
            (IconName::ChevronUp, false, IconTone::Accent),
            (IconName::ChevronUp, false, IconTone::OnSolid),
            (IconName::ChevronDown, false, IconTone::Muted),
            (IconName::ChevronDown, false, IconTone::OnSolid),
            (IconName::ArrowRight, false, IconTone::Accent),
            (IconName::ArrowUpRight, false, IconTone::Accent),
            (IconName::ArrowUpRight, false, IconTone::Warning),
            (IconName::Close, false, IconTone::Muted),
            (IconName::LayoutGrid, false, IconTone::Accent),
            (IconName::LayoutGrid, false, IconTone::Muted),
            (IconName::LayoutList, false, IconTone::Accent),
            (IconName::LayoutList, false, IconTone::Muted),
            (IconName::Calendar, false, IconTone::Accent),
            (IconName::Calendar, false, IconTone::Muted),
            (IconName::Clock, false, IconTone::Accent),
            (IconName::Clock, false, IconTone::Muted),
            (IconName::Star, true, IconTone::Amber),
            (IconName::Sun, false, IconTone::Primary),
            (IconName::Sun, false, IconTone::Muted),
            (IconName::Sun, false, IconTone::Accent),
            (IconName::Moon, false, IconTone::Primary),
            (IconName::Moon, false, IconTone::Muted),
            (IconName::Moon, false, IconTone::Accent),
            (IconName::Monitor, false, IconTone::Muted),
            (IconName::Monitor, false, IconTone::Accent),
            (IconName::Globe, false, IconTone::Primary),
            (IconName::Globe, false, IconTone::Muted),
            (IconName::LogOut, false, IconTone::Danger),
            (IconName::Alert, false, IconTone::Danger),
            (IconName::CheckCircle, false, IconTone::Accent),
            (IconName::Info, false, IconTone::Warning),
            (IconName::Info, false, IconTone::OnSolid),
            (IconName::Sliders, false, IconTone::Accent),
        ];
        for &(name, filled, tone) in used {
            for is_dark in [false, true] {
                let uri = line_icon_asset(name, filled, tone, is_dark);
                let rel = uri.strip_prefix("asset:/").expect("asset uri");
                let path = root.join("assets").join(rel);
                assert!(path.exists(), "missing Kubai icon asset: {}", path.display());
            }
        }
        for duo in [
            DuotoneIcon::Popcorn,
            DuotoneIcon::Inbox,
            DuotoneIcon::Clapperboard,
            DuotoneIcon::Flame,
            DuotoneIcon::Server,
            DuotoneIcon::Search,
            DuotoneIcon::Upgrade,
        ] {
            for is_dark in [false, true] {
                let uri = duotone_icon_asset(duo, is_dark);
                let rel = uri.strip_prefix("asset:/").expect("asset uri");
                let path = root.join("assets").join(rel);
                assert!(
                    path.exists(),
                    "missing Kubai duotone asset: {}",
                    path.display()
                );
            }
        }
    }

    #[test]
    fn source_code_has_zero_emojis_or_legacy_icon_paths() {
        let lib_src = include_str!("lib.rs");
        let ui_src = include_str!("ui.rs");
        let icons_src = include_str!("icons.rs");
        let tokens_src = include_str!("tokens.rs");
        let i18n_src = include_str!("i18n.rs");
        let lib_prod = lib_src.split("#[cfg(test)]").next().unwrap_or(lib_src);

        let forbidden_chars = [
            '\u{2605}',
            '\u{2606}',
            '\u{00D7}',
            '\u{2197}',
            '\u{2039}',
            '\u{203A}',
            '\u{1F50E}',
            '\u{1F3AC}',
            '\u{1F4FA}',
            '\u{1F4ED}',
            '\u{1F525}',
            '\u{1F37F}',
            '\u{1F50C}',
        ];

        for (name, src) in [
            ("lib.rs", lib_prod),
            ("ui.rs", ui_src),
            ("icons.rs", icons_src),
            ("tokens.rs", tokens_src),
            ("i18n.rs", i18n_src),
        ] {
            for ch in forbidden_chars {
                assert!(
                    !src.contains(ch),
                    "{name} still contains forbidden emoji/pseudo-icon U+{:04X}",
                    ch as u32
                );
            }
            for seg in src.split("asset:/icons/").skip(1) {
                assert!(
                    seg.starts_with("kb-"),
                    "{name} references legacy non-Kubai icon path: asset:/icons/{}",
                    seg.chars().take(24).collect::<String>()
                );
            }
        }
    }

    #[test]
    fn motion_tokens_and_keyframes_follow_kubai_spec() {
        assert!(DUR_FAST > 0.0 && DUR_FAST < DUR_TAB);
        assert!(DUR_TAB < DUR_MD && DUR_MD < DUR_DIALOG);
        for curve in [EASE_OUT_STRONG, EASE_OUT_ELASTIC, EASE_OUT_SOFT, EASE_IN_OUT] {
            assert!(
                (0.0..=1.0).contains(&curve[0]) && (0.0..=1.0).contains(&curve[2]),
                "cubic-bezier x handles must stay in [0, 1]: {curve:?}"
            );
        }
        assert!(
            EASE_OUT_ELASTIC[1] > 1.0,
            "elastic entrance curve must have gentle overshoot (y1 > 1.0)"
        );

        let wxss = include_str!("../platform/runtime/components/nsh-node/index.wxss");
        for keyframe in [
            "@keyframes nsh-enter-fade",
            "@keyframes nsh-enter-pop",
            "@keyframes nsh-enter-drop",
            "@keyframes nsh-enter-rise",
            "@media (prefers-reduced-motion: reduce)",
        ] {
            assert!(
                wxss.contains(keyframe),
                "nsh-node/index.wxss missing motion primitive: {keyframe}"
            );
        }
    }

    #[test]
    fn timeline_centering_skeleton_offset_and_five_day_preload_window() {
        let make_day = |day_num: i64| CalendarDay {
            weekday: 1,
            label: String::new(),
            short_label: String::new(),
            date: format!("2027-04-{day_num:02}"),
            short_date: String::new(),
            day_num,
            is_today: day_num == 17,
            items: Vec::new(),
        };
        let cols: Vec<CalendarDay> = (1..=30).map(make_day).collect();
        let step = TIMELINE_COLUMN_WIDTH + TIMELINE_COLUMN_GAP;
        // First day with leading skeleton stays at 0 so the skeleton placeholder is visible.
        assert_eq!(
            timeline_x_for_date_centered(&cols, "2027-04-01", true, 390.0),
            Some(0.0)
        );
        // Mid-month day (idx 16) centers horizontally inside 390px viewport and shifts +1 step when skeleton mounts.
        let x_plain = timeline_x_for_date_centered(&cols, "2027-04-17", false, 390.0).unwrap();
        let x_lead = timeline_x_for_date_centered(&cols, "2027-04-17", true, 390.0).unwrap();
        assert_eq!(x_plain, PAGE_X + 16.0 * step + TIMELINE_COLUMN_WIDTH * 0.5 - 195.0);
        assert_eq!(x_lead, x_plain + step);
        assert_eq!(timeline_centered_col_index(x_plain, 390.0, false), 16);
        assert_eq!(timeline_centered_col_index(x_lead, 390.0, true), 16);

        // +-5 day preload window only requests adjacent months when anchor is within 5 days of an edge.
        assert_eq!(
            timeline_needs_adjacent_months(&cols, "2027-04-17", TIMELINE_PRELOAD_DAYS),
            (false, false)
        );
        assert_eq!(
            timeline_needs_adjacent_months(&cols, "2027-04-05", TIMELINE_PRELOAD_DAYS),
            (true, false)
        );
        assert_eq!(
            timeline_needs_adjacent_months(&cols, "2027-04-06", TIMELINE_PRELOAD_DAYS),
            (false, false)
        );
        assert_eq!(
            timeline_needs_adjacent_months(&cols, "2027-04-25", TIMELINE_PRELOAD_DAYS),
            (false, false)
        );
        assert_eq!(
            timeline_needs_adjacent_months(&cols, "2027-04-26", TIMELINE_PRELOAD_DAYS),
            (false, true)
        );
    }
}
