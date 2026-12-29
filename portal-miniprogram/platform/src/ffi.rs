//! The WebAssembly module's interface with `runtime/nsh-mp.js`, the mini
//! program's side. Strings cross as a pointer and a length into this
//! module's memory (UTF-8); JS copies them before a call returns.
//!
//! Exports: `nsh_mp_alloc` / `nsh_mp_free` (memory for strings JS passes),
//! `nsh_mp_init` (the runner's [`crate::app!`]), `nsh_mp_start`,
//! `nsh_mp_pump`, `nsh_mp_frame`, `nsh_mp_event`, `nsh_mp_text`, `nsh_mp_states`,
//! `nsh_mp_scroll`,
//! `nsh_mp_device`. After each, what the engine made arrives through the
//! imports: `submit` per commit, `request_frame`, `schedule` (the next
//! pump, in ms; -1 for none) and `report_error`.
//!
//! Imports, module `nsh_mp`: those, `measure_text` and `log`. NSH's core
//! asks for two more, module `nsh`: `now_ms` (a monotonic clock in ms) and
//! `date_now_ms` (`Date.now()`) (NSH's `docs/dev/platforms.md`).

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, Ordering};

use nsh_core::element::{Registry, Root};

use crate::{Device, Pumped, Runtime, text::Measure};

#[link(wasm_import_module = "nsh_mp")]
unsafe extern "C" {
    #[link_name = "submit"]
    fn js_submit(json: *const u8, len: usize);
    #[link_name = "request_frame"]
    fn js_request_frame();
    #[link_name = "schedule"]
    fn js_schedule(delay_ms: f64);
    #[link_name = "report_error"]
    fn js_report_error(message: *const u8, len: usize);
    #[link_name = "measure_text"]
    fn js_measure_text(font: *const u8, font_len: usize, text: *const u8, text_len: usize) -> f64;
    #[link_name = "log"]
    fn js_log(level: u32, message: *const u8, len: usize);
}

/// Measures with the logic layer's canvas (`measure_text`).
struct HostMeasure;

impl Measure for HostMeasure {
    fn width(&self, font: &str, text: &str) -> f32 {
        // SAFETY: both ranges are live strings JS only reads during the call.
        unsafe { js_measure_text(font.as_ptr(), font.len(), text.as_ptr(), text.len()) as f32 }
    }
}

type AppData = (Vec<Registry>, Root);

/// The app data the runner registers (`nsh_mp_init`). Kept as a plain
/// static instead of thread-local storage: on some real WeChat runtimes
/// exporters are JS wrappers, and state set by one exported call must
/// always be visible to the next. The app is built eagerly in `nsh_mp_init`
/// (no boxed closure / indirect call at start).
struct AppSlot(UnsafeCell<Option<AppData>>);
// SAFETY: the Mini Program logic layer is single-threaded.
unsafe impl Sync for AppSlot {}
static APP: AppSlot = AppSlot(UnsafeCell::new(None));
static APP_SET: AtomicBool = AtomicBool::new(false);

/// One running app; the Mini Program is single-threaded.
struct RuntimeSlot(UnsafeCell<Option<Runtime<HostMeasure>>>);
// SAFETY: every access happens on the Mini Program's single logic thread.
unsafe impl Sync for RuntimeSlot {}
static RUNTIME: RuntimeSlot = RuntimeSlot(UnsafeCell::new(None));

/// The OS `nsh-mp.js` passes: 0 iOS, 1 Android, 2 macOS, 3 Windows,
/// 4 Linux (`osCode` there).
fn os_of(code: u32) -> nsh_core::platform::Os {
    use nsh_core::platform::Os;
    match code {
        1 => Os::Android,
        2 => Os::MacOs,
        3 => Os::Windows,
        4 => Os::Linux,
        _ => Os::Ios,
    }
}

/// Sets the app [`nsh_mp_start`] starts ([`crate::app!`]).
pub fn mark_stage(code: u32) {
    stage(code);
}

pub fn set_app(sets: Vec<Registry>, root: Root) -> u32 {
    // SAFETY: single-threaded Mini Program logic layer.
    unsafe { *APP.0.get() = Some((sets, root)) };
    APP_SET.store(true, Ordering::Relaxed);
    1
}

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = format!("[{}] {}", record.target(), record.args());
        // SAFETY: a live string JS only reads during the call.
        unsafe { js_log(record.level() as u32, message.as_ptr(), message.len()) };
    }

    fn flush(&self) {}
}

static LOGGER: Logger = Logger;

fn report_error(message: &str) {
    // SAFETY: a live string JS only reads during the call.
    unsafe { js_report_error(message.as_ptr(), message.len()) };
}

/// Hands what a pump made to JS.
fn deliver(pumped: Pumped) {
    for batch in pumped.batches {
        let json = batch.to_string();
        // SAFETY: a live string JS only reads during the call.
        unsafe { js_submit(json.as_ptr(), json.len()) };
    }
    for error in pumped.errors {
        report_error(&error);
    }
    if pumped.frame {
        // SAFETY: a host function without arguments.
        unsafe { js_request_frame() };
    }
    // SAFETY: a host function taking a number.
    unsafe { js_schedule(pumped.next.unwrap_or(-1.0)) };
}

pub(crate) fn pump_after_host_event() {
    for _ in 0..8 {
        with_runtime(Runtime::pump);
    }
}

fn with_runtime(f: impl FnOnce(&mut Runtime<HostMeasure>) -> Pumped) {
    // SAFETY: single-threaded Mini Program logic layer; the mutable borrow
    // ends before anything is delivered back to JS.
    let pumped = unsafe { (*RUNTIME.0.get()).as_mut().map(f) };
    if let Some(pumped) = pumped {
        deliver(pumped);
    }
}

/// Diagnostic probes for real-device export/call behavior (not used by the app UI).
static PROBE_STATE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_state() -> u32 {
    PROBE_STATE.fetch_add(1, Ordering::Relaxed) + 1
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_add(a: i32, b: i32) -> i32 {
    a + b
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe3(a: i32, b: i32, c: i32) -> i32 {
    a + b + c
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe5(a: i32, b: i32, c: i32, d: i32, e: i32) -> i32 {
    a + b + c + d + e
}

static PROBE_STAGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_stage() -> u32 {
    PROBE_STAGE.load(Ordering::Relaxed)
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_import() -> u32 {
    report_error("probe-import");
    42
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_grow(pages: u32) -> i32 {
    let prev = core::arch::wasm32::memory_grow::<0>(pages as usize);
    if prev == usize::MAX { -1 } else { prev as i32 }
}

#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_probe_alloc(kb: u32) -> u32 {
    let len = (kb as usize) * 1024;
    let v = vec![7u8; len.max(1)];
    let ok = v.len() == len && v[0] == 7 && v[v.len() - 1] == 7;
    if ok { 14 } else { 0 }
}

fn stage(code: u32) {
    PROBE_STAGE.store(code, Ordering::Relaxed);
}

/// Reads five i32 parameters from memory the Mini Program wrote.
unsafe fn read_params(params: *const i32) -> Option<[i32; 5]> {
    if params.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(params, 5) };
    Some([slice[0], slice[1], slice[2], slice[3], slice[4]])
}

/// `len` bytes of memory for a string JS passes in.
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_alloc(len: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Frees memory from [`nsh_mp_alloc`].
///
/// # Safety
///
/// `ptr` came from `nsh_mp_alloc(len)` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nsh_mp_free(ptr: *mut u8, len: usize) {
    // SAFETY: guaranteed by the caller.
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len.max(1)) });
}

fn fixed(value: i32) -> f32 {
    value as f32 / 100.0
}

/// Starts the app on a page `width` × `height` hundredths of a px; 1 if it started.
///
/// Width, height and pixel ratio cross as scaled integers: some real WeChat
/// WXWebAssembly runtimes mis-marshal `f32` parameters of exported functions.
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_start(params: *const i32) -> u32 {
    stage(1);
    let Some(values) = (unsafe { read_params(params) }) else {
        return 104;
    };
    let width = fixed(values[0]);
    let height = fixed(values[1]);
    let pixel_ratio = fixed(values[2]);
    let dark = values[3] as u32;
    let os = values[4] as u32;
    stage(2);
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let _ = log::set_logger(&LOGGER);
        log::set_max_level(log::LevelFilter::Info);
        std::panic::set_hook(Box::new(|info| {
            report_error(&format!("nsh panicked: {info}"))
        }));
    });
    stage(30);
    // Failure codes instead of only 0: some real WeChat runtimes may drop
    // JS import calls made during an export, so do not rely on report_error
    // in failure paths (it stays after the stage markers below).
    // SAFETY: single-threaded Mini Program logic layer.
    let set_flag = APP_SET.load(Ordering::Relaxed);
    let has_app = unsafe { (*APP.0.get()).is_some() };
    stage(31);
    if !has_app {
        stage(if set_flag { 101 } else { 102 });
        return if set_flag { 101 } else { 102 };
    }
    stage(32);
    let app = unsafe { (*APP.0.get()).take() };
    stage(33);
    let Some((sets, root)) = app else {
        stage(105);
        return 105;
    };
    stage(4);
    let device = Device {
        width,
        height,
        pixel_ratio,
        dark: dark != 0,
        os: os_of(os),
    };
    let Some(runtime) = Runtime::start(root, sets, device, HostMeasure) else {
        stage(103);
        return 103;
    };
    stage(5);
    // SAFETY: single-threaded; no pump is running yet.
    unsafe { *RUNTIME.0.get() = Some(runtime) };
    with_runtime(Runtime::pump);
    stage(6);
    1
}

/// Runs what is due (at the time `schedule` asked for, or after input JS
/// handled itself).
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_pump() {
    with_runtime(Runtime::pump);
}

/// A display frame (after `request_frame`).
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_frame() {
    with_runtime(Runtime::frame);
}

/// An event on view `id`, named by its prop (`onPress`).
///
/// # Safety
///
/// `name..name + len` is memory from [`nsh_mp_alloc`] holding UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nsh_mp_event(id: u32, name: *const u8, len: usize) {
    // SAFETY: guaranteed by the caller.
    let bytes = unsafe { std::slice::from_raw_parts(name, len) };
    let name = String::from_utf8_lossy(bytes).into_owned();
    with_runtime(|r| r.event(id, &name));
}

/// Input `id` reported event `name` with its whole text, after the user's
/// `count`th edit.
///
/// # Safety
///
/// Both strings are memory from [`nsh_mp_alloc`] holding UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nsh_mp_text(
    id: u32,
    name: *const u8,
    name_len: usize,
    text: *const u8,
    text_len: usize,
    count: u32,
) {
    // SAFETY: guaranteed by the caller.
    let (name, text) = unsafe {
        (
            std::slice::from_raw_parts(name, name_len),
            std::slice::from_raw_parts(text, text_len),
        )
    };
    let name = String::from_utf8_lossy(name).into_owned();
    let text = String::from_utf8_lossy(text).into_owned();
    with_runtime(|r| r.text(id, &name, text, count));
}

/// View `id` shows interaction `states` (`nsh_core::tailwind::state`).
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_states(id: u32, states: u32) {
    with_runtime(|r| r.states(id, states as u16));
}

/// Scroll view `id` scrolled to `(x, y)`.
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_scroll(id: u32, x: i32, y: i32) {
    with_runtime(|r| r.scroll(id, fixed(x), fixed(y)));
}

/// The page's size or appearance changed.
#[unsafe(no_mangle)]
pub extern "C" fn nsh_mp_device(params: *const i32) {
    let Some(values) = (unsafe { read_params(params) }) else {
        return;
    };
    let device = Device {
        width: fixed(values[0]),
        height: fixed(values[1]),
        pixel_ratio: fixed(values[2]),
        dark: values[3] != 0,
        os: os_of(values[4] as u32),
    };
    with_runtime(|r| r.set_device(device));
}
