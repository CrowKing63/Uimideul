
#![windows_subsystem = "windows"]
#![allow(non_snake_case)]

#[path = "popup-card.rs"]
mod popup_card;

#[path = "settings.rs"]
mod settings;

#[path = "assets/tray_icon.rs"]
mod tray_icon_asset;

#[path = "clipboard-fallback.rs"]
mod clipboard_fallback;

#[path = "mouse-hook.rs"]
mod mouse_hook;

#[path = "float-button.rs"]
mod float_button;

use float_button::{BTN_H, BTN_W};
use popup_card::{
    run_popup, CARD_H_FALLBACK, CARD_W, Entry, Meaning, PopupPosition,
};
use settings::Config;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use std::fs::OpenOptions;
#[cfg(debug_assertions)]
use std::io::Write;
use std::path::PathBuf;

#[cfg(debug_assertions)]
fn log(msg: &str) {
    let Some(dir) = std::env::var("LOCALAPPDATA").ok() else {
        return;
    };
    let path = PathBuf::from(&dir).join("uimideul").join("log.txt");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let _ = writeln!(f, "[{:02}:{:02}:{:02}.{:03}] {}",
            ts.as_secs() % 86400 / 3600,
            (ts.as_secs() % 3600) / 60,
            ts.as_secs() % 60,
            ts.subsec_millis(),
            msg);
    }
}

#[cfg(not(debug_assertions))]
fn log(_msg: &str) {}

static SETTINGS_CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
static POPUP_CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
static FLOAT_BUTTON_CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
static EXCLUDED_PROCS: Mutex<Vec<String>> = Mutex::new(Vec::new());

use windows::core::{w, Result, IUnknown};
use windows::Win32::Foundation::{
    HWND, HINSTANCE, LPARAM, LRESULT, RECT, WPARAM, GetLastError,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITOR_DEFAULTTONEAREST, MONITORINFO,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, HOT_KEY_MODIFIERS, GetAsyncKeyState, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow,
    GetWindowTextW, GetWindowThreadProcessId, PeekMessageW, PostQuitMessage, RegisterClassW,
    TranslateMessage, PM_REMOVE, WM_DESTROY, WM_HOTKEY, MSG, WNDCLASSW, WNDCLASS_STYLES,
    WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetDpiForSystem};

static IN_POPUP: AtomicBool = AtomicBool::new(false);
static CAPTURED: Mutex<Option<CaptureOutcome>> = Mutex::new(None);

enum CaptureOutcome {
    Popup(String, isize),
    Notice(String),
}

const ID_CAPTURE: i32 = 1;
const SETTINGS_EXIT_QUIT_CODE: i32 = 42;
const WM_APP_BUTTON_TRIGGER: u32 = 0x8001;

#[cfg(target_os = "windows")]
fn register_hotkey(hwnd: HWND, id: i32, modifiers: u32, vk: u32, label: &str) -> Result<()> {
    let m = HOT_KEY_MODIFIERS(modifiers | MOD_NOREPEAT.0);
    unsafe {
        if let Err(e) = RegisterHotKey(Some(hwnd), id, m, vk) {
            eprintln!("[실앱] RegisterHotKey ({label}) 실패: {e}");
            return Err(e);
        }
    }
    Ok(())
}


fn decode_hex(hex: &str) -> Vec<u8> {
    let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = Vec::with_capacity(hex.len() / 2);
    let mut i = 0;
    while i + 1 < hex.len() {
        if let Ok(byte) = u8::from_str_radix(&hex[i..i + 2], 16) {
            out.push(byte);
        }
        i += 2;
    }
    out
}

fn make_icon() -> Option<tray_icon::Icon> {
    let raw = decode_hex(tray_icon_asset::ICON_RGBA_HEX);
    if raw.len() != 32 * 32 * 4 {
        eprintln!("[실앱] 트레이 아이콘 바이트 크기 이상 ({}) — 아이콘 없이 실행", raw.len());
        return None;
    }
    match tray_icon::Icon::from_rgba(raw, 32, 32) {
        Ok(icon) => Some(icon),
        Err(e) => {
            eprintln!("[실앱] 트레이 아이콘 생성 실패: {e}");
            None
        }
    }
}


unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if id == ID_CAPTURE && !IN_POPUP.load(Ordering::Relaxed) {
                let fg = unsafe { GetForegroundWindow() };
                let excluded = EXCLUDED_PROCS.lock().unwrap().clone();
                if mouse_hook::is_excluded_window(fg, &excluded) {
                    log("핫키: 제외 앱 — 스킵");
                } else {
                    handle_capture_trigger("핫키");
                }
            }
            LRESULT(0)
        }
        WM_APP_BUTTON_TRIGGER => {
            handle_capture_trigger("버튼 클릭");
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn handle_capture_trigger(source: &str) {
    if IN_POPUP.load(Ordering::Relaxed) {
        return;
    }
    match capture_text() {
        Ok((text, fg_hwnd)) => {
            log(&format!("{source}: 캡처 성공 ({}자)", text.chars().count()));
            let fg = fg_hwnd.0 as isize;
            *CAPTURED.lock().unwrap() = Some(CaptureOutcome::Popup(text, fg));
        }
        Err(msg) => {
            log(&format!("{source}: 캡처 실패 — {}", msg));
            *CAPTURED.lock().unwrap() = Some(CaptureOutcome::Notice(msg));
        }
    }
}

fn kill_float_button_child() {
    let taken = FLOAT_BUTTON_CHILD.lock().unwrap().take();
    if let Some(mut child) = taken {
        log("떠 있는 버튼 정지");
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn sync_excluded(cfg: &Config, arc: &Arc<RwLock<Vec<String>>>) {
    *EXCLUDED_PROCS.lock().unwrap() = cfg.excluded_processes.clone();
    if let Ok(mut w) = arc.write() {
        *w = cfg.excluded_processes.clone();
    }
}

fn has_selection() -> bool {
    let automation: Option<IUIAutomation> = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER).ok()
    };
    let Some(automation) = automation else { return true };
    let Ok(elem) = (unsafe { automation.GetFocusedElement() }) else { return true };
    let walker = unsafe { automation.ControlViewWalker() }.ok();
    let mut node = Some(elem);
    let mut depth = 0u32;
    while let Some(el) = node {
        if depth >= 12 { break; }
        if let Ok(raw) = element_selection_text(&el) {
            if !raw.trim().is_empty() {
                return true;
            }
        }
        node = walker
            .as_ref()
            .and_then(|w| unsafe { w.GetParentElement(&el).ok() });
        depth += 1;
    }
    false
}

fn spawn_float_button(cand: &mouse_hook::SelectionCandidate, cfg: &Config) {
    if !has_selection() {
        log("떠 있는 버튼: 선택 없음 — 스킵");
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let hmon = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT::default(),
        rcWork: RECT::default(),
        dwFlags: 0,
    };
    let ok = unsafe { GetMonitorInfoW(hmon, &mut mi) };
    if !ok.as_bool() {
        log("떠 있는 버튼: 모니터 정보 실패 — 스킵");
        return;
    }
    let dpi = {
        let d = unsafe { GetDpiForWindow(fg) };
        if d > 0 { d } else { unsafe { GetDpiForSystem() } }
    };
    let dpi_scale = dpi as f32 / 96.0;
    let px = (cand.x as f32 / dpi_scale);
    let py = (cand.y as f32 / dpi_scale);
    let mon = mi.rcWork;
    let btn_w = BTN_W;
    let btn_h = BTN_H;
    let gap = 12.0;
    let cx = px;
    let mut by = py + gap;
    if by + btn_h > mon.bottom as f32 - 4.0 {
        by = (py - btn_h - gap)
            .max(mon.top as f32 + 4.0);
    }
    let mut bx = cx - btn_w / 2.0;
    let bx_min = mon.left as f32 + 4.0;
    let bx_max = (mon.right as f32 - btn_w - 4.0).max(bx_min);
    bx = bx.clamp(bx_min, bx_max);

    kill_float_button_child();
    let dark = settings::dark_theme(cfg);
    let x = bx;
    let y = by;
    if let Ok(exe) = std::env::current_exe() {
        log(&format!("떠 있는 버튼 spawn ({x:.0},{y:.0})"));
        match std::process::Command::new(&exe)
            .arg("--float-button")
            .arg(x.to_string())
            .arg(y.to_string())
            .arg(if dark { "1" } else { "0" })
            .spawn()
        {
            Ok(child) => {
                *FLOAT_BUTTON_CHILD.lock().unwrap() = Some(child);
            }
            Err(e) => log(&format!("떠 있는 버튼 spawn 실패: {e}")),
        }
    }
}

fn element_selection_text(elem: &IUIAutomationElement) -> std::result::Result<String, String> {
    let pattern: IUIAutomationTextPattern = unsafe {
        elem.GetCurrentPatternAs(UIA_TextPatternId)
    }
    .map_err(|e| format!("패턴 실패: {e}"))?;

    let ranges = unsafe { pattern.GetSelection() }
        .map_err(|e| format!("선택 획득 실패: {e}"))?;

    let mut text = String::new();
    let len = unsafe { ranges.Length() }.unwrap_or(0);
    for i in 0..len {
        if let Ok(r) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { r.GetText(i32::MAX) } {
                text.push_str(&bstr.to_string());
            }
        }
    }
    Ok(text)
}

fn capture_text() -> std::result::Result<(String, HWND), String> {
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER).ok()
    }
    .ok_or_else(|| {
        log("캡처: IUIAutomation 생성 실패");
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;
    log("캡처: IUIAutomation OK");

    let fg = unsafe { GetForegroundWindow() };
    let mut title_buf = vec![0u16; 512];
    let n = unsafe { GetWindowTextW(fg, &mut title_buf) };
    let title = String::from_utf16(&title_buf[..n.max(0) as usize]).unwrap_or_default();
    let mut fg_pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(fg, Some(&mut fg_pid)) };
    log(&format!("캡처: foreground hwnd={:?} pid={} title={:?}", fg, fg_pid, title));

    let elem: IUIAutomationElement = unsafe { automation.GetFocusedElement() }.map_err(|e| {
        log(&format!("캡처: GetFocusedElement 실패: {e}"));
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;

    let walker = unsafe { automation.ControlViewWalker() }.ok();
    log(&format!("캡처: tree walker {}", if walker.is_some() { "OK" } else { "실패" }));

    let mut node = Some(elem);
    let mut depth = 0u32;
    let mut last_whitespace_text: Option<String> = None;

    while let Some(el) = node {
        if depth >= 12 {
            log("캡처: 조상 탐색 깊이 상한(12) — 중단");
            break;
        }
        let name = unsafe { el.CurrentName() }.map(|s| s.to_string()).unwrap_or_default();
        let ctype = unsafe { el.CurrentControlType() }.map(|c| c.0).unwrap_or(0);
        let pid = unsafe { el.CurrentProcessId() }.unwrap_or(-1);
        log(&format!("캡처: 후보(depth={}) name={:?} controlType={} pid={}", depth, name, ctype, pid));

        match element_selection_text(&el) {
            Ok(raw) => {
                let text = raw.trim().to_string();
                log(&format!("캡처: 후보 선택 추출 ({}자)", text.chars().count()));
                if !text.is_empty() && !text.chars().any(|c| c.is_whitespace()) {
                    let fg_hwnd = unsafe { GetForegroundWindow() };
                    log(&format!("캡처: 성공 (depth={})", depth));
                    return Ok((text, fg_hwnd));
                }
                if !text.is_empty() {
                    log(&format!("캡처: 후보 선택은 있으나 규칙 위반 ({:?})", text));
                    last_whitespace_text = Some(text);
                }
            }
            Err(e) => {
                log(&format!("캡처: 후보 실패: {}", e));
            }
        }

        node = walker.as_ref().and_then(|w| unsafe { w.GetParentElement(&el).ok() });
        depth += 1;
    }

    if last_whitespace_text.is_some() {
        log("캡처: 후보 선택만 공백 포함이었음");
        return Err("선택은 한 단어여야 합니다. 공백이 포함된 선택은 조회하지 않습니다.".to_string());
    }
    log("캡처: UIA 판독 실패 — 클립보드 폴백");
    match clipboard_fallback::capture_selection() {
        clipboard_fallback::ClipOutcome::Text(text) => {
            if !text.is_empty() && !text.chars().any(|c| c.is_whitespace()) {
                let fg_hwnd = unsafe { GetForegroundWindow() };
                log(&format!("캡처: 클립보드 폴백 성공 ({}자)", text.chars().count()));
                return Ok((text, fg_hwnd));
            }
            log("캡처: 클립보드 폴백 — 공백 포함 선택");
            Err("선택은 한 단어여야 합니다. 공백이 포함된 선택은 조회하지 않습니다.".to_string())
        }
        clipboard_fallback::ClipOutcome::NoSelection => {
            log("캡처: 클립보드 폴백 — 선택 없음");
            Err("선택된 텍스트가 없습니다. 텍스트를 선택한 뒤 단축키를 눌러 주세요.".to_string())
        }
        clipboard_fallback::ClipOutcome::Failed => {
            log("캡처: 클립보드 폴백 실패");
            Err("이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string())
        }
    }
}

const POPUP_MARGIN: f32 = 28.0;

fn popup_outer(
    position: popup_card::PopupPosition,
    win_w: f32,
    win_h: f32,
    origin: (f32, f32),
    size: (f32, f32),
) -> egui::Pos2 {
    match position {
        PopupPosition::Center => egui::Pos2::new(
            origin.0 + (size.0 - win_w) * 0.5,
            origin.1 + (size.1 - win_h) * 0.35,
        ),
        PopupPosition::TopLeft => egui::Pos2::new(origin.0 + POPUP_MARGIN, origin.1 + POPUP_MARGIN),
        PopupPosition::TopRight => egui::Pos2::new(
            origin.0 + size.0 - win_w - POPUP_MARGIN,
            origin.1 + POPUP_MARGIN,
        ),
        PopupPosition::BottomLeft => egui::Pos2::new(
            origin.0 + POPUP_MARGIN,
            origin.1 + size.1 - win_h - POPUP_MARGIN,
        ),
        PopupPosition::BottomRight => egui::Pos2::new(
            origin.0 + size.0 - win_w - POPUP_MARGIN,
            origin.1 + size.1 - win_h - POPUP_MARGIN,
        ),
    }
}

fn cfg_position(cfg: &Config) -> popup_card::PopupPosition {
    match cfg.position {
        settings::PositionChoice::Center => PopupPosition::Center,
        settings::PositionChoice::TopLeft => PopupPosition::TopLeft,
        settings::PositionChoice::TopRight => PopupPosition::TopRight,
        settings::PositionChoice::BottomLeft => PopupPosition::BottomLeft,
        settings::PositionChoice::BottomRight => PopupPosition::BottomRight,
    }
}

fn show_popup(text: &str, fg_hwnd: HWND, cfg: &Config) {
    log("show_popup 진입");
    let hmon = unsafe { MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT::default(),
        rcWork: RECT::default(),
        dwFlags: 0,
    };
    let ok = unsafe { GetMonitorInfoW(hmon, &mut mi) };
    if !ok.as_bool() {
        eprintln!("[실앱] GetMonitorInfoW 실패 — 중앙 폴백");
    }

    let dpi_scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let size_w = ((mi.rcMonitor.right - mi.rcMonitor.left) as f32) / dpi_scale;
    let size_h = ((mi.rcMonitor.bottom - mi.rcMonitor.top) as f32) / dpi_scale;
    let origin = (mi.rcMonitor.left as f32 / dpi_scale, mi.rcMonitor.top as f32 / dpi_scale);

    let win_w = CARD_W;
    let win_h = CARD_H_FALLBACK;
    let outer = popup_outer(cfg_position(cfg), win_w, win_h, origin, (size_w, size_h));

    let db_path = resolve_db();
    let conn = db_path
        .map(|p| rusqlite::Connection::open(&p).ok())
        .flatten();

    let entry;
    let candidates: Option<Vec<String>>;
    let callback;
    if let Some(conn) = conn {
        let result = uimideul::lookup_entry(&conn, text);
        candidates = result.candidates.clone();
        entry = entry_from(&text, result.entry);
        callback = Some(Box::new(move |word: &str| {
            let r = uimideul::lookup_entry(&conn, word);
            entry_from(word, r.entry)
        }) as popup_card::WordLookup);
    } else {
        eprintln!("[실앱] DB 못 찾음 — 노트 카드로 표시");
        entry = Entry::empty(text);
        candidates = None;
        callback = None;
    }

    let debug = std::env::var("UIMIDEUL_DEBUG").map(|v| v == "1").unwrap_or(false);
    let footer = "".to_string();
    let dark = settings::dark_theme(cfg);

    IN_POPUP.store(true, Ordering::Relaxed);
    let initial = Some(outer);
    let _ = run_popup(
        "의미들",
        cfg_position(cfg),
        entry,
        candidates,
        callback,
        footer,
        debug,
        None,
        initial,
        dark,
        None,
    );
    IN_POPUP.store(false, Ordering::Relaxed);
    log("show_popup 종료");
}

fn show_notice(message: &str, fg_hwnd: HWND, cfg: &Config) {
    let hmon = unsafe { MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: RECT::default(),
        rcWork: RECT::default(),
        dwFlags: 0,
    };
    let ok = unsafe { GetMonitorInfoW(hmon, &mut mi) };
    if !ok.as_bool() {
        eprintln!("[실앱] GetMonitorInfoW 실패 — 중앙 폴백");
    }

    let dpi_scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let size_w = ((mi.rcMonitor.right - mi.rcMonitor.left) as f32) / dpi_scale;
    let size_h = ((mi.rcMonitor.bottom - mi.rcMonitor.top) as f32) / dpi_scale;
    let origin = (mi.rcMonitor.left as f32 / dpi_scale, mi.rcMonitor.top as f32 / dpi_scale);

    let win_w = CARD_W;
    let win_h = CARD_H_FALLBACK;
    let outer = popup_outer(cfg_position(cfg), win_w, win_h, origin, (size_w, size_h));

    let dark = settings::dark_theme(cfg);
    let _ = run_popup(
        "의미들",
        cfg_position(cfg),
        Entry::empty("의미들"),
        None,
        None,
        "".to_string(),
        false,
        None,
        Some(outer),
        dark,
        Some(message.to_string()),
    );
}

fn entry_from(word: &str, data: Option<uimideul::EntryData>) -> Entry {
    match data {
        Some(d) => Entry {
            word: d.word.clone(),
            hanja: d.hanja.clone(),
            romanized: d.romanized.clone(),
            pos: d.pos.clone(),
            meanings: d.meanings.iter().map(|m| Meaning {
                definition: m.definition.clone(),
                example: m.example.clone(),
                example_translation: m.example_translation.clone(),
            }).collect(),
            synonyms: d.synonyms.clone(),
            related: d.related.clone(),
            notfound: false,
        },
        None => Entry::empty(word),
    }
}

fn resolve_db() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("UIMIDEUL_DB") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join("data/ko_core.db");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    let cwd = PathBuf::from("data/ko_core.db");
    if cwd.exists() {
        return Some(cwd);
    }
    None
}

fn register_capture_hotkey(hwnd: HWND, cfg: &Config) -> Result<()> {
    unsafe { UnregisterHotKey(Some(hwnd), ID_CAPTURE) }.ok();
    let combo = settings::config_combo_str(cfg.hotkey_modifiers, cfg.hotkey_vk);
    let r = register_hotkey(hwnd, ID_CAPTURE, cfg.hotkey_modifiers, cfg.hotkey_vk, &combo);
    log(&format!("단축키 재등록: {} → {}", combo, if r.is_ok() { "OK" } else { "FAIL" }));
    r
}




fn run_popup_child(text: &str) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let fg = GetForegroundWindow();
        let cfg = settings::load_config();

        show_popup(text, fg, &cfg);
    }
}

fn run_notice_child(message: &str) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let fg = GetForegroundWindow();
        let cfg = settings::load_config();
        show_notice(message, fg, &cfg);
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--settings" {
        log("자식 모드: --settings");
        settings::run_settings().ok();
        log("설정 창 종료");
        if settings::QUIT_REQUESTED.load(Ordering::Relaxed) {
            std::process::exit(SETTINGS_EXIT_QUIT_CODE);
        }
        return Ok(());
    }
    if args.len() >= 3 && args[1] == "--popup" {
        let text = args[2..].join(" ");
        log(format!("자식 모드: --popup ({}자)", text.chars().count()).as_str());
        run_popup_child(&text);
        log("팝업 종료");
        return Ok(());
    }
    if args.len() >= 3 && args[1] == "--notice" {
        let message = args[2..].join(" ");
        log(format!("자식 모드: --notice ({}자)", message.chars().count()).as_str());
        run_notice_child(&message);
        log("안내 메시지 종료");
        return Ok(());
    }
    if args.len() >= 5 && args[1] == "--float-button" {
        let x = args[2].parse().unwrap_or(0.0);
        let y = args[3].parse().unwrap_or(0.0);
        let dark = args[4] == "1";
        log(format!("자식 모드: --float-button ({x:.0},{y:.0})").as_str());
        float_button::run_float_button(x, y, dark).ok();
        log("떠 있는 버튼 종료");
        return Ok(());
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let wnd_class = WNDCLASSW {
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: HINSTANCE::default(),
            hIcon: Default::default(),
            hCursor: Default::default(),
            hbrBackground: Default::default(),
            lpszMenuName: windows::core::PCWSTR::null(),
            lpszClassName: w!("의미들_Class"),
        };
        let registered = RegisterClassW(&wnd_class);
        if registered == 0 {
            eprintln!("RegisterClassW 실패 (GetLastError={:?})", GetLastError());
            return Err(windows::core::Error::from_thread());
        }

        let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("의미들_Class"),
                w!("의미들"),
                WINDOW_STYLE(0),
                0, 0, 0, 0,
                None::<HWND>,
                None::<windows::Win32::UI::WindowsAndMessaging::HMENU>,
                Some(HINSTANCE::default()),
                None::<*const std::ffi::c_void>,
        )?
        ;

        let mut cfg = settings::load_config();
        register_capture_hotkey(hwnd, &cfg)?;

        let excluded_arc: Arc<RwLock<Vec<String>>> = Arc::new(RwLock::new(Vec::new()));
        sync_excluded(&cfg, &excluded_arc);
        let (cand_tx, cand_rx) = mpsc::channel::<mouse_hook::SelectionCandidate>();
        let mut hook = if cfg.float_button_enabled {
            mouse_hook::MouseHook::start(excluded_arc.clone(), cand_tx.clone())
        } else {
            None
        };
        log("메인 루프 시작 — 트레이 + 핫키 준비 완료");

        let mut tray = None;
        if let Some(icon) = make_icon() {
            let menu = tray_icon::menu::Menu::new();
            let settings_item = tray_icon::menu::MenuItem::with_id("settings", "설정", true, None);
            let quit_item = tray_icon::menu::MenuItem::with_id("quit", "종료", true, None);
            let separator = tray_icon::menu::PredefinedMenuItem::separator();
            let _ = menu.append(&settings_item);
            let _ = menu.append(&separator);
            let _ = menu.append(&quit_item);

            let tray_icon = tray_icon::TrayIconBuilder::new()
                .with_tooltip("의미들")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_menu_on_right_click(true)
                .with_icon(icon);
            if let Ok(t) = tray_icon.build() {
                tray = Some(t);
            } else {
                eprintln!("[실앱] 트레이 아이콘 생성 실패");
            }
        } else {
            eprintln!("[실앱] 트레이 아이콘 없음 — 트레이 기능 비활성화");
        }

        println!("의미들 — {} 선택 텍스트 분석.",
            settings::config_combo_str(cfg.hotkey_modifiers, cfg.hotkey_vk));

        let mut msg = MSG::default();
        let mut esc_held = false;
        loop {
            if settings::QUIT_REQUESTED.load(Ordering::Relaxed) {
                break;
            }
            let esc = (unsafe { GetAsyncKeyState(0x1B) } as u16 & 0x8000) != 0;
            if esc && !esc_held {
                if let Some(mut child) = POPUP_CHILD.lock().unwrap().take() {
                    log("Esc 닫힘 — 팝업 프로세스 정지");
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            esc_held = esc;
            let mut has_msg = false;
            while unsafe { PeekMessageW(&mut msg, None::<HWND>, 0, 0, PM_REMOVE).0 != 0 } {
                has_msg = true;
                let _ = unsafe { TranslateMessage(&msg) };
                let _ = unsafe { DispatchMessageW(&msg) };
            }
            if !has_msg {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }

            if let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
                if matches!(
                    ev,
                    tray_icon::TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    }
                ) {
                    while let Ok(_) = tray_icon::TrayIconEvent::receiver().try_recv() {}
                    if SETTINGS_CHILD.lock().unwrap().is_none() {
                        if let Ok(exe) = std::env::current_exe() {
                            log("설정 프로세스 시작 요청");
                            match std::process::Command::new(&exe).arg("--settings").spawn() {
                                Ok(child) => { *SETTINGS_CHILD.lock().unwrap() = Some(child); }
                                Err(e) => { log(&format!("설정 spawn 실패: {}", e)); }
                            }
                        }
                    }
                }
            }

            if let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                match ev.id().as_ref() {
                    "settings" => {
                        while let Ok(_) = tray_icon::TrayIconEvent::receiver().try_recv() {}
                        if SETTINGS_CHILD.lock().unwrap().is_none() {
                            if let Ok(exe) = std::env::current_exe() {
                                log("설정 프로세스 시작 요청");
                                match std::process::Command::new(&exe).arg("--settings").spawn() {
                                    Ok(child) => { *SETTINGS_CHILD.lock().unwrap() = Some(child); }
                                    Err(e) => { log(&format!("설정 spawn 실패: {}", e)); }
                                }
                            }
                        }
                    }
                    "quit" => {
                        settings::QUIT_REQUESTED.store(true, Ordering::Relaxed);
                    }
                    _ => {}
                }
            }

            let settings_child = SETTINGS_CHILD.lock().unwrap().take();
            if let Some(mut child) = settings_child {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        if status.code() == Some(SETTINGS_EXIT_QUIT_CODE) {
                            log("설정 창 종료 요청 → 앱 종료");
                            settings::QUIT_REQUESTED.store(true, Ordering::Relaxed);
                        } else {
                            log("설정 프로세스 종료 감지 → config 재로드");
                        }
                        cfg = settings::load_config();
                        register_capture_hotkey(hwnd, &cfg).ok();
                        sync_excluded(&cfg, &excluded_arc);
                        if cfg.float_button_enabled {
                            if hook.is_none() {
                                hook = mouse_hook::MouseHook::start(excluded_arc.clone(), cand_tx.clone());
                            }
                        } else {
                            hook = None;
                            kill_float_button_child();
                        }
                    }
                    Ok(None) => { *SETTINGS_CHILD.lock().unwrap() = Some(child); }
                    Err(_) => {}
                }
            }

            let float_child = FLOAT_BUTTON_CHILD.lock().unwrap().take();
            if let Some(mut child) = float_child {
                match child.try_wait() {
                    Ok(Some(_)) => { log("떠 있는 버튼 종료 감지"); }
                    Ok(None) => { *FLOAT_BUTTON_CHILD.lock().unwrap() = Some(child); }
                    Err(_) => {}
                }
            }

            while let Ok(cand) = cand_rx.try_recv() {
                if POPUP_CHILD.lock().unwrap().is_none() {
                    spawn_float_button(&cand, &cfg);
                }
            }

            let popup_child = POPUP_CHILD.lock().unwrap().take();
            if let Some(mut child) = popup_child {
                match child.try_wait() {
                    Ok(Some(_)) => { log("팝업 프로세스 종료 감지"); }
                    Ok(None) => { *POPUP_CHILD.lock().unwrap() = Some(child); }
                    Err(_) => {}
                }
            }

            if let Some(outcome) = CAPTURED.lock().unwrap().take() {
                match outcome {
                    CaptureOutcome::Popup(text, _fg_i) => {
                        kill_float_button_child();
                        if POPUP_CHILD.lock().unwrap().is_none() {
                            if let Ok(exe) = std::env::current_exe() {
                                log(&format!("팝업 프로세스 시작 ({}자)", text.chars().count()));
                                match std::process::Command::new(&exe).arg("--popup").arg(&text).spawn() {
                                    Ok(child) => { *POPUP_CHILD.lock().unwrap() = Some(child); }
                                    Err(e) => {
                                        log(&format!("팝업 spawn 실패: {}", e));
                                        if let Ok(exe2) = std::env::current_exe() {
                                            let _ = std::process::Command::new(&exe2).arg("--notice").arg("팝업을 시작하지 못했습니다. 앱을 재실행해 주세요.").spawn()
                                                .map(|child| { *POPUP_CHILD.lock().unwrap() = Some(child); });
                                        }
                                    }
                                }
                            }
                        } else {
                            log("팝업 스킵: 이전 팝업 아직 열림");
                        }
                    }
                    CaptureOutcome::Notice(message) => {
                        if POPUP_CHILD.lock().unwrap().is_none() {
                            if let Ok(exe) = std::env::current_exe() {
                                log(&format!("안내 메시지 프로세스 시작 ({}자)", message.chars().count()));
                                match std::process::Command::new(&exe).arg("--notice").arg(&message).spawn() {
                                    Ok(child) => { *POPUP_CHILD.lock().unwrap() = Some(child); }
                                    Err(e) => { log(&format!("안내 메시지 spawn 실패: {}", e)); }
                                }
                            }
                        } else {
                            log("안내 메시지 스킵: 이전 팝업/안내 아직 열림");
                        }
                    }
                }
            }
        }

        if let Some(mut child) = SETTINGS_CHILD.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(mut child) = POPUP_CHILD.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        kill_float_button_child();
        drop(hook);

        let _ = UnregisterHotKey(Some(hwnd), ID_CAPTURE);

        let _ = tray;

        let _ = settings::save_config(&settings::load_config());
    }
    Ok(())
}
