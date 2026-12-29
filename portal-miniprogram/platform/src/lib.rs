//! A community-maintained NSH platform: Native Shell apps in WeChat mini
//! programs. It is also the worked example of NSH's platform extension
//! points (NSH's `docs/dev/platforms.md`): a backend built only on NSH's
//! public engine API, outside NSH's repository.
//!
//! How it fits together:
//!
//! - The engine ([`nsh_engine::LocalEngine`]: the core, layout, the
//!   reactive graph and the app's Rust components) runs in WebAssembly in
//!   the Mini Program's logic layer, driven by its timers ([`Runtime`]).
//! - Each commit's [`nsh_core::MountBatch`] becomes JSON operations
//!   ([`encode`]) that the runtime `runtime/nsh-mp.js` applies to a tree of
//!   plain objects and hands to the render layer with `setData`; a
//!   recursive component (`runtime/components/nsh-node`) draws each node at
//!   the frame the engine laid out.
//! - Text is measured with the host's fonts and broken into lines here
//!   ([`text`]); the render layer draws the lines where they were placed.
//! - Taps come back as `onPress` / `onPressIn` / `onPressOut` events, and
//!   scroll views report their offsets, through [`EngineControl`].
//!
//! The platform names itself `"miniprogram"` (`platform.name`,
//! [`Environment::platform`]) and reports the OS of the device WeChat
//! runs on in `platform.os` (iOS, Android, or a desktop OS in WeChat for
//! PC), a phone ([`Idiom::Phone`]).
//!
//! A runner crate (the CLI writes it) starts an app with [`app!`] and links
//! this crate for `wasm32-unknown-unknown`, where [`ffi`] exports the
//! functions `nsh-mp.js` calls.

mod anim;
pub mod canvas;
mod effects;
pub mod encode;
#[cfg(target_arch = "wasm32")]
pub mod ffi;
pub mod text;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, atomic::{AtomicU32, Ordering}};

use nsh_core::MountBatch;
use nsh_core::platform::{FetchEvent, HttpBody, HttpHead, HttpRequest};
use nsh_core::storage::{StorageBackend, StorageChange};
use nsh_engine::{FetchEvents, FetchTask, Network};
use nsh_core::{
    EventKind, EventPayload, Points, Size,
    element::{Registry, Root},
    geometry::point,
    platform::{ColorScheme, Idiom, Os},
};
use nsh_engine::{App, EngineConfig, EngineControl, Environment, LocalEngine, MountSink};
use serde_json::Value;

use crate::text::{Measure, MiniProgramTextEngine};

/// The name this platform reports in `platform.name` and is selected with
/// (`nsh run --target miniprogram`).
pub const PLATFORM_NAME: &str = "miniprogram";

/// What the Mini Program reports about the device at start
/// (`wx.getWindowInfo()`, `wx.getAppBaseInfo()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Device {
    /// The page's size in px (points).
    pub width: f32,
    /// The page's height.
    pub height: f32,
    /// Device pixels per px.
    pub pixel_ratio: f32,
    /// The system shows dark mode.
    pub dark: bool,
    /// The OS WeChat runs on (`wx.getDeviceInfo().platform`).
    pub os: Os,
}

impl Default for Device {
    fn default() -> Self {
        Device {
            width: 375.0,
            height: 667.0,
            pixel_ratio: 2.0,
            dark: false,
            os: Os::Ios,
        }
    }
}

impl Device {
    /// The environment the engine runs the app in.
    pub fn environment(&self) -> Environment {
        Environment {
            window: Size::new(Points(self.width), Points(self.height)),
            color_scheme: match self.dark {
                true => ColorScheme::Dark,
                false => ColorScheme::Light,
            },
            pixel_ratio: self.pixel_ratio,
            os: self.os,
            platform: Some(PLATFORM_NAME),
            idiom: Idiom::Phone,
            ..Environment::default()
        }
    }
}

/// What the engine hands the Mini Program between two pumps.
#[derive(Default)]
struct Outbox {
    /// Each commit's operations ([`encode::batch`]), in order.
    batches: Vec<Value>,
    /// The engine asked for a display frame.
    frame: bool,
    /// Errors of the app, as text.
    errors: Vec<String>,
    /// The native animation graph, which the batches drive.
    anim: anim::Anim,
}

/// The engine's [`MountSink`]: encodes each commit into the outbox.
struct Sink(Arc<Mutex<Outbox>>);

impl MountSink for Sink {
    fn submit(&self, batch: MountBatch) {
        let mut outbox = self.0.lock().unwrap_or_else(|e| e.into_inner());
        for item in &batch.items {
            outbox.anim.apply(item);
            if encode::item(item).is_none() && !animation(item) {
                skipped(item);
            }
        }
        let mut ops = encode::batch(&batch);
        // Bound properties follow the styles just set.
        let animated = outbox.anim.outputs();
        if let Some(list) = ops.as_array_mut() {
            list.extend(animated);
            if !list.is_empty() {
                outbox.batches.push(ops);
            }
        }
    }

    fn request_frame(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).frame = true;
    }

    fn report_error(&self, message: &str) {
        log::error!("{message}");
        let mut outbox = self.0.lock().unwrap_or_else(|e| e.into_inner());
        outbox.errors.push(message.to_owned());
    }
}

/// Items the animation graph takes ([`anim::Anim`]).
fn animation(item: &nsh_core::MountItem) -> bool {
    use nsh_core::MountItem as M;
    matches!(
        item,
        M::Animation(_) | M::AnimationBindings { .. } | M::Gestures { .. } | M::StickyCells { .. }
    )
}

/// Logs each kind of mount item this platform does not show yet, once:
/// what an app uses that the Mini Program leaves out.
fn skipped(item: &nsh_core::MountItem) {
    use std::{collections::HashSet, sync::OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let debug = format!("{item:?}");
    let kind = debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_owned();
    let mut seen = SEEN
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if seen.insert(kind.clone()) {
        log::info!("not shown on this platform yet: MountItem::{kind}");
    }
}

/// What a pump leaves for the Mini Program to do.
#[derive(Debug, Default, PartialEq)]
pub struct Pumped {
    /// The operations of the commits it made, one array per commit.
    pub batches: Vec<Value>,
    /// Call [`Runtime::frame`] at the next display frame.
    pub frame: bool,
    /// Pump again in this many milliseconds (`None`: only on input).
    pub next: Option<f64>,
    /// Errors of the app to show.
    pub errors: Vec<String>,
}

/// One running app: the engine, its input and what it committed.
pub struct Runtime<M: Measure + 'static> {
    engine: LocalEngine<MiniProgramTextEngine<M>>,
    control: EngineControl,
    outbox: Arc<Mutex<Outbox>>,
}

impl<M: Measure + 'static> Runtime<M> {
    /// Starts `root` with `ui_sets` (`nsh/base` and the app's) on `device`,
    /// measuring text with `measure`; `None` if the app could not start
    /// (the reason is in the log).
    pub fn start(root: Root, ui_sets: Vec<Registry>, device: Device, measure: M) -> Option<Self> {
        let outbox = Arc::new(Mutex::new(Outbox::default()));
        let config = EngineConfig {
            viewport: Size::new(Points(device.width), Points(device.height)),
            environment: device.environment(),
            // NSH draws no header: the Mini Program's navigation bar is the
            // system's, and a page's `header` slot sits at its top.
            header_heights: nsh_core::NO_NATIVE_HEADER,
            ui_sets,
            network: Some(std::sync::Arc::new(WxNetwork)),
            storage: Some(std::sync::Arc::new(WxStorage)),
            ..EngineConfig::new(App::Rust(root))
        };
        let engine = LocalEngine::start(
            config,
            MiniProgramTextEngine::new(measure),
            Sink(outbox.clone()),
        )?;
        let control = engine.control();
        Some(Runtime {
            engine,
            control,
            outbox,
        })
    }

    /// Runs what is due and returns what the commits made.
    pub fn pump(&mut self) -> Pumped {
        let deadline = self.engine.pump();
        let mut outbox = self.outbox.lock().unwrap_or_else(|e| e.into_inner());
        let finished = outbox.anim.finished();
        if !finished.is_empty() {
            self.control.animations_finished(finished);
        }
        let animating = outbox.anim.animating();
        Pumped {
            batches: std::mem::take(&mut outbox.batches),
            frame: std::mem::take(&mut outbox.frame) || animating,
            next: deadline.map(|at| {
                at.saturating_duration_since(nsh_core::time::Instant::now())
                    .as_secs_f64()
                    * 1000.0
            }),
            errors: std::mem::take(&mut outbox.errors),
        }
    }

    /// A display frame (asked for with [`Pumped::frame`]).
    pub fn frame(&mut self) -> Pumped {
        {
            let mut outbox = self.outbox.lock().unwrap_or_else(|e| e.into_inner());
            if outbox.anim.animating() {
                outbox.anim.tick();
                let ops = outbox.anim.outputs();
                if !ops.is_empty() {
                    outbox.batches.push(Value::Array(ops));
                }
            }
        }
        self.control.frame();
        self.pump()
    }

    /// The user's finger on view `id`: `kind` is `onPress`, `onPressIn`,
    /// `onPressOut` or `onLongPress` ([`EventKind::from_prop`]).
    pub fn event(&mut self, id: u32, kind: &str) -> Pumped {
        if let Some(kind) = EventKind::from_prop(kind) {
            self.control.dispatch_event(id, kind, EventPayload::None);
        } else {
            log::warn!("unknown event {kind}");
        }
        self.pump()
    }

    /// Input `id` reported `kind` (`onChangeText`, `onSubmitEditing`) with
    /// its whole `text`, after its `count`th edit by the user.
    pub fn text(&mut self, id: u32, kind: &str, text: String, count: u32) -> Pumped {
        match EventKind::from_prop(kind) {
            Some(kind) => self
                .control
                .dispatch_event(id, kind, EventPayload::Text { text, count }),
            None => log::warn!("unknown event {kind}"),
        }
        self.pump()
    }

    /// The interaction states of view `id` the core tracks
    /// ([`nsh_core::MountItem::TrackStates`], `nsh_core::tailwind::state`
    /// bits): pressed, focused.
    pub fn states(&mut self, id: u32, states: u16) -> Pumped {
        self.control.set_states(id, states);
        self.pump()
    }

    /// Scroll view `id` is at `(x, y)`.
    pub fn scroll(&mut self, id: u32, x: f32, y: f32) -> Pumped {
        let offset = point(Points(x), Points(y));
        {
            let mut outbox = self.outbox.lock().unwrap_or_else(|e| e.into_inner());
            if outbox.anim.scrolled(id, offset) {
                let ops = outbox.anim.outputs();
                if !ops.is_empty() {
                    outbox.batches.push(Value::Array(ops));
                }
            }
        }
        self.control.scroll(id, offset, 0);
        self.pump()
    }

    /// The page changed size or appearance.
    pub fn set_device(&mut self, device: Device) -> Pumped {
        self.control
            .resize(Size::new(Points(device.width), Points(device.height)));
        self.control.set_environment(device.environment());
        self.pump()
    }
}

/// Makes the runner a Mini Program's runtime of a Rust app: `$sets` are
/// its UI sets (`nsh/base` and the app's, a `Vec<Registry>`) and `$root`
/// its root (a [`Root`]), as NSH's generated crate `nsh_rust_app` gives
/// them:
///
/// ```ignore
/// nsh_platform_miniprogram::app!(nsh_rust_app::ui_sets(), nsh_rust_app::root());
/// ```
#[macro_export]
macro_rules! app {
    ($sets:expr, $root:expr) => {
        /// Registers the app (`nsh-mp.js` calls it before starting).
        #[cfg(target_arch = "wasm32")]
        #[unsafe(no_mangle)]
        pub extern "C" fn nsh_mp_init() -> u32 {
            $crate::ffi::mark_stage(20);
            let sets = $sets;
            $crate::ffi::mark_stage(21);
            let root = $root;
            $crate::ffi::mark_stage(22);
            $crate::ffi::set_app(sets, root)
        }
    };
}


// ---------- Mini Program host services: network and storage ----------

#[link(wasm_import_module = "nsh_mp")]
unsafe extern "C" {
    fn http_start(
        id: u32,
        method_ptr: *const u8,
        method_len: usize,
        url_ptr: *const u8,
        url_len: usize,
        headers_ptr: *const u8,
        headers_len: usize,
        body_ptr: *const u8,
        body_len: usize,
        follow: u32,
    );
    fn http_cancel(id: u32);
    fn storage_write(
        op: u32,
        key_ptr: *const u8,
        key_len: usize,
        value_ptr: *const u8,
        value_len: usize,
    );
}

struct WxNetwork;

impl Network for WxNetwork {
    fn fetch(&self, request: HttpRequest, events: FetchEvents) -> Box<dyn FetchTask> {
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        http_tasks()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id, events);
        let headers = serde_json::to_string(&request.headers).unwrap_or_else(|_| "[]".into());
        let body = match request.body {
            HttpBody::Bytes(bytes) => bytes,
            _ => Vec::new(),
        };
        let method = request.method;
        let url = request.url;
        // SAFETY: all slices are live for the call; JS copies what it reads.
        unsafe {
            http_start(
                id,
                method.as_ptr(),
                method.len(),
                url.as_ptr(),
                url.len(),
                headers.as_ptr(),
                headers.len(),
                body.as_ptr(),
                body.len(),
                u32::from(request.follow_redirects),
            );
        }
        Box::new(WxFetchTask { id })
    }
}

struct WxFetchTask {
    id: u32,
}

impl FetchTask for WxFetchTask {
    fn send(&mut self, _chunk: Vec<u8>) {}
    fn finish(&mut self) {}
    fn pause(&mut self, _paused: bool) {}
    fn cancel(self: Box<Self>) {
        // SAFETY: a host function taking a number.
        unsafe { http_cancel(self.id) };
        http_tasks()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.id);
    }
}

fn http_tasks() -> &'static Mutex<HashMap<u32, FetchEvents>> {
    static TASKS: OnceLock<Mutex<HashMap<u32, FetchEvents>>> = OnceLock::new();
    TASKS.get_or_init(Default::default)
}

/// Sets the storage loaded from the Mini Program before the app starts.
pub fn set_initial_storage(json: &str) {
    let entries = serde_json::from_str::<BTreeMap<String, String>>(json).unwrap_or_default();
    INITIAL_STORAGE.with(|slot| *slot.borrow_mut() = Some(entries));
}

thread_local! {
    static INITIAL_STORAGE: std::cell::RefCell<Option<BTreeMap<String, String>>> =
        const { std::cell::RefCell::new(None) };
    static STORAGE_LOADED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct WxStorage;

impl StorageBackend for WxStorage {
    fn load(&self) -> Result<BTreeMap<String, String>, String> {
        let first = !STORAGE_LOADED.with(|loaded| loaded.replace(true));
        if !first {
            return Ok(BTreeMap::new());
        }
        Ok(INITIAL_STORAGE.with(|slot| slot.borrow_mut().take().unwrap_or_default()))
    }

    fn write(&self, change: StorageChange) {
        let (op, key, value) = match change {
            StorageChange::Set(key, value) => (0u32, key, value),
            StorageChange::Remove(key) => (1u32, key, String::new()),
            StorageChange::Clear => (2u32, String::new(), String::new()),
        };
        // SAFETY: both strings are live for the call; JS copies what it reads.
        unsafe {
            storage_write(
                op,
                key.as_ptr(),
                key.len(),
                value.as_ptr(),
                value.len(),
            );
        }
    }
}

/// Receives a completed Mini Program HTTP request.
///
/// # Safety
/// Each pointer and length must identify a live buffer allocated by
/// `nsh_mp_alloc`. The JS caller frees those buffers after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nsh_mp_http_done(
    id: u32,
    ok: u32,
    status: u32,
    url_ptr: *const u8,
    url_len: usize,
    headers_ptr: *const u8,
    headers_len: usize,
    body_ptr: *const u8,
    body_len: usize,
    error_ptr: *const u8,
    error_len: usize,
) {
    let mut events = http_tasks()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&id);
    if ok != 0 {
        let url = std::str::from_utf8(unsafe { std::slice::from_raw_parts(url_ptr, url_len) })
            .unwrap_or_default()
            .to_owned();
        let headers_json =
            std::str::from_utf8(unsafe { std::slice::from_raw_parts(headers_ptr, headers_len) })
                .unwrap_or("[]");
        let headers: Vec<(String, String)> =
            serde_json::from_str(headers_json).unwrap_or_default();
        let body = unsafe { std::slice::from_raw_parts(body_ptr, body_len) }.to_vec();
        let mut head = HttpHead::default();
        head.status = status as u16;
        head.url = url;
        head.headers = headers;
        if let Some(events) = events.as_mut() {
            events(FetchEvent::Head(head));
            events(FetchEvent::Data(body));
            events(FetchEvent::End);
        }
    } else {
        let message = std::str::from_utf8(unsafe { std::slice::from_raw_parts(error_ptr, error_len) })
            .unwrap_or("network request failed")
            .to_owned();
        if let Some(events) = events.as_mut() {
            events(FetchEvent::Failed(message));
        }
    }
    drop(events);
    #[cfg(target_arch = "wasm32")]
    crate::ffi::pump_after_host_event();
}

/// Receives the Mini Program's stored app data before start.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nsh_mp_set_storage(ptr: *const u8, len: usize) {
    let text = unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)) }.unwrap_or("");
    set_initial_storage(text);
}

#[cfg(test)]
mod tests {
    use nsh_core::prelude::*;

    use super::*;
    use crate::text::ApproxMeasure;

    #[component]
    fn Counter() -> impl IntoElement {
        let count = signal(0);
        view()
            .test_id("button")
            .bg(rgb(0x2563eb))
            .on_press(move || count.update(|n| *n += 1))
            .child(text(move || format!("Count {}", count.get())))
    }

    /// The text ops' runs, in order.
    fn texts(pumped: &Pumped) -> Vec<String> {
        pumped
            .batches
            .iter()
            .flat_map(|b| b.as_array().unwrap().clone())
            .filter(|op| op[0] == "t")
            .flat_map(|op| {
                op[2]["runs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l[0].as_str().unwrap().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn an_app_renders_and_answers_presses() {
        let mut runtime = Runtime::start(
            Root::of::<Counter>(),
            Vec::new(),
            Device::default(),
            ApproxMeasure,
        )
        .unwrap();
        let first = runtime.pump();
        assert_eq!(texts(&first), ["Count 0"]);
        let ops: Vec<Value> = first
            .batches
            .iter()
            .flat_map(|b| b.as_array().unwrap().clone())
            .collect();
        // The button reports presses, and has its background.
        let button = ops
            .iter()
            .find(|op| op[0] == "e" && op[2].as_u64().unwrap() & 1 == 1)
            .map(|op| op[1].as_u64().unwrap() as u32)
            .expect("a view reporting presses");
        assert!(ops.iter().any(|op| op[0] == "s"
            && op[1] == button
            && op[2] == "background-color:rgb(37,99,235);"));
        let pressed = runtime.event(button, "onPress");
        assert_eq!(texts(&pressed), ["Count 1"]);
    }

    #[test]
    fn the_platform_reports_its_own_name() {
        let environment = Device::default().environment();
        assert_eq!(environment.platform_name(), "miniprogram");
        assert_eq!(environment.os, Os::Ios);
        assert!(!environment.desktop());
        let android = Device {
            os: Os::Android,
            ..Device::default()
        }
        .environment();
        assert_eq!(android.os.name(), "android");
        assert_eq!(android.platform_name(), "miniprogram");
    }
}
