//! 의미들 — 실 앱: UIA 선택 캡처 → 실 데이터 조회 → 팝업 카드
//!
//! - 캡처 단축키 (config, 기본 Ctrl+Alt+S): 선택 텍스트 캡처 → 조회 → 팝업
//! - 트레이 아이콘: 좌클릭(또는 "설정" 메뉴) → 설정 창
//! - 설정 창 닫힘 → config 다시 로드 → 캡처 단축키 재등록 + 자동 시작 적용
//! - config.json (exe 옆, portable): 위치/테마/단축키/자동 시작 반영

#![windows_subsystem = "windows"]
#![allow(non_snake_case)]

#[path = "popup-card.rs"]
mod popup_card;

#[path = "settings.rs"]
mod settings;

#[path = "assets/tray_icon.rs"]
mod tray_icon_asset;

use popup_card::{
    run_popup, CARD_H_FALLBACK, CARD_W, Entry, Meaning, PopupPosition,
};
use settings::Config;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(debug_assertions)]
use std::fs::OpenOptions;
#[cfg(debug_assertions)]
use std::io::Write;
use std::path::PathBuf;

/// 파일 로거 — %LOCALAPPDATA%\uimideul\log.txt에 타임스탬프와 함께 추가
///
/// TODO(임시 진단용): 데드락 디버깅용으로 추가함. 안정화 후 이 함수와 모든
/// `log(...)` 호출부를 함께 제거할 것. (검사 대상: `grep -n "log(" src/real-app.rs`)
///
/// 데드락 디버깅이 끝났다고 판단될 때까지는 release 빌드에도 로그가 남는
/// 게 아니라 debug 빌드에서만 로그를 남기도록 한다 (release 사용자는
/// 로그 파일을 만들지 말아야 함).
#[cfg(debug_assertions)]
fn log(msg: &str) {
    let Some(dir) = std::env::var("LOCALAPPDATA").ok() else {
        return; // LOCALAPPDATA가 없으면 로깅을 조용히 건너뜀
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
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
    PeekMessageW, PostQuitMessage, RegisterClassW, TranslateMessage, PM_REMOVE,
    WM_DESTROY, WM_HOTKEY, MSG, WNDCLASSW, WNDCLASS_STYLES, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;

static IN_POPUP: AtomicBool = AtomicBool::new(false);
static CAPTURED: Mutex<Option<CaptureOutcome>> = Mutex::new(None);

/// 핫키 캡처 결과 — 팝업 자식이 띄울지, 안내 메시지 자식을 띄울지
enum CaptureOutcome {
    Popup(String, isize),
    Notice(String),
}

const ID_CAPTURE: i32 = 1;
// 설정 자식의 종료 코드: 0/기타는 "정상 닫힘", SETTINGS_EXIT_QUIT_CODE는 "앱 종료 요청"
const SETTINGS_EXIT_QUIT_CODE: i32 = 42;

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

// ─────────────────────────── 트레이 아이콘 ───────────────────────────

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

// ─────────────────────────── 자동 시작 (HKCU Run) ───────────────────────────

#[cfg(target_os = "windows")]
fn set_auto_start(exe_path: &str, enable: bool) -> Result<()> {
    use windows::Win32::System::Registry::*;
    use windows::core::HSTRING;
    let path: HSTRING = HSTRING::from(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
    );
    let mut handle = HKEY::default();
    let res = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &path,
            Some(0),
            windows::core::PWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut handle,
            None,
        )
    };
    if res.is_err() {
        return Err(windows::core::Error::from_thread());
    }
    let entry_name: windows::core::HSTRING = windows::core::HSTRING::from("의미들");
    let entry_value: windows::core::HSTRING = windows::core::HSTRING::from(exe_path);
    if enable {
        let bytes: Vec<u8> = entry_value.to_string().encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let res2 = unsafe {
            RegSetValueExW(
                handle,
                &entry_name,
                Some(0),
                REG_SZ,
                Some(&bytes),
            )
        };
        if res2.is_err() {
            let _ = unsafe { RegCloseKey(handle) };
            return Err(windows::core::Error::from_thread());
        }
    } else {
        let _ = unsafe { RegDeleteValueW(handle, &entry_name) };
    }
    let _ = unsafe { RegCloseKey(handle) };
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn set_auto_start(_exe_path: &str, _enable: bool) -> Result<()> {
    Ok(())
}

// ─────────────────────────── 창/핫키 ───────────────────────────

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if id == ID_CAPTURE {
                if !IN_POPUP.load(Ordering::Relaxed) {
                    match capture_text() {
                        Ok((text, fg_hwnd)) => {
                            log(&format!("WM_HOTKEY: 캡처 성공 ({}자)", text.chars().count()));
                            let fg = fg_hwnd.0 as isize;
                            *CAPTURED.lock().unwrap() = Some(CaptureOutcome::Popup(text, fg));
                        }
                        Err(msg) => {
                            log(&format!("WM_HOTKEY: 캡처 실패 — {}", msg));
                            *CAPTURED.lock().unwrap() = Some(CaptureOutcome::Notice(msg));
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// UIA로 선택 텍스트를 캡처한다. 실패 시 안내 메시지를 돌려준다 (§5.3)
fn capture_text() -> std::result::Result<(String, HWND), String> {
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER).ok()
    }
    .ok_or_else(|| {
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;

    let elem: IUIAutomationElement = unsafe { automation.GetFocusedElement() }.map_err(|_| {
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;

    let pattern: IUIAutomationTextPattern = unsafe {
        elem.GetCurrentPatternAs(UIA_TextPatternId)
    }
    .map_err(|_| {
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;

    let ranges = unsafe { pattern.GetSelection() }.map_err(|_| {
        "이 화면에서는 선택 텍스트를 읽을 수 없습니다. 텍스트가 있는 앱에서 다시 시도해 주세요.".to_string()
    })?;
    let len = unsafe { ranges.Length() }.unwrap_or(0);
    if len == 0 {
        return Err("선택된 텍스트가 비어 있습니다. 텍스트를 선택하고 단축키를 눌러 주세요.".to_string());
    }

    let mut text = String::new();
    for i in 0..len {
        if let Ok(r) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { r.GetText(i32::MAX) } {
                text.push_str(&bstr.to_string());
            }
        }
    }

    let text = text.trim().to_string();
    // 긴 선택 정책 (2026-11-28): 트림 후 공백이 남으면 복수 단어 → 조회·팝업 모두 생략.
    if text.is_empty() {
        return Err("선택된 텍스트가 비어 있습니다. 텍스트를 선택하고 단축키를 눌러 주세요.".to_string());
    }
    if text.chars().any(|c| c.is_whitespace()) {
        return Err("선택은 한 단어여야 합니다. 공백이 포함된 선택은 조회하지 않습니다.".to_string());
    }

    let fg_hwnd = unsafe { GetForegroundWindow() };
    Ok((text, fg_hwnd))
}

// 저장된 설정으로 팝업 위치 계산 — 초기 outer position (skip_position 방식)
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

// 실제 팝업 호출 — 현재 스레드에서 블로킹으로 실행된다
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

    // 물리 픽셀 → 논리 픽셀 (egui OuterPosition은 논리 단위)
    let dpi_scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let size_w = ((mi.rcMonitor.right - mi.rcMonitor.left) as f32) / dpi_scale;
    let size_h = ((mi.rcMonitor.bottom - mi.rcMonitor.top) as f32) / dpi_scale;
    let origin = (mi.rcMonitor.left as f32 / dpi_scale, mi.rcMonitor.top as f32 / dpi_scale);

    let win_w = CARD_W;
    let win_h = CARD_H_FALLBACK;
    let outer = popup_outer(cfg_position(cfg), win_w, win_h, origin, (size_w, size_h));

    // 데이터 조회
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

/// 안내 메시지 팝업 호출 — --notice 자식으로 실행된다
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

/// 조회 결과 → 팝업 Entry
fn entry_from(word: &str, data: Option<uimideul::EntryData>) -> Entry {
    match data {
        Some(d) => Entry {
            word: d.word.clone(),
            pos: d.pos.clone(),
            meanings: d.meanings.iter().map(|m| Meaning {
                definition: m.definition.clone(),
                example: m.example.clone(),
            }).collect(),
            synonyms: d.synonyms.clone(),
            notfound: false,
        },
        None => Entry::empty(word),
    }
}

/// DB 경로 — UIMIDEUL_DB 환경 변수 → 실행 파일 옆 → CWD
fn resolve_db() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("UIMIDEUL_DB") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let candidate = parent.join("data/ko_dict.db");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    let cwd = PathBuf::from("data/ko_dict.db");
    if cwd.exists() {
        return Some(cwd);
    }
    None
}

/// 현재 config으로 캡처 단축키 재등록
fn register_capture_hotkey(hwnd: HWND, cfg: &Config) -> Result<()> {
    unsafe { UnregisterHotKey(Some(hwnd), ID_CAPTURE) }.ok();
    let combo = settings::config_combo_str(cfg.hotkey_modifiers, cfg.hotkey_vk);
    let r = register_hotkey(hwnd, ID_CAPTURE, cfg.hotkey_modifiers, cfg.hotkey_vk, &combo);
    log(&format!("단축키 재등록: {} → {}", combo, if r.is_ok() { "OK" } else { "FAIL" }));
    r
}




/// 자식 프로세스: 팝업 조회 + 표시 (메인 스레드)
fn run_popup_child(text: &str) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        // 포어그라운드 윈도우로 모니터 결정 (자식이 시작할 때 아직 같은 창)
        let fg = GetForegroundWindow();
        let cfg = settings::load_config();

        // 팝업 표시 (블로킹 — 창 닫히면 반환)
        show_popup(text, fg, &cfg);
    }
}

/// 자식 프로세스: 안내 메시지 팝업 (메인 스레드)
fn run_notice_child(message: &str) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let fg = GetForegroundWindow();
        let cfg = settings::load_config();
        show_notice(message, fg, &cfg);
    }
}

fn main() -> Result<()> {
    // ── 자식 프로세스 모드 (별트 프로세스) ───────────────────────────
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "--settings" {
        log("자식 모드: --settings");
        settings::run_settings().ok();
        log("설정 창 종료");
        if settings::QUIT_REQUESTED.load(Ordering::Relaxed) {
            // 자식이 자체 프로세스 내에서 set한 종료 요청이 메인 프로세스에 안 전달됨
            // (멀티 프로세스 구조) — 종료 코드로 부모에게 전달해 메인 앱을 종료시킨다.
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

        // 설정 로드
        let mut cfg = settings::load_config();
        // 핫키 등록 (캡처는 config 따름)
        register_capture_hotkey(hwnd, &cfg)?;
        log("메인 루프 시작 — 트레이 + 핫키 준비 완료");

        // 트레이 아이콘 (c2 mini-card 컨셉)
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
            // Esc 폴링 — 팝업(또는 안내) 자식이 떠 있으면 닫는다. 창은 NOACTIVATE라 포커스 키 이벤트를 받지 못해
            // GetAsyncKeyState로 감지하고 자식 프로세스를 정지시킨다(팝업 자체의 리페인트 폴링과는 독립적).
            let esc = (unsafe { GetAsyncKeyState(0x1B) } as u16 & 0x8000) != 0;
            if esc && !esc_held {
                if let Some(mut child) = POPUP_CHILD.lock().unwrap().take() {
                    log("Esc 닫힘 — 팝업 프로세스 정지");
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            esc_held = esc;
            // PeekMessageW (non-blocking) + short sleep — ensures tray events are
            // processed even if no Win32 message arrives after a tray click.
            let mut has_msg = false;
            while unsafe { PeekMessageW(&mut msg, None::<HWND>, 0, 0, PM_REMOVE).0 != 0 } {
                has_msg = true;
                let _ = unsafe { TranslateMessage(&msg) };
                let _ = unsafe { DispatchMessageW(&msg) };
            }
            if !has_msg {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }

            // 트레이 좌클릭 → 설정
            if let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
                if matches!(
                    ev,
                    tray_icon::TrayIconEvent::Click {
                        button: tray_icon::MouseButton::Left,
                        button_state: tray_icon::MouseButtonState::Up,
                        ..
                    }
                ) {
                    // drain stale click events queued before the window opened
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

            // 트레이 메뉴 항목 클릭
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

            // 설정 창 닫힘 → config 재로드로드 + 단축키 재등록 (메인 스레드에서)
            // 주의: if let 스크루티의 lock 가드가 블록 끝까지 살면 안 됨 —
            //       take() 결과를 먼저 변수로 받아 가드를 여기서 놓는다 (이중 잠금 데드락 방지).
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
                        if let Ok(exe) = std::env::current_exe() {
                            set_auto_start(&exe.to_string_lossy(), cfg.auto_start).ok();
                        }
                    }
                    Ok(None) => { *SETTINGS_CHILD.lock().unwrap() = Some(child); }
                    Err(_) => {}
                }
            }

            // 팝업 자식 프로세스 종료 감지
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
                        if POPUP_CHILD.lock().unwrap().is_none() {
                            if let Ok(exe) = std::env::current_exe() {
                                log(&format!("팝업 프로세스 시작 ({}자)", text.chars().count()));
                                match std::process::Command::new(&exe).arg("--popup").arg(&text).spawn() {
                                    Ok(child) => { *POPUP_CHILD.lock().unwrap() = Some(child); }
                                    Err(e) => {
                                        log(&format!("팝업 spawn 실패: {}", e));
                                        // 팝업 spawn 실패도 §5.3 대상 — 안내 메시지로 시도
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

        // 정리
        // 트레이 메뉴/핫키로 종료할 땐 열려 있는 자식 프로세스(설정·팝업)를 직접 죽여야 한다
        // — 자식은 메인이 죽어도 살아남아 설정 창이 그대로 남는다.
        if let Some(mut child) = SETTINGS_CHILD.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(mut child) = POPUP_CHILD.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }

        let _ = UnregisterHotKey(Some(hwnd), ID_CAPTURE);

        // 트레이 아이콘은 Drop으로 자동 제거
        let _ = tray;

        // config를 최종 반영해서 저장 (on_exit에서 이미 저장되지만 이중 방어)
        let _ = settings::save_config(&settings::load_config());
    }
    Ok(())
}
