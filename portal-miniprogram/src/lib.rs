//! Emby 门户微信小程序（Native Shell Rust 前端）。

mod api;

use api::*;
use nsh_core::element::input;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use std::rc::Rc;

const BG: u32 = 0xf5f7fa;
const CARD: u32 = 0xffffff;
const TEXT: u32 = 0x111827;
const MUTED: u32 = 0x6b7280;
const SUBTLE: u32 = 0x9ca3af;
const BORDER: u32 = 0xe5e7eb;
const ACCENT: u32 = 0x10b981;
const ACCENT_DARK: u32 = 0x059669;
const ACCENT_SOFT: u32 = 0xecfdf5;
const AMBER: u32 = 0xd97706;
const DANGER: u32 = 0xdc2626;
const APP_VERSION: &str = "1.4.3";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Home,
    Subscriptions,
    Emby,
    Search,
    Profile,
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

    home_category: Signal<String>,
    home_items: Signal<Vec<Candidate>>,
    home_loading: Signal<bool>,
    home_loaded: Signal<bool>,
    home_error: Signal<String>,
    home_unsupported: Signal<bool>,

    subs: Signal<Vec<Subscription>>,
    subs_grid: Signal<bool>,
    subs_loading: Signal<bool>,
    subs_error: Signal<String>,

    emby_servers: Signal<Vec<EmbyServer>>,
    emby_libraries: Signal<Vec<Library>>,
    selected_server: Signal<String>,
    selected_library: Signal<String>,
    emby_items: Signal<Vec<EmbyCard>>,
    emby_loading: Signal<bool>,
    emby_error: Signal<String>,
    emby_query: Signal<String>,
    emby_search_mode: Signal<bool>,
    emby_search_keyword: Signal<String>,
    emby_loaded: Signal<bool>,

    search_query: Signal<String>,
    search_results: Signal<Vec<Candidate>>,
    search_searched: Signal<bool>,
    search_loading: Signal<bool>,
    search_error: Signal<String>,
    search_keyword: Signal<String>,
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
            home_category: signal(String::from("all")),
            home_items: signal(Vec::<Candidate>::new()),
            home_loading: signal(false),
            home_loaded: signal(false),
            home_error: signal(String::new()),
            home_unsupported: signal(false),
            subs: signal(Vec::<Subscription>::new()),
            subs_grid: signal(
                Storage::get_item(SUBS_VIEW_KEY)
                    .map(|v| v.trim() != "list")
                    .unwrap_or(true),
            ),
            subs_loading: signal(false),
            subs_error: signal(String::new()),
            emby_servers: signal(Vec::<EmbyServer>::new()),
            emby_libraries: signal(Vec::<Library>::new()),
            selected_server: signal(String::new()),
            selected_library: signal(String::from("latest")),
            emby_items: signal(Vec::<EmbyCard>::new()),
            emby_loading: signal(false),
            emby_error: signal(String::new()),
            emby_query: signal(String::new()),
            emby_search_mode: signal(false),
            emby_search_keyword: signal(String::new()),
            emby_loaded: signal(false),
            search_query: signal(String::new()),
            search_results: signal(Vec::<Candidate>::new()),
            search_searched: signal(false),
            search_loading: signal(false),
            search_error: signal(String::new()),
            search_keyword: signal(String::new()),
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
    s.home_category.set(String::from("all"));
    s.home_items.set(Vec::new());
    s.home_loading.set(false);
    s.home_loaded.set(false);
    s.home_error.set(String::new());
    s.home_unsupported.set(false);
    s.subs.set(Vec::new());
    s.subs_loading.set(false);
    s.subs_error.set(String::new());
    s.emby_servers.set(Vec::new());
    s.emby_libraries.set(Vec::new());
    s.emby_items.set(Vec::new());
    s.emby_loaded.set(false);
    s.emby_loading.set(false);
    s.selected_server.set(String::new());
    s.selected_library.set("latest".into());
    s.emby_query.set(String::new());
    s.emby_search_mode.set(false);
    s.emby_search_keyword.set(String::new());
    s.emby_error.set(String::new());
    s.search_results.set(Vec::new());
    s.search_loading.set(false);
    s.search_query.set(String::new());
    s.search_keyword.set(String::new());
    s.search_searched.set(false);
    s.search_error.set(String::new());
    s.logout_busy.set(false);
}

fn load_trending(s: State, category: String, force_refresh: bool) {
    let token = s.token.get();
    if token.is_empty() || s.home_loading.get() {
        return;
    }
    s.home_category.set(category.clone());
    s.home_loading.set(true);
    s.home_error.set(String::new());
    s.home_unsupported.set(false);
    let _ = spawn(async move {
        match api::fetch_trending(&token, &category, force_refresh).await {
            Ok(data) => {
                s.home_items.set(data.items);
                s.home_loaded.set(true);
                s.home_error.set(String::new());
                s.home_unsupported.set(false);
            }
            Err(err) if err.not_found => {
                s.home_items.set(Vec::new());
                s.home_loaded.set(true);
                s.home_unsupported.set(true);
                s.home_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.home_error.set(message);
                s.home_loaded.set(true);
            }
        }
        s.home_loading.set(false);
    });
}

fn open_in_search(s: State, title: String) {
    let keyword = title.trim().to_owned();
    if keyword.is_empty() {
        return;
    }
    s.tab.set(Tab::Search);
    s.search_query.set(keyword.clone());
    run_search(s, keyword);
}

fn toggle_subs_view(s: State) {
    let next = !s.subs_grid.get();
    s.subs_grid.set(next);
    let _ = Storage::set_item(SUBS_VIEW_KEY, if next { "grid" } else { "list" });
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
    if token.is_empty() || s.subs_loading.get() {
        return;
    }
    s.subs_loading.set(true);
    match api::fetch_subscriptions(token).await {
        Ok(data) => {
            s.subs.set(data.items);
            s.subs_error.set(String::new());
        }
        Err(err) => {
            let message = handle_unauthorized(s, err);
            s.subs_error.set(message);
        }
    }
    s.subs_loading.set(false);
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
    let result = if library == "latest" {
        api::fetch_emby_latest(token, Some(server)).await.map(|data| data.items)
    } else {
        api::fetch_emby_items(token, server, library).await.map(|data| data.items)
    };
    match result {
        Ok(items) => {
            s.emby_items.set(items);
            s.emby_error.set(String::new());
        }
        Err(err) => {
            let message = handle_unauthorized(s, err);
            s.emby_error.set(message);
            s.emby_items.set(Vec::new());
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
                s.emby_search_mode.set(true);
                s.emby_search_keyword.set(keyword);
                s.emby_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_items.set(Vec::new());
            }
        }
        s.emby_loading.set(false);
    });
}

fn clear_emby_search(s: State) {
    s.emby_query.set(String::new());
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
    s.emby_loading.set(true);
    let _ = spawn(async move {
        let result = if library == "latest" {
            api::fetch_emby_latest(&token, Some(&server)).await.map(|data| data.items)
        } else {
            api::fetch_emby_items(&token, &server, &library).await.map(|data| data.items)
        };
        match result {
            Ok(items) => {
                s.emby_items.set(items);
                s.emby_error.set(String::new());
            }
            Err(err) => {
                let message = handle_unauthorized(s, err);
                s.emby_error.set(message);
                s.emby_items.set(Vec::new());
            }
        }
        s.emby_search_keyword.set(String::new());
        s.emby_search_mode.set(false);
        s.emby_loading.set(false);
    });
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
                let message = if !data.message.trim().is_empty() {
                    data.message
                } else if data.exists {
                    String::from("已在订阅列表中")
                } else if data.added {
                    String::from("已添加订阅")
                } else {
                    String::from("操作完成")
                };
                feedback_ok.set(data.added || data.exists);
                feedback.set(message);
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
        .px(px(12.0))
        .py(px(7.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(move || {
            if selected.get() == border_value {
                rgb(ACCENT)
            } else {
                rgb(BORDER)
            }
        })
        .bg(move || {
            if selected.get() == bg_value {
                rgb(ACCENT)
            } else {
                rgb(CARD)
            }
        })
        .active(|style| style.opacity(0.7))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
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
    view()
        .w_full()
        .h(px(46.0))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .bg(if primary { AdaptiveColor::rgb(0x057a55, 0x057a55) } else { AdaptiveColor::rgb(0xe2f6ec, 0x174a38) })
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
                .text_color(if primary { AdaptiveColor::rgb(0xffffff, 0xffffff) } else { AdaptiveColor::rgb(0x056044, 0xcdf9e6) }),
        )
}

fn text_link(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .px(px(8.0))
        .py(px(5.0))
        .rounded(px(8.0))
        .active(|style| style.opacity(0.6))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ACCENT_DARK)),
        )
}

fn page_header(
    title: &'static str,
    subtitle: impl IntoReactive<SharedString> + 'static,
    on_refresh: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_end()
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
        .child(text_link("刷新", on_refresh))
}

fn error_banner(message: Signal<String>, on_retry: impl Fn() + 'static) -> impl IntoElement {
    let on_retry: Rc<dyn Fn()> = Rc::new(on_retry);
    when(
        move || !message.get().trim().is_empty(),
        move || {
            let retry = on_retry.clone();
            view()
                .mx(px(18.0))
                .mb(px(10.0))
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(rgb(0xfecaca))
                .bg(rgb(0xfef2f2))
                .px(px(12.0))
                .py(px(9.0))
                .child(
                    text(move || message.get())
                        .flex_1()
                        .text_size(px(12.0))
                        .text_color(rgb(0xb91c1c)),
                )
                .child(
                    view()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .active(|style| style.opacity(0.6))
                        .on_press(move || retry())
                        .child(
                            text("重试")
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xb91c1c)),
                        ),
                )
        },
    )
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

fn two_col_rows<T>(items: Vec<T>) -> Vec<(T, Option<T>)> {
    let mut rows = Vec::with_capacity(items.len().div_ceil(2));
    let mut iter = items.into_iter();
    while let Some(first) = iter.next() {
        rows.push((first, iter.next()));
    }
    rows
}

fn grid_poster(src: Option<&str>, fallback_title: &str) -> impl IntoElement {
    let mut poster = view()
        .w_full()
        .aspect_ratio(2.0 / 3.0)
        .rounded(px(12.0))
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

fn poster_box(src: Option<&str>, width: f32, height: f32) -> impl IntoElement {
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

// ---------- App ----------

#[native_module("emby-portal-mp/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// 应用根组件。
#[component]
pub fn App() -> impl IntoElement {
    let state = State::new();
    view()
        .flex_1()
        .bg(rgb(BG))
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
                .h(px(56.0))
                .w(px(56.0))
                .items_center()
                .justify_center()
                .rounded(px(16.0))
                .bg(rgb(ACCENT))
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
    scroll().flex_1().child(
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
                            .rounded(px(18.0))
                            .bg(rgb(ACCENT))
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
                    .rounded(px(20.0))
                    .bg(rgb(CARD))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .px(px(18.0))
                    .py(px(20.0))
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
                                .child(view().h(px(1.0)).w_full().bg(rgb(BORDER)))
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
                                        .rounded(px(12.0))
                                        .border_1()
                                        .border_color(rgb(BORDER))
                                        .bg(rgb(0xf9fafb))
                                        .px(px(14.0))
                                        .text_center(),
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

fn main_screen(s: State) -> impl IntoElement {
    // 请求属于登录后的页面，不随登录表单卸载而取消。
    load_trending(s, s.home_category.get(), false);
    load_subscriptions(s);
    view()
        .flex_1()
        .child(
            view()
                .flex_1()
                .child(when(move || s.tab.get() == Tab::Home, move || home_screen(s)))
                .child(when(move || s.tab.get() == Tab::Subscriptions, move || subscriptions_screen(s)))
                .child(when(move || s.tab.get() == Tab::Emby, move || emby_screen(s)))
                .child(when(move || s.tab.get() == Tab::Search, move || search_screen(s)))
                .child(when(move || s.tab.get() == Tab::Profile, move || profile_screen(s))),
        )
        .child(bottom_nav(s))
}

fn bottom_nav(s: State) -> impl IntoElement {
    view()
        .flex_row()
        .gap(px(2.0))
        .border_t_1()
        .border_t_color(rgb(BORDER))
        .bg(rgb(CARD))
        .px(px(6.0))
        .pt(px(8.0))
        .pb(px(20.0))
        .child(nav_item(
            "首页",
            move || s.tab.get() == Tab::Home,
            move || {
                s.tab.set(Tab::Home);
                if !s.home_loaded.get() {
                    load_trending(s, s.home_category.get(), false);
                }
            },
        ))
        .child(nav_item(
            "订阅",
            move || s.tab.get() == Tab::Subscriptions,
            move || s.tab.set(Tab::Subscriptions),
        ))
        .child(nav_item(
            "媒体库",
            move || s.tab.get() == Tab::Emby,
            move || {
                s.tab.set(Tab::Emby);
                if !s.emby_loaded.get() {
                    load_emby_initial(s);
                }
            },
        ))
        .child(nav_item(
            "搜索",
            move || s.tab.get() == Tab::Search,
            move || s.tab.set(Tab::Search),
        ))
        .child(nav_item(
            "我的",
            move || s.tab.get() == Tab::Profile,
            move || s.tab.set(Tab::Profile),
        ))
}

fn nav_item(
    label: &'static str,
    active: impl Fn() -> bool + Clone + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active_bg = active.clone();
    let active_dot = active.clone();
    view()
        .flex_1()
        .items_center()
        .gap(px(3.0))
        .py(px(6.0))
        .rounded(px(12.0))
        .bg(move || {
            if active_bg() {
                rgb(ACCENT_SOFT)
            } else {
                rgb(CARD)
            }
        })
        .active(|style| style.opacity(0.6))
        .on_press(on_press)
        .child(
            view()
                .h(px(3.0))
                .w(px(18.0))
                .rounded(px(2.0))
                .bg(move || {
                    if active_dot() {
                        rgb(ACCENT)
                    } else {
                        rgb(CARD)
                    }
                }),
        )
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active() {
                        rgb(ACCENT_DARK)
                    } else {
                        rgb(MUTED)
                    }
                }),
        )
}

// ---------- Home screen (Trending movies & TV) ----------

fn trending_category_label(category: &str) -> &'static str {
    match category {
        "movie" => "热门电影",
        "tv" => "热门剧集",
        "showing" => "正在热映",
        _ => "全部热门",
    }
}

fn is_candidate_subscribed(s: State, candidate: &Candidate) -> bool {
    let subs = s.subs.get();
    let cand_id = candidate.media_id.trim();
    let cand_title = candidate.title.trim();
    subs.iter().any(|sub| {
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

fn candidate_key(item: &Candidate) -> String {
    format!(
        "{}|{}|{}|{}|{:?}",
        item.media_source, item.media_id, item.title, item.year, item.poster
    )
}

fn home_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(page_header(
            "热门影视",
            move || {
                let label = trending_category_label(&s.home_category.get());
                let count = s.home_items.get().len();
                if count > 0 {
                    format!("{label} · 共 {count} 部")
                } else {
                    format!("{label} · 发现电影与剧集")
                }
            },
            move || load_trending(s, s.home_category.get(), true),
        ))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(7.0))
                .px(px(18.0))
                .pb(px(10.0))
                .child(choice_chip(
                    String::from("全部热门"),
                    s.home_category,
                    String::from("all"),
                    move || load_trending(s, String::from("all"), false),
                ))
                .child(choice_chip(
                    String::from("热门电影"),
                    s.home_category,
                    String::from("movie"),
                    move || load_trending(s, String::from("movie"), false),
                ))
                .child(choice_chip(
                    String::from("热门剧集"),
                    s.home_category,
                    String::from("tv"),
                    move || load_trending(s, String::from("tv"), false),
                ))
                .child(choice_chip(
                    String::from("正在热映"),
                    s.home_category,
                    String::from("showing"),
                    move || load_trending(s, String::from("showing"), false),
                )),
        )
        .child(error_banner(s.home_error, move || {
            load_trending(s, s.home_category.get(), true)
        }))
        .child(when(
            move || s.home_loading.get() && s.home_items.get().is_empty(),
            move || loading_hint("正在获取热门影视…"),
        ))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(24.0))
                    .gap(px(12.0))
                    .child(when(
                        move || s.home_unsupported.get(),
                        move || {
                            view()
                                .gap(px(12.0))
                                .rounded(px(16.0))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .bg(rgb(CARD))
                                .p(px(18.0))
                                .child(
                                    text("服务端插件待升级")
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT)),
                                )
                                .child(
                                    text("更新 MoviePilot 里的「公众号订阅」插件到 v1.0.5 及以上版本后，首页将自动展示 TMDB / 豆瓣热门影视。")
                                        .text_size(px(12.0))
                                        .line_height(px(18.0))
                                        .text_color(rgb(MUTED)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .gap(px(8.0))
                                        .child(
                                            view()
                                                .px(px(14.0))
                                                .py(px(8.0))
                                                .rounded(px(10.0))
                                                .bg(rgb(ACCENT))
                                                .active(|style| style.opacity(0.8))
                                                .on_press(move || s.tab.set(Tab::Search))
                                                .child(
                                                    text("去搜索订阅")
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgb(0xffffff)),
                                                ),
                                        )
                                        .child(
                                            view()
                                                .px(px(14.0))
                                                .py(px(8.0))
                                                .rounded(px(10.0))
                                                .border_1()
                                                .border_color(rgb(BORDER))
                                                .bg(rgb(CARD))
                                                .active(|style| style.opacity(0.75))
                                                .on_press(move || s.tab.set(Tab::Subscriptions))
                                                .child(
                                                    text("查看订阅")
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(TEXT)),
                                                ),
                                        ),
                                )
                        },
                    ))
                    .child(when(
                        move || {
                            s.home_loaded.get()
                                && !s.home_loading.get()
                                && !s.home_unsupported.get()
                                && s.home_items.get().is_empty()
                                && s.home_error.get().trim().is_empty()
                        },
                        move || {
                            empty_state(
                                "🔥",
                                "暂无热门影视数据",
                                "可切换其他分类，或点击右上角刷新重试。",
                            )
                        },
                    ))
                    .child(each(
                        move || two_col_rows(s.home_items.get()),
                        |(first, second)| match second {
                            Some(sec) => format!("{}##{}", candidate_key(first), candidate_key(sec)),
                            None => candidate_key(first),
                        },
                        move |pair, _| {
                            let (first, second) = pair.get();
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
                        },
                    )),
            ),
        )
}

fn trending_grid_card(s: State, candidate: Candidate) -> impl IntoElement {
    let busy = signal(false);
    let feedback = signal(String::new());
    let feedback_ok = signal(true);
    let is_tv = candidate.media_type == "电视剧";
    let can_direct_sub = !candidate.media_id.trim().is_empty()
        && !candidate.media_source.trim().is_empty();

    let mut meta_parts: Vec<String> = Vec::new();
    if !candidate.year.trim().is_empty() {
        meta_parts.push(candidate.year.clone());
    }
    let media_label = localize_media_type(&candidate.media_type);
    if !media_label.is_empty() && media_label != "未知" {
        meta_parts.push(media_label);
    }
    let meta = meta_parts.join(" · ");
    let vote = vote_text(candidate.vote);

    let title_for_poster = candidate.title.clone();
    let title_for_text = candidate.title.clone();
    let cand_for_sub_check = candidate.clone();
    let cand_for_sub_btn = candidate.clone();
    let cand_for_label = candidate.clone();

    let mut meta_row = view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(4.0))
        .child(
            text(meta)
                .number_of_lines(1u32)
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    if !vote.is_empty() {
        meta_row = meta_row.child(
            text(vote)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(AMBER)),
        );
    }

    view()
        .gap(px(6.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .p(px(8.0))
        .child(
            view()
                .active(|style| style.opacity(0.85))
                .on_press(move || open_in_search(s, title_for_poster.clone()))
                .child(grid_poster(candidate.poster.as_deref(), &candidate.title)),
        )
        .child(
            view()
                .gap(px(3.0))
                .child(
                    view()
                        .active(|style| style.opacity(0.75))
                        .on_press(move || open_in_search(s, title_for_text.clone()))
                        .child(
                            text(candidate.title.clone())
                                .number_of_lines(1u32)
                                .text_size(px(13.0))
                                .line_height(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT)),
                        ),
                )
                .child(meta_row),
        )
        .child(
            view()
                .h(px(32.0))
                .w_full()
                .items_center()
                .justify_center()
                .rounded(px(9.0))
                .bg(move || {
                    if is_candidate_subscribed(s, &cand_for_sub_check) {
                        rgb(ACCENT_SOFT)
                    } else {
                        rgb(ACCENT)
                    }
                })
                .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
                .active(|style| style.opacity(0.78))
                .on_press(move || {
                    if busy.get() || is_candidate_subscribed(s, &cand_for_sub_btn) {
                        return;
                    }
                    if !can_direct_sub {
                        open_in_search(s, cand_for_sub_btn.title.clone());
                        return;
                    }
                    let season = if is_tv { Some(1) } else { None };
                    subscribe_candidate(
                        s,
                        cand_for_sub_btn.clone(),
                        season,
                        busy,
                        feedback,
                        feedback_ok,
                    );
                })
                .child(
                    text(move || {
                        if busy.get() {
                            String::from("处理中…")
                        } else if is_candidate_subscribed(s, &cand_for_label) {
                            String::from("已订阅")
                        } else if can_direct_sub {
                            String::from("一键订阅")
                        } else {
                            String::from("去搜索")
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        if is_candidate_subscribed(s, &candidate) {
                            rgb(ACCENT_DARK)
                        } else {
                            rgb(0xffffff)
                        }
                    }),
                ),
        )
        .child(when(
            move || !feedback.get().trim().is_empty(),
            move || {
                text(move || feedback.get())
                    .number_of_lines(2u32)
                    .text_size(px(10.0))
                    .line_height(px(14.0))
                    .text_color(move || {
                        if feedback_ok.get() {
                            rgb(ACCENT_DARK)
                        } else {
                            rgb(DANGER)
                        }
                    })
            },
        ))
}

// ---------- Subscriptions screen ----------

fn subscription_key(item: &Subscription) -> String {
    format!(
        "{:?}|{}|{}|{}|{:?}|{:?}",
        item.id, item.state, item.last_update, item.date, item.total_episode, item.lack_episode
    )
}

fn subscriptions_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(
            view()
                .flex_row()
                .items_end()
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
                            text("我的订阅")
                                .text_size(px(24.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT)),
                        )
                        .child(
                            text(move || format!("共 {} 部订阅", s.subs.get().len()))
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
                            view()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(999.0))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .bg(rgb(CARD))
                                .active(|style| style.opacity(0.65))
                                .on_press(move || toggle_subs_view(s))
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
                        .child(text_link("刷新", move || load_subscriptions(s))),
                ),
        )
        .child(error_banner(s.subs_error, move || load_subscriptions(s)))
        .child(when(
            move || s.subs_loading.get() && s.subs.get().is_empty(),
            move || loading_hint("正在读取订阅…"),
        ))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(24.0))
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
                                    "还没有订阅",
                                    "去首页热门影视或搜索挑一部想看的电影和剧集吧。",
                                ))
                                .child(
                                    view()
                                        .px(px(22.0))
                                        .py(px(8.0))
                                        .rounded(px(10.0))
                                        .bg(rgb(ACCENT))
                                        .active(|style| style.opacity(0.8))
                                        .on_press(move || s.tab.set(Tab::Search))
                                        .child(
                                            text("去搜索")
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(0xffffff)),
                                        ),
                                )
                        },
                    ))
                    .child(when(
                        move || s.subs_grid.get(),
                        move || {
                            view().gap(px(10.0)).child(each(
                                move || two_col_rows(s.subs.get()),
                                |(first, second)| match second {
                                    Some(sec) => {
                                        format!("{}##{}", subscription_key(first), subscription_key(sec))
                                    }
                                    None => subscription_key(first),
                                },
                                move |pair, _| {
                                    let (first, second) = pair.get();
                                    view()
                                        .flex_row()
                                        .gap(px(10.0))
                                        .child(
                                            view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(subscription_grid_card(first)),
                                        )
                                        .child(match second {
                                            Some(item) => view()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .child(subscription_grid_card(item)),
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
                                move |item, _| subscription_card(item.get()),
                            ))
                        },
                    )),
            ),
        )
}

fn subscription_grid_card(sub: Subscription) -> impl IntoElement {
    let mut meta_parts: Vec<String> = Vec::new();
    if !sub.year.trim().is_empty() {
        meta_parts.push(sub.year.clone());
    }
    if !sub.media_type.trim().is_empty() {
        meta_parts.push(sub.media_type.clone());
    }
    if sub.media_type == "电视剧" {
        if let Some(season) = sub.season {
            meta_parts.push(format!("第 {season} 季"));
        }
    }
    let meta = meta_parts.join(" · ");
    let vote = vote_text(sub.vote);
    let progress = match (sub.total_episode, sub.lack_episode) {
        (Some(total), Some(lack)) if total > 0 => {
            format!("已更新 {}/{} 集", (total - lack).max(0), total)
        }
        (Some(total), _) if total > 0 => format!("目标 {total} 集"),
        (_, Some(lack)) if lack > 0 => format!("还差 {lack} 集"),
        _ => String::new(),
    };
    let title = if sub.name.trim().is_empty() {
        String::from("未命名订阅")
    } else {
        sub.name.clone()
    };

    let mut info = view().gap(px(4.0)).child(
        text(title.clone())
            .number_of_lines(1u32)
            .text_size(px(13.0))
            .line_height(px(18.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT)),
    );
    if !meta.is_empty() {
        info = info.child(
            text(meta)
                .number_of_lines(1u32)
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    }
    if !sub.state.trim().is_empty() || !vote.is_empty() {
        let mut badge_row = view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(6.0));
        if !sub.state.trim().is_empty() {
            badge_row = badge_row.child(
                view()
                    .px(px(7.0))
                    .py(px(2.0))
                    .rounded(px(999.0))
                    .bg(rgb(ACCENT_SOFT))
                    .child(
                        text(sub.state.clone())
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(ACCENT_DARK)),
                    ),
            );
        }
        if !vote.is_empty() {
            badge_row = badge_row.child(
                text(vote)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(AMBER)),
            );
        }
        info = info.child(badge_row);
    }
    if !progress.is_empty() {
        info = info.child(
            text(progress)
                .number_of_lines(1u32)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ACCENT_DARK)),
        );
    }

    view()
        .gap(px(7.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .p(px(8.0))
        .child(grid_poster(sub.poster.as_deref(), &title))
        .child(info)
}

fn subscription_card(sub: Subscription) -> impl IntoElement {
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
    let progress = match (sub.total_episode, sub.lack_episode) {
        (Some(total), Some(lack)) if total > 0 => {
            format!("已更新 {}/{} 集", (total - lack).max(0), total)
        }
        (Some(total), _) if total > 0 => format!("目标 {total} 集"),
        (_, Some(lack)) if lack > 0 => format!("还差 {lack} 集"),
        _ => String::new(),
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
    if !sub.state.trim().is_empty() {
        header_row = header_row.child(
            view()
                .flex_shrink_0()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(999.0))
                .bg(rgb(ACCENT_SOFT))
                .child(
                    text(sub.state.clone())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(ACCENT_DARK)),
                ),
        );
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
    if !sub.description.trim().is_empty() {
        info = info.child(
            text(sub.description.clone())
                .number_of_lines(2u32)
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(rgb(MUTED)),
        );
    }
    let updated = if !sub.last_update.is_empty() {
        sub.last_update.clone()
    } else {
        sub.date.clone()
    };
    if !updated.is_empty() {
        info = info.child(
            text(format!("更新于 {updated}"))
                .text_size(px(11.0))
                .text_color(rgb(SUBTLE)),
        );
    }

    view()
        .flex_row()
        .gap(px(12.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .p(px(12.0))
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
        .child(page_header(
            "媒体库",
            move || emby_subtitle(s),
            move || refresh_emby(s),
        ))
        .child(error_banner(s.emby_error, move || refresh_emby(s)))
        .child(when(
            move || !s.selected_server.get().is_empty(),
            move || {
                view()
                    .gap(px(8.0))
                    .px(px(18.0))
                    .pb(px(8.0))
                    .child(when(
                        move || s.emby_servers.get().len() > 1,
                        move || {
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(7.0))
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
                                ))
                        },
                    ))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(7.0))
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
                    )
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(18.0))
                .pb(px(10.0))
                .child(
                    input()
                        .value(s.emby_query)
                        .on_change(move |text: &str| s.emby_query.set(text.to_owned()))
                        .on_submit(move |text: &str| run_emby_search(s, text.to_owned()))
                        .placeholder("在媒体库中搜索…")
                        .placeholder_color(rgb(0x9ca3af))
                        .caret_color(rgb(ACCENT_DARK))
                        .text_color(rgb(TEXT))
                        .text_size(px(14.0))
                        .w_full()
                        .flex_1()
                        .h(px(42.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .bg(rgb(CARD))
                        .px(px(12.0)),
                )
                .child(
                    view()
                        .h(px(42.0))
                        .px(px(16.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(12.0))
                        .bg(rgb(ACCENT))
                        .active(|style| style.opacity(0.8))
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
                ),
        )
        .child(when(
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
        ))
        .child(when(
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
        ))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(24.0))
                    .gap(px(10.0))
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
                            empty_state(
                                "🔎",
                                "媒体库里没有找到",
                                "换个关键词试试，搜索范围是全部已启用的 Emby 媒体库。",
                            )
                        },
                    ))
                    .child(each(
                        move || two_col_rows(s.emby_items.get()),
                        |(first, second)| match second {
                            Some(sec) => format!("{}##{}", emby_item_key(first), emby_item_key(sec)),
                            None => emby_item_key(first),
                        },
                        move |pair, _| {
                            let (first, second) = pair.get();
                            view()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(emby_grid_card(first)),
                                )
                                .child(match second {
                                    Some(item) => view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .child(emby_grid_card(item)),
                                    None => view().flex_1().min_w(px(0.0)),
                                })
                        },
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

fn emby_grid_card(item: EmbyCard) -> impl IntoElement {
    let mut meta_parts: Vec<String> = Vec::new();
    if !item.year.trim().is_empty() {
        meta_parts.push(item.year.clone());
    }
    let media_label = localize_media_type(&item.media_type);
    if !media_label.is_empty() {
        meta_parts.push(media_label);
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
            (None, None) => {}
        }
    }
    let meta = meta_parts.join(" · ");
    let rating = vote_text(item.rating);
    let progress = item
        .played_percentage
        .or(item.percent)
        .filter(|value| *value > 0.0)
        .map(|value| format!("已看 {}%", value.round() as i64));

    let mut info = view().gap(px(3.0)).child(
        text(item.title.clone())
            .number_of_lines(2u32)
            .text_size(px(13.0))
            .line_height(px(17.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(TEXT)),
    );
    if !meta.is_empty() {
        info = info.child(
            text(meta)
                .number_of_lines(2u32)
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    }
    if !rating.is_empty() || progress.is_some() {
        let mut foot = view().flex_row().items_center().gap(px(8.0));
        if !rating.is_empty() {
            foot = foot.child(
                text(rating)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(AMBER)),
            );
        }
        if let Some(progress) = progress {
            foot = foot.child(
                text(progress)
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(ACCENT_DARK)),
            );
        }
        info = info.child(foot);
    }

    view()
        .gap(px(7.0))
        .rounded(px(14.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .p(px(8.0))
        .child(grid_poster(item.image.as_deref(), &item.title))
        .child(info)
}

// ---------- Search screen ----------

fn search_subtitle(s: State) -> String {
    if s.search_searched.get() {
        format!(
            "“{}” · 找到 {} 个结果",
            s.search_keyword.get(),
            s.search_results.get().len()
        )
    } else {
        String::from("搜索电影或剧集，添加到 MoviePilot 自动追更")
    }
}

fn search_screen(s: State) -> impl IntoElement {
    view()
        .flex_1()
        .child(page_header(
            "搜索订阅",
            move || search_subtitle(s),
            move || {
                let keyword = s.search_query.get();
                let keyword = if keyword.trim().is_empty() {
                    s.search_keyword.get()
                } else {
                    keyword
                };
                if !keyword.trim().is_empty() {
                    run_search(s, keyword);
                }
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(18.0))
                .pb(px(10.0))
                .child(
                    input()
                        .value(s.search_query)
                        .on_change(move |text: &str| s.search_query.set(text.to_owned()))
                        .on_submit(move |text: &str| run_search(s, text.to_owned()))
                        .placeholder("输入片名，例如：三体")
                        .placeholder_color(rgb(0x9ca3af))
                        .caret_color(rgb(ACCENT_DARK))
                        .text_color(rgb(TEXT))
                        .text_size(px(14.0))
                        .w_full()
                        .flex_1()
                        .h(px(42.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .bg(rgb(CARD))
                        .px(px(12.0)),
                )
                .child(
                    view()
                        .h(px(42.0))
                        .px(px(16.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(12.0))
                        .bg(rgb(ACCENT))
                        .opacity(move || if s.search_loading.get() { 0.6_f32 } else { 1.0_f32 })
                        .active(|style| style.opacity(0.8))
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
        .child(when(
            move || s.search_loading.get() && s.search_results.get().is_empty(),
            move || loading_hint("正在搜索影视信息…"),
        ))
        .child(
            scroll().flex_1().child(
                view()
                    .px(px(18.0))
                    .pb(px(24.0))
                    .gap(px(10.0))
                    .child(when(
                        move || !s.search_searched.get(),
                        move || search_how_to(s),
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
                    .child(each(
                        move || s.search_results.get(),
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
                    )),
            ),
        )
}

fn search_how_to(s: State) -> impl IntoElement {
    view()
        .gap(px(10.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .px(px(16.0))
        .py(px(16.0))
        .child(
            text("怎么用")
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT)),
        )
        .child(
            text("输入片名搜索电影或剧集，选择季数后一键添加到 MoviePilot 自动追更。")
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(rgb(MUTED)),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap(px(8.0))
                .child(quick_search_chip(s, "三体"))
                .child(quick_search_chip(s, "沙丘"))
                .child(quick_search_chip(s, "繁花")),
        )
}

fn quick_search_chip(s: State, keyword: &'static str) -> impl IntoElement {
    view()
        .px(px(12.0))
        .py(px(7.0))
        .rounded(px(999.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(0xf9fafb))
        .active(|style| style.opacity(0.7))
        .on_press(move || {
            s.search_query.set(String::from(keyword));
            run_search(s, String::from(keyword));
        })
        .child(
            text(keyword)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ACCENT_DARK)),
        )
}

fn search_result_card(s: State, candidate: Candidate) -> impl IntoElement {
    let is_tv = candidate.media_type == "电视剧";
    let season_count = candidate
        .number_of_seasons
        .unwrap_or(1)
        .clamp(1, 30);
    let selected_season = signal(1_i64);
    let busy = signal(false);
    let feedback = signal(String::new());
    let feedback_ok = signal(true);

    let mut meta_parts: Vec<String> = Vec::new();
    if !candidate.year.trim().is_empty() {
        meta_parts.push(candidate.year.clone());
    }
    meta_parts.push(if candidate.media_type.trim().is_empty() {
        String::from("未知")
    } else {
        candidate.media_type.clone()
    });
    let vote = vote_text(candidate.vote);
    let mut meta_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            text(meta_parts.join(" · "))
                .text_size(px(11.0))
                .text_color(rgb(MUTED)),
        );
    if !vote.is_empty() {
        meta_row = meta_row.child(
            text(vote)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(AMBER)),
        );
    }

    let mut info = view()
        .flex_1()
        .gap(px(5.0))
        .child(
            text(candidate.title.clone())
                .number_of_lines(2u32)
                .text_size(px(15.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT)),
        )
        .child(meta_row);
    if !candidate.overview.trim().is_empty() {
        info = info.child(
            text(candidate.overview.clone())
                .number_of_lines(2u32)
                .text_size(px(11.0))
                .line_height(px(16.0))
                .text_color(rgb(MUTED)),
        );
    }
    if is_tv && season_count > 1 {
        info = info.child(
            view()
                .gap(px(4.0))
                .child(
                    text("选择季数")
                        .text_size(px(11.0))
                        .text_color(rgb(MUTED)),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(5.0))
                        .child(each(
                            move || (1..=season_count).collect::<Vec<i64>>(),
                            |season| season.to_string(),
                            move |season, _| {
                                let season_number = season.get();
                                view()
                                    .px(px(9.0))
                                    .py(px(5.0))
                                    .rounded(px(999.0))
                                    .border_1()
                                    .border_color(move || {
                                        if selected_season.get() == season_number {
                                            rgb(ACCENT)
                                        } else {
                                            rgb(BORDER)
                                        }
                                    })
                                    .bg(move || {
                                        if selected_season.get() == season_number {
                                            rgb(ACCENT)
                                        } else {
                                            rgb(CARD)
                                        }
                                    })
                                    .active(|style| style.opacity(0.7))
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
                        )),
                ),
        );
    }

    let candidate_for_button = candidate.clone();
    info = info
        .child(
            view()
                .pt(px(2.0))
                .child(
                    view()
                        .h(px(38.0))
                        .px(px(16.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(10.0))
                        .bg(rgb(ACCENT))
                        .opacity(move || if busy.get() { 0.55_f32 } else { 1.0_f32 })
                        .active(|style| style.opacity(0.8))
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
                                candidate_for_button.clone(),
                                season,
                                busy,
                                feedback,
                                feedback_ok,
                            );
                        })
                        .child(
                            text(move || {
                                if busy.get() {
                                    String::from("处理中…")
                                } else if is_tv && season_count > 1 {
                                    format!("订阅第 {} 季", selected_season.get())
                                } else {
                                    String::from("添加订阅")
                                }
                            })
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff)),
                        ),
                ),
        )
        .child(when(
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

    view()
        .flex_row()
        .gap(px(12.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .p(px(12.0))
        .child(poster_box(candidate.poster.as_deref(), 84.0, 126.0))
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
    view()
        .flex_1()
        .gap(px(4.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .px(px(14.0))
        .py(px(14.0))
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
    view()
        .gap(px(8.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CARD))
        .px(px(16.0))
        .py(px(14.0))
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
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(999.0))
                        .bg(rgb(ACCENT_SOFT))
                        .child(
                            text("已开启")
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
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
                .child(
                    view()
                        .py(px(6.0))
                        .active(|style| style.opacity(0.6))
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
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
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
                    .pb(px(28.0))
                    .gap(px(12.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(14.0))
                            .rounded(px(18.0))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(CARD))
                            .p(px(16.0))
                            .child(
                                view()
                                    .h(px(54.0))
                                    .w(px(54.0))
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(999.0))
                                    .bg(rgb(ACCENT))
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
                            .gap(px(10.0))
                            .child(profile_stat_card(
                                move || s.subs.get().len().to_string(),
                                "当前订阅",
                                move || s.tab.set(Tab::Subscriptions),
                            ))
                            .child(profile_stat_card(
                                move || {
                                    if s.emby_loaded.get() {
                                        s.emby_libraries.get().len().to_string()
                                    } else {
                                        String::from("浏览")
                                    }
                                },
                                move || {
                                    if s.emby_loaded.get() {
                                        String::from("可用媒体库")
                                    } else {
                                        String::from("进入 Emby 媒体库")
                                    }
                                },
                                move || {
                                    s.tab.set(Tab::Emby);
                                    if !s.emby_loaded.get() {
                                        load_emby_initial(s);
                                    }
                                },
                            )),
                    )
                    .child(
                        view()
                            .rounded(px(16.0))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(CARD))
                            .px(px(16.0))
                            .py(px(12.0))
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
                            .child(view().h(px(1.0)).w_full().bg(rgb(0xf3f4f6)))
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
                            .child(view().h(px(1.0)).w_full().bg(rgb(0xf3f4f6)))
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
                            .child(view().h(px(1.0)).w_full().bg(rgb(0xf3f4f6)))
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
                            view()
                                .gap(px(6.0))
                                .rounded(px(16.0))
                                .border_1()
                                .border_color(rgb(BORDER))
                                .bg(rgb(CARD))
                                .px(px(16.0))
                                .py(px(14.0))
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
                        view()
                            .h(px(46.0))
                            .w_full()
                            .items_center()
                            .justify_center()
                            .rounded(px(12.0))
                            .border_1()
                            .border_color(rgb(0xfecaca))
                            .bg(rgb(CARD))
                            .opacity(move || if s.logout_busy.get() { 0.55_f32 } else { 1.0_f32 })
                            .active(|style| style.opacity(0.7))
                            .on_press(move || do_logout(s))
                            .child(
                                text("退出登录")
                                    .text_size(px(14.0))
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
