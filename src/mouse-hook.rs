use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, LRESULT, WPARAM};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetCursorInfo, GetForegroundWindow, GetWindowThreadProcessId,
    LLMHF_INJECTED, LoadCursorW, MSLLHOOKSTRUCT, PeekMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, WindowFromPoint, CURSORINFO, MSG, PM_REMOVE, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WH_MOUSE_LL,
};

pub const DRAG_THRESHOLD_PX: i32 = 12;
pub const DEBOUNCE_MS: u64 = 75;
pub const DOUBLE_CLICK_MS: u64 = 400;
const DOUBLE_CLICK_DIST_PX2: i32 = 64;

const IDC_IBEAM: usize = 32513;
const CSR_ACTIVE: u32 = 0x1;
const HOOK_POLL_INTERVAL_MS: u64 = 10;

#[derive(Clone, Copy, Debug)]
pub struct RawMouseEvent {
    pub t_ms: u64,
    pub down: bool,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionCandidate {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy)]
struct PressState {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy)]
struct PendingCandidate {
    fire_at_ms: u64,
    x: i32,
    y: i32,
}

pub struct SelectionDetector {
    press: Option<PressState>,
    pending: Option<PendingCandidate>,
    last_up: Option<(u64, i32, i32)>,
    last_up_plain: bool,
}

impl SelectionDetector {
    pub fn new() -> Self {
        Self {
            press: None,
            pending: None,
            last_up: None,
            last_up_plain: false,
        }
    }

    pub fn on_down(&mut self, x: i32, y: i32) {
        self.pending = None;
        self.press = Some(PressState { x, y });
    }

    pub fn on_up(&mut self, t_ms: u64, x: i32, y: i32) {
        let Some(p) = self.press.take() else { return };
        let dx = x - p.x;
        let dy = y - p.y;
        let dragged = dx * dx + dy * dy >= DRAG_THRESHOLD_PX * DRAG_THRESHOLD_PX;
        let base_fires = dragged;

        let is_double = match self.last_up {
            Some((t, lx, ly)) => {
                let dt = t_ms.saturating_sub(t);
                let ddx = x - lx;
                let ddy = y - ly;
                self.last_up_plain && dt <= DOUBLE_CLICK_MS && (ddx * ddx + ddy * ddy) <= DOUBLE_CLICK_DIST_PX2
            }
            None => false,
        };
        self.last_up = Some((t_ms, x, y));
        self.last_up_plain = !base_fires;

        if base_fires || is_double {
            self.pending = Some(PendingCandidate {
                fire_at_ms: t_ms + DEBOUNCE_MS,
                x,
                y,
            });
        }
    }

    pub fn tick(&mut self, t_ms: u64) -> Option<SelectionCandidate> {
        let pending = self.pending?;
        if t_ms >= pending.fire_at_ms {
            self.pending = None;
            Some(SelectionCandidate {
                x: pending.x,
                y: pending.y,
            })
        } else {
            None
        }
    }
}

impl Default for SelectionDetector {
    fn default() -> Self {
        Self::new()
    }
}

static HOOK_SENDER: Mutex<Option<Sender<RawMouseEvent>>> = Mutex::new(None);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let msg = wparam.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_LBUTTONUP {
            let ms = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let inj = ms.flags & LLMHF_INJECTED != 0;
            crate::log(&format!(
                "진단 훅 이벤트: {} ({},{}) inj={}",
                if msg == WM_LBUTTONDOWN { "down" } else { "up" },
                ms.pt.x,
                ms.pt.y,
                inj
            ));
            let ev = RawMouseEvent {
                t_ms: now_ms(),
                down: msg == WM_LBUTTONDOWN,
                x: ms.pt.x,
                y: ms.pt.y,
            };
            if let Ok(tx) = HOOK_SENDER.try_lock() {
                if let Some(tx) = tx.as_ref() {
                    let _ = tx.send(ev);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub struct MouseHook {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MouseHook {
    pub fn start(
        excluded: Arc<RwLock<Vec<String>>>,
        tx: Sender<SelectionCandidate>,
    ) -> Option<MouseHook> {
        let (raw_tx, raw_rx) = channel::<RawMouseEvent>();
        let (ready_tx, ready_rx) = channel::<bool>();
        *HOOK_SENDER.lock().unwrap() = Some(raw_tx);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let handle = std::thread::spawn(move || {
            let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), None, 0) };
            let Ok(hook) = hook else {
                crate::log("마우스 훅 설치 실패 (WH_MOUSE_LL)");
                let _ = ready_tx.send(false);
                *HOOK_SENDER.lock().unwrap() = None;
                return;
            };
            let _ = ready_tx.send(true);
            crate::log("마우스 훅 설치 완료 (WH_MOUSE_LL)");

            let mut detector = SelectionDetector::new();
            let mut msg = MSG::default();
            loop {
                if stop_thread.load(Ordering::Relaxed) {
                    break;
                }
                let mut has_msg = false;
                while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).0 != 0 } {
                    has_msg = true;
                }
                while let Ok(ev) = raw_rx.try_recv() {
                    if ev.down {
                        detector.on_down(ev.x, ev.y);
                    } else {
                        detector.on_up(ev.t_ms, ev.x, ev.y);
                    }
                }
                if let Some(cand) = detector.tick(now_ms()) {
                    if should_emit(cand, &excluded) {
                        let _ = tx.send(cand);
                    } else {
                        crate::log(&format!(
                            "마우스 훅: 후보 스킵 ({},{})",
                            cand.x, cand.y
                        ));
                    }
                }
                if !has_msg {
                    std::thread::sleep(std::time::Duration::from_millis(HOOK_POLL_INTERVAL_MS));
                }
            }

            unsafe {
                let _ = UnhookWindowsHookEx(hook);
            }
            *HOOK_SENDER.lock().unwrap() = None;
            crate::log("마우스 훅 스레드 종료");
        });

        match ready_rx.recv() {
            Ok(true) => Some(MouseHook {
                stop,
                handle: Some(handle),
            }),
            _ => {
                let _ = handle.join();
                None
            }
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn should_emit(cand: SelectionCandidate, excluded: &Arc<RwLock<Vec<String>>>) -> bool {
    let pt = POINT {
        x: cand.x,
        y: cand.y,
    };
    if over_own_window(pt) {
        crate::log("진단 스킵: own_window");
        return false;
    }
    if !cursor_is_ibeam() {
        crate::log("진단 스킵: ibeam 아님");
        return false;
    }
    let fg = unsafe { GetForegroundWindow() };
    if fg.0.is_null() {
        crate::log("진단 스킵: fg null");
        return false;
    }
    let list = excluded.read().unwrap();
    if is_excluded_window(fg, &list) {
        crate::log("진단 스킵: excluded 앱");
        return false;
    }
    true
}

fn over_own_window(pt: POINT) -> bool {
    let hwnd = unsafe { WindowFromPoint(pt) };
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid != 0 && pid == unsafe { GetCurrentProcessId() }
}

fn cursor_is_ibeam() -> bool {
    unsafe {
        let mut ci = CURSORINFO {
            cbSize: std::mem::size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if GetCursorInfo(&mut ci).is_err() {
            return false;
        }
        if ci.flags.0 & CSR_ACTIVE == 0 {
            return false;
        }
        match LoadCursorW(None, windows::core::PCWSTR(IDC_IBEAM as *const u16)) {
            Ok(h) => (h.0 as isize) == (ci.hCursor.0 as isize),
            Err(_) => false,
        }
    }
}

pub fn is_excluded_window(hwnd: HWND, excluded: &[String]) -> bool {
    if is_terminal_class(hwnd) {
        return true;
    }
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid == 0 {
        return false;
    }
    let Some(name) = process_name(pid) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    excluded
        .iter()
        .any(|e| e.to_ascii_lowercase() == lower)
}

fn is_terminal_class(hwnd: HWND) -> bool {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buf[..len as usize]);
    class == "ConsoleWindowClass" || class == "CASCADIA_HOSTING_WINDOW_CLASS"
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        if ok.is_err() || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit('\\').next().map(|s| s.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_click_no_candidate() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(1100, 100, 100);
        assert!(d.tick(1000 + 100 + DEBOUNCE_MS).is_none());
        assert!(d.tick(999_999).is_none());
    }

    #[test]
    fn drag_fires_after_debounce() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(1200, 140, 100);
        assert!(d.tick(1200 + DEBOUNCE_MS - 1).is_none());
        let c = d.tick(1200 + DEBOUNCE_MS).unwrap();
        assert_eq!((c.x, c.y), (140, 100));
        assert!(d.tick(999_999).is_none());
    }

    #[test]
    fn drag_below_threshold_ignored() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(50, 111, 100);
        assert!(d.tick(999_999).is_none());
    }

    #[test]
    fn drag_at_threshold_fires() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(50, 112, 100);
        assert!(d.tick(50 + DEBOUNCE_MS).is_some());
    }

    #[test]
    fn double_click_cancels_pending() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(50, 140, 100);
        d.on_down(140, 100);
        d.on_up(120, 140, 100);
        assert!(d.tick(999_999).is_none());
    }

    #[test]
    fn double_click_fires() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(50, 100, 100);
        d.on_down(100, 100);
        d.on_up(120, 100, 100);
        assert!(d.tick(120 + DEBOUNCE_MS).is_some());
    }

    #[test]
    fn slow_click_pair_does_not_fire() {
        let mut d = SelectionDetector::new();
        d.on_down(100, 100);
        d.on_up(50, 100, 100);
        d.on_down(100, 100);
        d.on_up(550, 100, 100);
        assert!(d.tick(550 + DEBOUNCE_MS).is_none());
    }

    #[test]
    fn tick_without_pending_is_none() {
        let mut d = SelectionDetector::new();
        assert!(d.tick(123).is_none());
    }

    #[test]
    fn up_without_down_ignored() {
        let mut d = SelectionDetector::new();
        d.on_up(50, 200, 200);
        assert!(d.tick(999_999).is_none());
    }
}