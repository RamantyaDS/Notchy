//! Keeps the notch page itself alive. Notchy can be running while its page has
//! stopped drawing (seen 20 Oct 2026: process fine, window visible, nothing on
//! screen), which neither the watchdog nor the panic log notices.
//!
//! The page sends a heartbeat every 5 s from an animation frame, which only runs
//! while the page is alive *and* rendering. If the window is showing and no beat
//! came for a while, the page is reloaded; if a reload doesn't help, Notchy
//! restarts itself. A crashed page is reloaded right away. Page errors go to
//! notchy.log too.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindowVisible};

use crate::{log_line, NOTCH_HWND};

/// When the last beat came, in ms since 1970.
static LAST_BEAT: AtomicU64 = AtomicU64::new(0);
/// Whether the page was already reloaded since the last beat (then the next step is a restart).
static RELOADS: AtomicU32 = AtomicU32::new(0);
/// Whether the page ever came up. Loading can be slow right after sign-in, so until then it gets longer.
static EVER_BEAT: AtomicBool = AtomicBool::new(false);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[tauri::command]
pub fn heartbeat() {
    LAST_BEAT.store(now_ms(), Ordering::Relaxed);
    RELOADS.store(0, Ordering::Relaxed);
    EVER_BEAT.store(true, Ordering::Relaxed);
}

/// An uncaught error or rejected promise in the page.
#[tauri::command]
pub fn log_js(msg: String) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let msg: String = msg.chars().take(400).collect();
    let mut last = LAST.lock().unwrap();
    if *last != msg {
        log_line(&format!("page error: {msg}"));
        *last = msg;
    }
}

/// Reloads the notch page (also the tray's "Reload" item).
pub fn reload(app: &AppHandle, why: &str) {
    log_line(&format!("reloading the notch page ({why})"));
    LAST_BEAT.store(now_ms(), Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        if let Err(e) = window.reload() {
            log_line(&format!("reload failed: {e}"));
        }
    }
}

/// Logs WebView2 process failures and reloads a crashed page at once instead of
/// waiting for the missing heartbeat. Only one reload per beat, so a page that
/// keeps crashing ends in the restart below, not in a loop.
fn watch_crashes(app: &AppHandle) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2ProcessFailedEventArgs, COREWEBVIEW2_PROCESS_FAILED_KIND,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    };
    use webview2_com::ProcessFailedEventHandler;
    let Some(window) = app.get_webview_window("main") else { return };
    let app = app.clone();
    let _ = window.with_webview(move |webview| unsafe {
        let Ok(core) = webview.controller().CoreWebView2() else { return };
        let handler = ProcessFailedEventHandler::create(Box::new(
            move |_, args: Option<ICoreWebView2ProcessFailedEventArgs>| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                log_line(&format!("WebView2 process failed (kind {})", kind.0));
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    && RELOADS.fetch_add(1, Ordering::Relaxed) == 0
                {
                    let app = app.clone();
                    std::thread::spawn(move || reload(&app, "the page crashed"));
                }
                Ok(())
            },
        ));
        let mut token = Default::default();
        let _ = core.add_ProcessFailed(&handler, &mut token);
    });
}

pub fn start(app: AppHandle) {
    watch_crashes(&app);
    LAST_BEAT.store(now_ms(), Ordering::Relaxed);
    std::thread::spawn(move || {
        let mut last_check = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(5));
            let slept = last_check.elapsed() > Duration::from_secs(20);
            last_check = Instant::now();
            let hwnd = HWND(NOTCH_HWND.load(Ordering::Relaxed) as _);
            // Hidden (full screen), locked (no foreground window) or just woken up:
            // a page may rightly skip frames then, so the clock starts over.
            let showing = unsafe { IsWindowVisible(hwnd).as_bool() && !GetForegroundWindow().is_invalid() };
            if !showing || slept {
                LAST_BEAT.store(now_ms(), Ordering::Relaxed);
                continue;
            }
            let quiet = now_ms().saturating_sub(LAST_BEAT.load(Ordering::Relaxed));
            let reloads = RELOADS.load(Ordering::Relaxed);
            let limit = if reloads >= 1 && !EVER_BEAT.load(Ordering::Relaxed) { 60_000 } else { 30_000 };
            if quiet > limit {
                if reloads >= 1 {
                    // Reloading didn't bring it back (a hung renderer can stay hung): start over.
                    log_line("page still silent after a reload, restarting Notchy");
                    app.restart();
                }
                RELOADS.store(reloads + 1, Ordering::Relaxed);
                reload(&app, &format!("no heartbeat for {} s", quiet / 1000));
            }
        }
    });
}
