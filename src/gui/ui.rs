//! The egui look and window logic (the same look as gta6-ps5-to-victory).
//!
//! The window is built like this: a header, numbered step cards (each with a file or folder and a
//! "Choose..." button), an optional warning banner, one big Convert button, a result card, and the
//! detailed log behind "Show details". The conversion runs on a background thread.
//!
//! VTM_TEST (a JSON file) drives the window without a person, for the automated tests and the
//! README screenshots: scripted dialog answers, screenshots, and a report.

#![allow(dead_code)]

pub use eframe::egui::Color32;
use eframe::egui::{
    self, Align, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Layout, Margin, RichText, Stroke, Vec2,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::Arc;

// ---------------------------------------------------------------------------------------------
// Colors
// ---------------------------------------------------------------------------------------------
pub const BG: Color32 = Color32::from_rgb(0x0E, 0x11, 0x16);
pub const CARD: Color32 = Color32::from_rgb(0x16, 0x1A, 0x22);
pub const CARD_LINE: Color32 = Color32::from_rgb(0x25, 0x2B, 0x37);
pub const DONE_LINE: Color32 = Color32::from_rgb(0x2D, 0x6A, 0x4D);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE9, 0xEF);
pub const TITLE: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xFA);
pub const MUTED: Color32 = Color32::from_rgb(0x8B, 0x95, 0xA5);
pub const FIELD: Color32 = Color32::from_rgb(0x0F, 0x12, 0x18);
pub const ACCENT: Color32 = Color32::from_rgb(0x5B, 0x6C, 0xFF);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x6E, 0x7E, 0xFF);
pub const GREEN: Color32 = Color32::from_rgb(0x22, 0x89, 0x5A);
pub const OK_BG: Color32 = Color32::from_rgb(0x11, 0x24, 0x1B);
pub const OK_LINE: Color32 = Color32::from_rgb(0x1F, 0x6B, 0x47);
pub const OK_TEXT: Color32 = Color32::from_rgb(0x7C, 0xE3, 0xAE);
pub const ERR_BG: Color32 = Color32::from_rgb(0x2A, 0x15, 0x17);
pub const ERR_LINE: Color32 = Color32::from_rgb(0x7A, 0x2F, 0x36);
pub const ERR_TEXT: Color32 = Color32::from_rgb(0xFF, 0x9A, 0xA2);
pub const WARN_BG: Color32 = Color32::from_rgb(0x2A, 0x21, 0x12);
pub const WARN_LINE: Color32 = Color32::from_rgb(0x7A, 0x5A, 0x1A);
pub const WARN_TITLE: Color32 = Color32::from_rgb(0xFF, 0xCF, 0x70);
pub const WARN_TEXT: Color32 = Color32::from_rgb(0xE9, 0xC8, 0x8A);
pub const LINK: Color32 = Color32::from_rgb(0x8F, 0xB0, 0xFF);
pub const X_URL: &str = "https://x.com/BusiNoam";
pub const REPO_URL: &str = "https://github.com/Noamb15/gta6-victory-to-mandy";
pub const KOFI_URL: &str = "https://ko-fi.com/noamb15";

/// Opens a web page in the default browser (the standard Windows way, with a fallback).
/// With VTM_OPEN_LOG set (tests), the address is written to that file instead.
pub fn open_url(url: &str) {
    if let Some(log) = std::env::var_os("VTM_OPEN_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "{}", url);
        }
        return;
    }
    if !shell_open(url) {
        let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    }
}

/// Opens the file's folder in File Explorer with the file selected.
/// Explorer needs exactly `/select,"C:\path\file.zip"`: the normal argument quoting would wrap the whole
/// `/select,...` in quotes when the path has spaces, and Explorer then ignores it and opens Documents.
pub fn reveal_in_explorer(path: &Path) {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let file = full.to_string_lossy().replace('/', "\\");
    if let Some(log) = std::env::var_os("VTM_OPEN_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
            let _ = writeln!(f, "explorer /select,\"{}\"", file);
        }
    }
    if full.is_dir() {
        if shell_open(&file) {
            return;
        }
    }
    if full.is_file() {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            if std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file)).spawn().is_ok() {
                return;
            }
        }
    }
    // the file is gone (or Explorer can't start): open its folder instead
    if let Some(dir) = full.parent() {
        shell_open(&dir.to_string_lossy().replace('/', "\\"));
    }
}

#[cfg(windows)]
fn shell_open(url: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(hwnd: *mut core::ffi::c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    }
    let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (op, file) = (wide("open"), wide(url));
    // SW_SHOWNORMAL = 1; a result above 32 means success
    unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) > 32 }
}

#[cfg(not(windows))]
fn shell_open(_url: &str) -> bool {
    false
}

pub fn black(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("black".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

// ---------------------------------------------------------------------------------------------
// Settings (a JSON file in %LOCALAPPDATA%\gta6-victory-to-mandy)
// ---------------------------------------------------------------------------------------------
pub struct Settings {
    path: PathBuf,
    pub map: serde_json::Map<String, serde_json::Value>,
}

impl Settings {
    pub fn load(name: &str) -> Self {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        let path = base.join("gta6-victory-to-mandy").join(name);
        let map = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        Settings { path, map }
    }
    pub fn get(&self, k: &str) -> String {
        self.map.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
    }
    pub fn set(&mut self, k: &str, v: &str) {
        self.map.insert(k.to_string(), serde_json::Value::String(v.to_string()));
        if let Some(d) = self.path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&self.path, serde_json::to_vec(&self.map).unwrap_or_default());
    }
}

pub fn downloads() -> String {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads").to_string_lossy().to_string()).unwrap_or_default()
}

pub fn norm(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\")
}

pub fn dir_of(p: &str) -> String {
    Path::new(p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Dialogs: real ones, or scripted answers in test mode
// ---------------------------------------------------------------------------------------------
#[derive(Default)]
pub struct TestScript {
    pub open: Vec<String>,
    pub folder: Vec<String>,
    pub save: Vec<String>,
    pub drop: Vec<String>,
    pub shots_dir: Option<String>,
    pub prefix: String,
    pub report: Option<String>,
    pub stay_open: bool,
    /// choices to pick before anything else (index of the choice for each option card)
    pub options: Vec<usize>,
    pub asked: Vec<String>,
    pub warnings: Vec<String>,
}

impl TestScript {
    fn from_env() -> Option<Self> {
        let p = std::env::var_os("VTM_TEST")?;
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        let list = |k: &str| -> Vec<String> {
            v.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        Some(TestScript {
            open: list("open"),
            folder: list("folder"),
            save: list("save"),
            drop: list("drop"),
            shots_dir: s("shots_dir"),
            prefix: s("prefix").unwrap_or_default(),
            report: s("report"),
            stay_open: v.get("stay_open").and_then(|x| x.as_bool()).unwrap_or(false),
            options: v.get("options").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default(),
            ..Default::default()
        })
    }
}

pub struct Dialogs {
    pub test: Option<TestScript>,
    /// The app window. Every file window and message is attached to it, so it always opens in front of the
    /// app (and the app can't cover it while it waits for an answer).
    pub parent: Option<Parent>,
}

/// The app window's handle, for attaching file windows and messages to it. Kept as a plain number so it can
/// go to the thread a file window runs on.
#[derive(Clone, Copy)]
pub struct Parent {
    hwnd: std::num::NonZeroIsize,
}

impl Parent {
    pub fn of(frame: &eframe::Frame) -> Option<Parent> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match frame.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(Parent { hwnd: h.hwnd }),
            _ => None,
        }
    }
}

impl raw_window_handle::HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let raw = raw_window_handle::RawWindowHandle::Win32(raw_window_handle::Win32WindowHandle::new(self.hwnd));
        // Safety: the app window lives as long as the app, and dialogs only open while it runs.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) })
    }
}

impl raw_window_handle::HasDisplayHandle for Parent {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
}

/// Runs `f` (a file window or message) on a fresh thread, and keeps handling this thread's window messages
/// until it's done.
///
/// Why: a Windows file window lists big folders like Downloads in the background, and needs the thread it runs
/// on to be set up just for it. The app's own main thread isn't, so in Downloads the file window could stay on
/// "Working on it..." forever. On its own thread (rfd sets COM up there), it works like in any other program.
/// The app window keeps working meanwhile: it stays disabled behind the file window, as with any file window.
fn on_own_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    loop {
        match rx.try_recv() {
            Ok(v) => {
                let _ = worker.join();
                return Some(v);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                let _ = worker.join();
                return None; // the file window failed: treat it like Cancel
            }
            Err(mpsc::TryRecvError::Empty) => pump_messages(),
        }
    }
}

/// Waits a moment for window messages and handles the ones that came (what a file window does for its owner).
/// At most a batch at a time, so the caller can check for the answer in between.
#[cfg(windows)]
fn pump_messages() {
    use windows_sys::Win32::Graphics::Gdi::ValidateRect;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MsgWaitForMultipleObjects, PeekMessageW, PostQuitMessage, TranslateMessage, MSG, PM_REMOVE,
        QS_ALLINPUT, WM_PAINT, WM_QUIT,
    };
    unsafe {
        MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 30, QS_ALLINPUT);
        let mut msg: MSG = std::mem::zeroed();
        let mut handled = 0;
        while handled < 64 && PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            handled += 1;
            if msg.message == WM_QUIT {
                PostQuitMessage(msg.wParam as i32); // leave it for the app's own loop
                return;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == WM_PAINT && !msg.hwnd.is_null() {
                // The app can't draw while it waits for the file window (it's in the middle of a step), so its
                // window would ask to be painted again and again. Mark it painted: the app redraws itself as
                // soon as the file window closes.
                ValidateRect(msg.hwnd, std::ptr::null());
            }
        }
    }
}

#[cfg(not(windows))]
fn pump_messages() {
    std::thread::sleep(std::time::Duration::from_millis(30));
}

fn first_word(title: &str) -> String {
    title.split(':').next().unwrap_or(title).to_string()
}

/// A file window attached to the app window (built on the thread it runs on).
fn file_dialog(parent: Option<Parent>, title: &str, start: &str) -> rfd::FileDialog {
    let mut d = rfd::FileDialog::new().set_title(title);
    if let Some(p) = &parent {
        d = d.set_parent(p);
    }
    if !start.is_empty() && Path::new(start).is_dir() {
        d = d.set_directory(start);
    }
    d
}

impl Dialogs {
    pub fn open_zip(&mut self, title: &str, start: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(first_word(title));
            return (!t.open.is_empty()).then(|| t.open.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start) = (self.parent, title.to_string(), start.to_string());
        on_own_thread(move || {
            file_dialog(parent, &title, &start).add_filter("Zip files", &["zip"]).add_filter("All files", &["*"]).pick_file()
        })
        .flatten()
        .map(|p| norm(&p))
    }
    pub fn folder(&mut self, title: &str, start: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(format!("{} [folder, starts in {}]", first_word(title), Path::new(start).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or("-".into())));
            return (!t.folder.is_empty()).then(|| t.folder.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start) = (self.parent, title.to_string(), start.to_string());
        on_own_thread(move || file_dialog(parent, &title, &start).pick_folder()).flatten().map(|p| norm(&p))
    }
    pub fn save_zip(&mut self, title: &str, start_dir: &str, file_name: &str) -> Option<String> {
        if let Some(t) = &mut self.test {
            t.asked.push(format!("{} [save as {}]", first_word(title), file_name));
            return (!t.save.is_empty()).then(|| t.save.remove(0)).filter(|s| !s.is_empty()).map(|s| norm(Path::new(&s)));
        }
        let (parent, title, start, name) = (self.parent, title.to_string(), start_dir.to_string(), file_name.to_string());
        on_own_thread(move || file_dialog(parent, &title, &start).add_filter("Zip files", &["zip"]).set_file_name(&name).save_file())
            .flatten()
            .map(|p| {
                let s = norm(&p);
                if s.to_lowercase().ends_with(".zip") { s } else { format!("{}.zip", s) }
            })
    }
    pub fn warn(&mut self, title: &str, text: &str) {
        if let Some(t) = &mut self.test {
            t.warnings.push(text.lines().next().unwrap_or("").to_string());
            return;
        }
        let (parent, title, text) = (self.parent, title.to_string(), text.to_string());
        on_own_thread(move || {
            let mut m = rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(&title).set_description(&text).set_buttons(rfd::MessageButtons::Ok);
            if let Some(p) = &parent {
                m = m.set_parent(p);
            }
            m.show();
        });
    }
}

// ---------------------------------------------------------------------------------------------
// What each app supplies
// ---------------------------------------------------------------------------------------------
pub struct Look {
    pub window_title: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub chip: &'static str,
    /// a note at the top: title, text, and whether it is a warning (amber) or good news (green)
    pub banner: Option<(&'static str, &'static str, bool)>,
    pub go_text: &'static str,
    pub steps: Vec<(&'static str, &'static str)>,
    /// choice cards shown above the steps: (title, hint, the choices)
    pub options: Vec<(&'static str, &'static str, Vec<&'static str>)>,
    /// 64x64 RGBA pixels for the window's title bar icon
    pub icon: &'static [u8],
    pub theme: Theme,
}

/// One app's look: its artwork (embedded PNGs) and colors.
#[derive(Clone, Copy)]
pub struct Theme {
    pub background: &'static [u8],
    pub header: &'static [u8],
    pub card: Color32,
    pub card_line: Color32,
    pub done_line: Color32,
    pub badge: Color32,
    pub done_badge: Color32,
    pub field: Color32,
    pub field_line: Color32,
    pub button: Color32,
    pub button_line: Color32,
    /// the Convert button's gradient (left, right)
    pub go: (Color32, Color32),
    /// the direction chip: fill, outline, text
    pub chip: (Color32, Color32, Color32),
    pub subtitle: Color32,
    pub hint: Color32,
    pub link: Color32,
    pub footer: Color32,
}

/// A finished conversion: (zip, saves converted, skipped slots).
pub type Done = (PathBuf, usize, Vec<String>);
pub type Job = Box<dyn FnOnce(&mut dyn FnMut(&str)) -> victory_to_mandy::Result<Done> + Send>;

pub trait Converter {
    fn look(&self) -> Look;
    /// The text shown in each step's field ("" = not chosen yet).
    fn values(&self) -> Vec<String>;
    /// Opens the dialog for step `i`. True when something was chosen.
    fn choose(&mut self, i: usize, d: &mut Dialogs) -> bool;
    /// The questions asked when the window opens.
    fn first_run(&mut self, d: &mut Dialogs) -> bool;
    fn on_drop(&mut self, path: &str, d: &mut Dialogs);
    /// None when everything is chosen, otherwise what is missing.
    fn ready(&self) -> Option<String>;
    fn job(&self) -> Job;
    /// The result card's title and its "Next" lines (text, bold).
    fn success(&self, done: &Done) -> (String, Vec<(String, bool, Option<Color32>)>);
    /// The picked choice of option card `i` (see Look::options).
    fn option(&self, _i: usize) -> usize {
        0
    }
    fn set_option(&mut self, _i: usize, _choice: usize) {}
}

enum Msg {
    Log(String),
    Done(Result<Done, String>),
}

enum Outcome {
    Ok { title: String, path: String, next: Vec<(String, bool, Option<Color32>)> },
    Err(String),
}

enum Shot {
    Idle,
    Opened,
    Chosen,
    Running,
    Done,
    Finished,
}

pub struct Shell<C: Converter> {
    conv: C,
    dialogs: Dialogs,
    look: Look,
    frames: u64,
    first_run_done: bool,
    rx: Option<mpsc::Receiver<Msg>>,
    log: String,
    show_log: bool,
    outcome: Option<Outcome>,
    out_path: Option<PathBuf>,
    shot: Shot,
    shot_rx: Option<mpsc::Receiver<()>>,
    tex: Option<Textures>,
}

impl<C: Converter> Shell<C> {
    pub fn new(mut conv: C) -> Self {
        let look = conv.look();
        let test = TestScript::from_env();
        if let Some(t) = &test {
            for (i, &c) in t.options.iter().enumerate() {
                conv.set_option(i, c);
            }
        }
        let shot = if test.as_ref().and_then(|t| t.shots_dir.as_ref()).is_some() { Shot::Opened } else { Shot::Idle };
        Shell {
            conv,
            dialogs: Dialogs { test, parent: None },
            look,
            frames: 0,
            first_run_done: false,
            rx: None,
            log: String::new(),
            show_log: false,
            outcome: None,
            out_path: None,
            shot,
            shot_rx: None,
            tex: None,
        }
    }

    fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.busy() {
            return;
        }
        if let Some(missing) = self.conv.ready() {
            self.dialogs.warn(self.look.window_title, &missing);
            return;
        }
        self.outcome = None;
        self.log.clear();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let job = self.conv.job();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            let mut log = move |s: &str| {
                let _ = tx2.send(Msg::Log(s.to_string()));
                ctx2.request_repaint();
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut log)));
            let msg = match r {
                Ok(Ok(d)) => Ok(d),
                Ok(Err(e)) => Err(if e.is_user() { e.to_string() } else { format!("Something went wrong: {}", e) }),
                Err(_) => Err("Something went wrong (internal error).".to_string()),
            };
            let _ = tx.send(Msg::Done(msg));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut finished = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Log(s) => {
                    self.log.push_str(&s);
                    self.log.push('\n');
                }
                Msg::Done(r) => finished = Some(r),
            }
        }
        if let Some(r) = finished {
            self.rx = None;
            match r {
                Ok(d) => {
                    let (title, next) = self.conv.success(&d);
                    self.out_path = Some(d.0.clone());
                    self.outcome = Some(Outcome::Ok { title, path: norm(&d.0), next });
                }
                Err(e) => {
                    self.out_path = None;
                    self.outcome = Some(Outcome::Err(e));
                    self.show_log = true;
                }
            }
        }
    }

    fn open_folder(&self) {
        if let Some(p) = &self.out_path {
            reveal_in_explorer(p);
        }
    }

    fn write_report(&self) {
        let Some(t) = &self.dialogs.test else { return };
        let Some(report) = &t.report else { return };
        let (title, path) = match &self.outcome {
            Some(Outcome::Ok { title, path, .. }) => (title.clone(), path.clone()),
            Some(Outcome::Err(e)) => ("Couldn't convert".to_string(), e.clone()),
            None => (String::new(), String::new()),
        };
        let v = serde_json::json!({
            "asked": t.asked, "warnings": t.warnings, "result_title": title, "result_path": path,
            "zip_written": self.out_path.as_ref().map(|p| p.exists()).unwrap_or(false),
            "values": self.conv.values(), "log": self.log,
        });
        let _ = std::fs::write(report, serde_json::to_vec_pretty(&v).unwrap_or_default());
    }

    fn screenshot(&mut self, ctx: &egui::Context, name: &str) {
        let Some(dir) = self.dialogs.test.as_ref().and_then(|t| t.shots_dir.clone()) else { return };
        let file = PathBuf::from(dir).join(format!("{}{}", self.dialogs.test.as_ref().unwrap().prefix, name));
        let (tx, rx) = mpsc::channel();
        self.shot_rx = Some(rx);
        let ctx2 = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
            let _ = save_png(&file, &img);
            let _ = tx.send(());
            ctx2.request_repaint();
        })));
    }

    /// Test mode: the scripted steps, one per frame once the window has settled.
    fn drive_test(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.shot_rx {
            if rx.try_recv().is_err() {
                ctx.request_repaint();
                return;
            }
            self.shot_rx = None;
        }
        ctx.request_repaint();
        if self.frames < 8 {
            return;
        }
        if self.dialogs.test.as_ref().map(|t| t.stay_open).unwrap_or(false) {
            // test: use the scripted answers once (converts if they're all there), then keep the window open
            // for real mouse clicks
            if !self.first_run_done {
                self.first_run_done = true;
                if self.conv.first_run(&mut self.dialogs) {
                    self.start(ctx);
                }
            }
            return;
        }
        match self.shot {
            Shot::Idle => {
                if !self.first_run_done {
                    self.first_run_done = true;
                    let drops = self.dialogs.test.as_mut().map(|t| std::mem::take(&mut t.drop)).unwrap_or_default();
                    if !drops.is_empty() {
                        for d in drops {
                            self.conv.on_drop(&norm(Path::new(&d)), &mut self.dialogs);
                        }
                        self.write_report();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    if self.conv.first_run(&mut self.dialogs) {
                        self.start(ctx);
                    }
                }
                if !self.busy() && self.frames > 10 {
                    self.write_report();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Shot::Opened => {
                self.first_run_done = true;
                self.screenshot(ctx, "1-app-opened.png");
                self.shot = Shot::Chosen;
            }
            Shot::Chosen => {
                for i in 0..self.look.steps.len() {
                    if self.conv.values()[i].is_empty() || i > 0 {
                        self.conv.choose(i, &mut self.dialogs);
                    }
                }
                self.shot = Shot::Running;
            }
            Shot::Running => {
                self.screenshot(ctx, "2-files-chosen.png");
                self.start(ctx);
                self.shot = Shot::Done;
            }
            Shot::Done => {
                if !self.busy() && self.outcome.is_some() {
                    self.show_log = true;
                    self.shot = Shot::Finished;
                }
            }
            Shot::Finished => {
                if self.frames % 3 == 0 {
                    self.screenshot(ctx, "3-done.png");
                    self.write_report();
                    self.shot = Shot::Idle;
                    self.first_run_done = true;
                    // close after the screenshot is saved
                    self.frames = 0;
                }
            }
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.frames += 1;
        self.look = self.conv.look(); // the texts follow the chosen direction
        self.poll();
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        // drag and drop
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| egui::DroppedFile::path(f.as_ref()).to_path_buf()).collect());
        if let Some(p) = dropped.first() {
            if !self.busy() {
                self.conv.on_drop(&norm(p), &mut self.dialogs);
            }
        }

        if self.dialogs.test.is_some() {
            self.drive_test(&ctx);
        } else if !self.first_run_done && self.frames >= 3 {
            self.first_run_done = true;
            if self.conv.first_run(&mut self.dialogs) {
                self.start(&ctx);
            }
        }

        // background art over the whole window
        let tex = self.textures(&ctx);
        paint_cover(ui.painter(), &tex.bg, ui.max_rect());
        let th = self.look.theme;

        // footer, always visible at the bottom: "Made by Noamb15" (X account), the GitHub link and the Ko-fi link
        let (link, footer) = (th.link, th.footer);
        egui::Panel::bottom("made-by")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(footer).inner_margin(Margin::symmetric(16, 8)))
            .show(ui, |ui| {
                // two links side by side, centered: Noamb15 on X, and this project on GitHub
                let links = [
                    ("made-by-link", "Made by Noamb15  ·  @BusiNoam on X", X_URL, "Open @BusiNoam on X"),
                    ("repo-link", "GitHub: Noamb15/gta6-victory-to-mandy", REPO_URL, "Open this project on GitHub"),
                    ("kofi-link", "Support me on Ko-fi ♥", KOFI_URL, "Support Noamb15 on Ko-fi"),
                ];
                let sep = "|";
                let font = semibold(13.0);
                let gap = ui.spacing().item_spacing.x;
                let pad = ui.spacing().button_padding.x * 2.0;
                let width = |s: &str| ui.painter().layout_no_wrap(s.to_string(), font.clone(), link).size().x;
                let total = links.iter().map(|l| width(l.1) + pad).sum::<f32>() + (links.len() - 1) as f32 * (width(sep) + 2.0 * gap);
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                    for (k, (key, label, url, tip)) in links.iter().enumerate() {
                        if k > 0 {
                            ui.label(RichText::new(sep).font(font.clone()).color(link.gamma_multiply(0.5)));
                        }
                        let id = ui.make_persistent_id(*key);
                        let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                        let mut text = RichText::new(*label).font(font.clone()).color(if hovered { Color32::WHITE } else { link });
                        if hovered {
                            text = text.underline();
                        }
                        let r = ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(*tip);
                        let now = r.hovered();
                        if now != hovered {
                            ui.ctx().data_mut(|d| d.insert_temp(id, now));
                            ui.ctx().request_repaint();
                        }
                        if r.clicked() {
                            open_url(url);
                        }
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(26, 20)))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.content(ui, &ctx, &tex));
            });
    }

    fn textures(&mut self, ctx: &egui::Context) -> Textures {
        if self.tex.is_none() {
            let th = self.look.theme;
            let load = |name: &str, png: &[u8]| {
                let img = decode_png(png).unwrap_or_else(|| egui::ColorImage::filled([2, 2], BG));
                ctx.load_texture(name, img, egui::TextureOptions::LINEAR)
            };
            let (a, b) = th.go;
            let go: Vec<Color32> = (0..256).map(|i| lerp_color(a, b, i as f32 / 255.0)).collect();
            let go_img = egui::ColorImage::new([256, 1], go);
            self.tex = Some(Textures {
                bg: load("background", th.background),
                header: load("header", th.header),
                go: ctx.load_texture("go", go_img, egui::TextureOptions::LINEAR),
            });
        }
        self.tex.clone().unwrap()
    }

    fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tex: &Textures) {
        let th = self.look.theme;
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
        // header: the logo-style title art, the subtitle and the direction chip
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let hs = tex.header.size_vec2();
                let w = (ui.available_width() - 235.0).clamp(260.0, 600.0); // leave room for the chip on the right
                ui.add(egui::Image::new((tex.header.id(), Vec2::new(w, w * hs.y / hs.x))));
                // on a dark backing, so it stays readable over the bright parts of the art (sun, moon)
                egui::Frame::new().fill(th.footer).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(10, 4)).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(self.look.subtitle).font(semibold(14.5)).color(th.subtitle)).wrap());
                });
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let (fill, line, text) = th.chip;
                egui::Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.5, line))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 4))
                    .show(ui, |ui| ui.label(RichText::new(self.look.chip).font(black(12.5)).color(text)));
            });
        });
        ui.add_space(6.0);

        if let Some((t, x, warn)) = self.look.banner {
            let (fill, line, title, text) = if warn {
                (Color32::from_rgba_unmultiplied(0x2A, 0x1A, 0x08, 230), Color32::from_rgb(0xFF, 0xB1, 0x3D), WARN_TITLE, WARN_TEXT)
            } else {
                (Color32::from_rgba_unmultiplied(0x06, 0x26, 0x22, 230), Color32::from_rgb(0x19, 0xE6, 0xC1), Color32::from_rgb(0x6D, 0xF5, 0xD2), Color32::from_rgb(0xD8, 0xF5, 0xEE))
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(Stroke::new(1.5, line))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new(t).font(black(14.5)).color(title));
                    ui.add(egui::Label::new(RichText::new(x).size(13.0).color(text)).wrap());
                });
        }

        // choice cards
        let options = self.look.options.clone();
        for (k, (title, hint, choices)) in options.iter().enumerate() {
            let picked = self.conv.option(k);
            let mut clicked: Option<usize> = None;
            egui::Frame::new()
                .fill(th.card)
                .stroke(Stroke::new(1.5, th.card_line))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.label(RichText::new(*title).font(black(15.5)).color(Color32::WHITE));
                    ui.add(egui::Label::new(RichText::new(*hint).size(13.0).color(th.hint)).wrap());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for (c, label) in choices.iter().enumerate() {
                            let on = c == picked;
                            let text = RichText::new(format!("{}  {}", if on { "●" } else { "○" }, label))
                                .font(semibold(13.5))
                                .color(if on { Color32::WHITE } else { th.hint });
                            let b = egui::Button::new(text)
                                .fill(if on { th.done_badge } else { th.field })
                                .stroke(Stroke::new(1.5, if on { th.done_line } else { th.field_line }))
                                .corner_radius(CornerRadius::same(9))
                                .min_size(Vec2::new(0.0, 32.0));
                            if ui.add_enabled(!self.busy(), b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                clicked = Some(c);
                            }
                        }
                    });
                });
            if let Some(c) = clicked {
                self.conv.set_option(k, c);
            }
        }

        // steps
        let values = self.conv.values();
        let steps = self.look.steps.clone();
        for (i, (title, hint)) in steps.iter().enumerate() {
            let value = values.get(i).cloned().unwrap_or_default();
            let done = !value.is_empty();
            let mut clicked = false;
            egui::Frame::new()
                .fill(th.card)
                .stroke(Stroke::new(if done { 2.0 } else { 1.5 }, if done { th.done_line } else { th.card_line }))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::hover());
                        ui.painter().circle(rect.center(), 16.0, if done { th.done_badge } else { th.badge }, Stroke::new(1.5, Color32::from_white_alpha(70)));
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            if done { "✓".to_string() } else { (i + 1).to_string() },
                            black(15.0),
                            Color32::WHITE,
                        );
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.label(RichText::new(*title).font(black(15.5)).color(Color32::WHITE));
                            ui.add(egui::Label::new(RichText::new(*hint).size(13.0).color(th.hint)).wrap());
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let bw = 100.0;
                                let w = ui.available_width() - bw - 8.0;
                                let mut shown = if done { value.clone() } else { "Not chosen yet".to_string() };
                                egui::Frame::new()
                                    .fill(th.field)
                                    .stroke(Stroke::new(1.0, th.field_line))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.set_width(w - 20.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut shown)
                                                .interactive(false)
                                                .frame(egui::Frame::NONE)
                                                .desired_width(w - 20.0)
                                                .text_color(if done { Color32::from_rgb(0xF2, 0xF2, 0xF8) } else { Color32::from_white_alpha(110) }),
                                        )
                                        .on_hover_text(&value);
                                    });
                                let b = egui::Button::new(RichText::new("Choose...").font(semibold(13.5)).color(Color32::WHITE))
                                    .fill(th.button)
                                    .stroke(Stroke::new(1.5, th.button_line))
                                    .corner_radius(CornerRadius::same(9))
                                    .min_size(Vec2::new(bw, 34.0));
                                if ui.add_enabled(!self.busy(), b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    clicked = true;
                                }
                            });
                        });
                    });
                });
            if clicked {
                self.conv.choose(i, &mut self.dialogs);
            }
        }

        // convert: a big gradient button
        ui.add_space(2.0);
        let label = if self.busy() { "Converting..." } else { self.look.go_text };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), egui::Sense::click());
        let tint = if self.busy() {
            Color32::from_gray(120)
        } else if resp.is_pointer_button_down_on() {
            Color32::from_gray(210)
        } else {
            Color32::WHITE
        };
        ui.painter().rect_filled(rect.translate(Vec2::new(0.0, 4.0)), CornerRadius::same(14), Color32::from_black_alpha(90));
        ui.painter().add(
            egui::epaint::RectShape::new(rect, CornerRadius::same(14), tint, Stroke::new(2.0, Color32::from_white_alpha(90)), egui::StrokeKind::Inside)
                .with_texture(tex.go.id(), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))),
        );
        if resp.hovered() && !self.busy() {
            ui.painter().rect_filled(rect, CornerRadius::same(14), Color32::from_white_alpha(28));
        }
        ui.painter().text(rect.center() + Vec2::new(1.5, 2.0), egui::Align2::CENTER_CENTER, label, black(19.0), Color32::from_black_alpha(110));
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, black(19.0), Color32::WHITE);
        let resp = resp.on_hover_cursor(if self.busy() { egui::CursorIcon::Default } else { egui::CursorIcon::PointingHand });
        if resp.clicked() && !self.busy() {
            self.start(ctx);
        }
        if self.busy() {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(16.0).color(th.go.0));
                ui.label(RichText::new("Converting, please wait...").font(semibold(13.5)).color(Color32::WHITE));
            });
        }

        // result
        let mut open = false;
        if let Some(o) = &self.outcome {
            let (bg, line) = match o {
                Outcome::Ok { .. } => (Color32::from_rgba_unmultiplied(0x0A, 0x2A, 0x22, 235), Color32::from_rgb(0x19, 0xE6, 0xC1)),
                Outcome::Err(_) => (Color32::from_rgba_unmultiplied(0x30, 0x0C, 0x16, 235), Color32::from_rgb(0xFF, 0x5A, 0x7A)),
            };
            egui::Frame::new().fill(bg).stroke(Stroke::new(2.0, line)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::symmetric(18, 14)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    match o {
                        Outcome::Ok { title, path, next } => {
                            ui.label(RichText::new(title).font(black(18.0)).color(Color32::from_rgb(0x6D, 0xF5, 0xD2)));
                            ui.add(egui::Label::new(RichText::new(path).size(13.5).color(Color32::WHITE)).wrap().selectable(true));
                            for (t, strong, color) in next {
                                let mut r = RichText::new(t).size(13.5).color(color.unwrap_or(Color32::from_rgb(0xC8, 0xE8, 0xDF)));
                                if *strong {
                                    r = r.font(semibold(13.5)).color(color.unwrap_or(Color32::WHITE));
                                }
                                ui.add(egui::Label::new(r).wrap());
                            }
                            let b = egui::Button::new(RichText::new("Open folder").font(semibold(13.5)).color(Color32::WHITE))
                                .fill(Color32::from_rgba_unmultiplied(0x19, 0xE6, 0xC1, 50))
                                .stroke(Stroke::new(1.5, Color32::from_rgb(0x19, 0xE6, 0xC1)))
                                .corner_radius(CornerRadius::same(9))
                                .min_size(Vec2::new(116.0, 34.0));
                            if ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                open = true;
                            }
                        }
                        Outcome::Err(e) => {
                            ui.label(RichText::new("Couldn't convert").font(black(18.0)).color(ERR_TEXT));
                            ui.add(egui::Label::new(RichText::new(e).size(13.5).color(Color32::WHITE)).wrap().selectable(true));
                        }
                    }
                },
            );
        }
        if open {
            self.open_folder();
        }

        // details
        let toggle = if self.show_log { "Hide details ▴" } else { "Show details ▾" };
        let r = egui::Frame::new()
            .fill(th.footer)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 3))
            .show(ui, |ui| ui.add(egui::Label::new(RichText::new(toggle).font(semibold(13.5)).color(th.link)).sense(egui::Sense::click())))
            .inner;
        if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.show_log = !self.show_log;
        }
        if self.show_log {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(4, 2, 12, 225))
                .stroke(Stroke::new(1.0, th.card_line))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("log").max_height(260.0).stick_to_bottom(true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(egui::Label::new(RichText::new(&self.log).monospace().size(12.5).color(Color32::from_rgb(0xD8, 0xDE, 0xEA))).wrap());
                    });
                });
        }
    }
}

#[derive(Clone)]
struct Textures {
    bg: egui::TextureHandle,
    header: egui::TextureHandle,
    go: egui::TextureHandle,
}

/// Paints `tex` so it fills `rect` (cropping, never stretching), keeping the bottom of the picture.
fn paint_cover(p: &egui::Painter, tex: &egui::TextureHandle, rect: egui::Rect) {
    let s = tex.size_vec2();
    let (ia, ra) = (s.x / s.y, rect.width() / rect.height().max(1.0));
    let uv = if ra > ia {
        let v = ia / ra; // crop top and bottom, keep the bottom (horizon, palms)
        egui::Rect::from_min_max(egui::pos2(0.0, 1.0 - v), egui::pos2(1.0, 1.0))
    } else {
        let f = ra / ia; // crop the sides evenly
        egui::Rect::from_min_max(egui::pos2((1.0 - f) / 2.0, 0.0), egui::pos2((1.0 + f) / 2.0, 1.0))
    };
    p.image(tex.id(), rect, uv, Color32::WHITE);
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Decodes a PNG (8-bit RGB or RGBA) embedded in the app.
fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &rgba))
}

impl<C: Converter> eframe::App for Shell<C> {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.dialogs.parent.is_none() {
            self.dialogs.parent = Parent::of(frame);
        }
        self.draw(ui);
    }
}

/// Opens the window (or, with arguments, runs headless; see each app's main).
pub fn run<C: Converter + 'static>(conv: C) -> eframe::Result {
    let look = conv.look();
    let title = look.window_title;
    eframe::run_native(
        title,
        options(title, look.icon),
        Box::new(move |cc| {
            setup(&cc.egui_ctx);
            Ok(Box::new(Shell::new(conv)))
        }),
    )
}

// ---------------------------------------------------------------------------------------------
// Setup: fonts and colors
// ---------------------------------------------------------------------------------------------
pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let mut add = |name: &str, file: &str, family: FontFamily, first: bool| {
        if let Ok(bytes) = std::fs::read(windir.join("Fonts").join(file)) {
            fonts.font_data.insert(name.to_string(), Arc::new(FontData::from_owned(bytes)));
            let fam = fonts.families.entry(family).or_default();
            if first {
                fam.insert(0, name.to_string());
            } else {
                fam.push(name.to_string());
            }
        }
    };
    add("segoe", "segoeui.ttf", FontFamily::Proportional, true);
    add("segoe-semibold", "seguisb.ttf", FontFamily::Name("semibold".into()), false);
    add("arial-black", "ariblk.ttf", FontFamily::Name("black".into()), false);
    add("segoe-symbol", "seguisym.ttf", FontFamily::Proportional, false);
    add("cascadia", "CascadiaMono.ttf", FontFamily::Monospace, true);
    add("segoe-symbol-mono", "seguisym.ttf", FontFamily::Monospace, false);
    {
        // the "semibold" family: Segoe UI Semibold, then the normal fonts as fallback (✓, ⚠, ➜ ...)
        let regular = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        for family in ["semibold", "black"] {
            let fam = fonts.families.entry(FontFamily::Name(family.into())).or_default();
            for f in &regular {
                if !fam.contains(f) {
                    fam.push(f.clone());
                }
            }
        }
    }
    ctx.set_fonts(fonts);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = FIELD;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(0x3B, 0x6F, 0xF5);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x22, 0x29, 0x36);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2A, 0x32, 0x42);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(0x1D, 0x23, 0x2E);
    ctx.set_visuals(v);
}

/// Native window options shared by both apps.
pub fn options(title: &str, icon: &[u8]) -> eframe::NativeOptions {
    // tests that take the README screenshots use a tall window so everything fits in one picture
    let tall = TestScript::from_env().map(|t| t.shots_dir.is_some()).unwrap_or(false);
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(if tall { [860.0, 1300.0] } else { [840.0, 760.0] })
            .with_min_inner_size([720.0, 520.0])
            .with_drag_and_drop(true)
            .with_icon(egui::IconData { rgba: icon.to_vec(), width: 64, height: 64 }),
        ..Default::default()
    }
}

/// Writes a screenshot as PNG (8-bit RGB).
fn save_png(path: &Path, img: &egui::ColorImage) -> std::io::Result<()> {
    use std::io::Write;
    let (w, h) = (img.size[0], img.size[1]);
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            let c = img.pixels[y * w + x];
            raw.extend_from_slice(&[c.r(), c.g(), c.b()]);
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw)?;
    let idat = z.finish()?;
    let chunk = |out: &mut Vec<u8>, t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        out.extend_from_slice(t);
        out.extend_from_slice(d);
        let mut crc = flate2::Crc::new();
        crc.update(t);
        crc.update(d);
        out.extend_from_slice(&crc.sum().to_be_bytes());
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &idat);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png)
}

/// Headless mode for the command line: writes the log next to the output (a windowed .exe has no console).
pub fn headless(log_name: &str, dest: &str, job: Job) -> i32 {
    let mut lines: Vec<String> = Vec::new();
    let r = {
        let mut log = |s: &str| lines.push(s.to_string());
        job(&mut log)
    };
    let dest_dir = if dest.to_lowercase().ends_with(".zip") { dir_of(dest) } else { dest.to_string() };
    let (dir, code) = match r {
        Ok((out, _, _)) => (out.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(), 0),
        Err(e) => {
            lines.push(format!("ERROR: {}", e));
            println!("
ERROR: {}", e); // shown when started from a terminal
            (dest_dir, if e.is_user() { 1 } else { 2 })
        }
    };
    let dir = if dir.is_empty() { ".".to_string() } else { dir };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(Path::new(&dir).join(log_name), lines.join("\n") + "\n");
    code
}
