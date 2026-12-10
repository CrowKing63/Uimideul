use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_C,
    VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};

const SYNTHETIC_INPUT_TAG: usize = u32::from_le_bytes(*b"UDML") as usize;
const CLIPBOARD_POLL_INTERVAL_MS: u64 = 15;
const CLIPBOARD_POLL_TIMEOUT_MS: u64 = 300;

pub enum ClipOutcome {
    Text(String),
    NoSelection,
    Failed,
}

enum ClipRead {
    OpenFailed,
    NoText,
    Text(String),
}

fn key_event(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: SYNTHETIC_INPUT_TAG,
            },
        },
    }
}

fn send_ctrl_c() -> bool {
    let events = [
        key_event(VK_CONTROL, false),
        key_event(VK_C, false),
        key_event(VK_C, true),
        key_event(VK_CONTROL, true),
    ];
    unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) == events.len() as u32 }
}

fn is_terminal_window(hwnd: HWND) -> bool {
    let mut buf = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buf[..len as usize]);
    class == "ConsoleWindowClass" || class == "CASCADIA_HOSTING_WINDOW_CLASS"
}

fn read_clipboard_text() -> ClipRead {
    unsafe {
        if OpenClipboard(None).is_err() {
            return ClipRead::OpenFailed;
        }
        let result = match GetClipboardData(CF_UNICODETEXT.0 as u32) {
            Ok(handle) => {
                let global = HGLOBAL(handle.0);
                let ptr = GlobalLock(global) as *const u16;
                if ptr.is_null() {
                    ClipRead::NoText
                } else {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 {
                        len += 1;
                        if len > 1_000_000 {
                            break;
                        }
                    }
                    let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                    let _ = GlobalUnlock(global);
                    ClipRead::Text(text)
                }
            }
            Err(_) => ClipRead::NoText,
        };
        let _ = CloseClipboard();
        result
    }
}

fn restore_clipboard(old_text: Option<String>) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Some(text) = old_text {
            let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            if let Ok(hglobal) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
                let ptr = GlobalLock(hglobal) as *mut u16;
                if !ptr.is_null() {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
                    let _ = GlobalUnlock(hglobal);
                    let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hglobal.0)));
                }
            }
        }
        let _ = CloseClipboard();
    }
}

fn wait_for_clipboard_change(seq_before: u32) -> bool {
    let mut waited = 0u64;
    loop {
        if unsafe { GetClipboardSequenceNumber() } != seq_before {
            return true;
        }
        if waited >= CLIPBOARD_POLL_TIMEOUT_MS {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(CLIPBOARD_POLL_INTERVAL_MS));
        waited += CLIPBOARD_POLL_INTERVAL_MS;
    }
}

pub fn capture_selection() -> ClipOutcome {
    let fg = unsafe { GetForegroundWindow() };
    if is_terminal_window(fg) {
        return ClipOutcome::Failed;
    }

    let seq_before = unsafe { GetClipboardSequenceNumber() };

    let old_text = match read_clipboard_text() {
        ClipRead::OpenFailed => return ClipOutcome::Failed,
        ClipRead::NoText => None,
        ClipRead::Text(t) => Some(t),
    };

    if !send_ctrl_c() {
        restore_clipboard(old_text);
        return ClipOutcome::Failed;
    }

    if !wait_for_clipboard_change(seq_before) {
        restore_clipboard(old_text);
        return ClipOutcome::NoSelection;
    }

    let new_text = match read_clipboard_text() {
        ClipRead::Text(t) => t,
        _ => String::new(),
    };
    restore_clipboard(old_text);

    let trimmed = new_text.trim().to_string();
    if trimmed.is_empty() {
        ClipOutcome::NoSelection
    } else {
        ClipOutcome::Text(trimmed)
    }
}