// 의미들 UIA PoC — Ctrl+Alt+S 선택 텍스트 캡처, Ctrl+Alt+Q 종료

#![allow(non_snake_case)]

use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{w, Result, IUnknown};
use windows::Win32::Foundation::{
    HWND, HINSTANCE, LPARAM, LRESULT, RECT, WPARAM, GetLastError,
};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, SAFEARRAY,
};
use windows::Win32::System::Ole::SafeArrayDestroy;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTextPattern,
    IUIAutomationTextRange, IUIAutomationTextRangeArray, UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
    PostQuitMessage,
    RegisterClassW, TranslateMessage,
    WM_DESTROY, WM_HOTKEY,
    MSG, WNDCLASSW, WNDCLASS_STYLES, WINDOW_EX_STYLE, WINDOW_STYLE,
};

static QUIT: AtomicBool = AtomicBool::new(false);

const ID_CAPTURE: i32 = 1;
const ID_QUITS: i32 = 2;

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            let id = wparam.0 as i32;
            if id == ID_CAPTURE {
                capture_text();
            } else if id == ID_QUITS {
                QUIT.store(true, Ordering::Relaxed);
                unsafe { PostQuitMessage(0) };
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

fn capture_text() {
    let automation: IUIAutomation = unsafe {
        CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
            .expect("CoCreateInstance IUIAutomation 실패")
    };

    let elem: IUIAutomationElement = match unsafe { automation.GetFocusedElement() } {
        Ok(e) => e,
        Err(e) => {
            println!("[캡처] GetFocusedElement 실패: {e}");
            return;
        }
    };

    let pattern: IUIAutomationTextPattern = match unsafe {
        elem.GetCurrentPatternAs(UIA_TextPatternId)
    } {
        Ok(p) => p,
        Err(_) => {
            println!("[캡처] TextPattern 지원하지 않는 요소 (선택 없거나 UI Automation 불가)");
            return;
        }
    };

    let ranges: IUIAutomationTextRangeArray = match unsafe { pattern.GetSelection() } {
        Ok(r) => r,
        Err(e) => {
            println!("[캡처] GetSelection 실패: {e}");
            return;
        }
    };

    let len = unsafe { ranges.Length() }.unwrap_or(0);
    if len == 0 {
        println!("[캡처] 선택된 범위 없음");
        return;
    }

    let mut text = String::new();
    // 제품 명세: 모니터 결정은 포커스 있는 창의 모니터에서 얻는다 (design-popup-card.md §7,
    // 2026-11-27 변경 — 직전 선택 rect 방식 폐기). 선택 rect는 캡처 검증 목적으로만 남긴다.
    let mut union_rect: Option<RECT> = None;
    for i in 0..len {
        if let Ok(r) = unsafe { ranges.GetElement(i) } {
            if let Ok(bstr) = unsafe { r.GetText(i32::MAX) } {
                text.push_str(&bstr.to_string());
            }
            if let Some(r) = range_bounding_rect(&r) {
                union_rect = Some(match union_rect {
                    Some(u) => RECT { left: u.left.min(r.left), top: u.top.min(r.top), right: u.right.max(r.right), bottom: u.bottom.max(r.bottom) },
                    None => r,
                });
            }
        }
    }

    if text.trim().is_empty() {
        println!("[캡처] 선택 텍스트가 비어 있음");
    } else {
        println!("[캡처] 선택 텍스트:\n{text}");
        if let Some(r) = union_rect {
            println!("[캡처] 선택 rect (디버그): ({},{})-({},{})", r.left, r.top, r.right, r.bottom);
        }
        let fg_hwnd = unsafe { GetForegroundWindow() };
        let mon = unsafe { MonitorFromWindow(fg_hwnd, MONITOR_DEFAULTTONEAREST) };
        println!("[캡처] 포커스 있는 창 (hwnd={fg_hwnd:?}) → monitor={mon:?}");
        // TODO: 클립보드 복사 / 팝업 표시
    }
}

// TextRange 하나의 바운딩 rect(합집합) — 실패 시 None.
// 문서는 GetBoundingRectForRange(textRange)를 명명하지만, windows 크레이트는
// TextRange에만 GetBoundingRectangles()를 노출한다 (같은 COM API의 .NET 표기).
fn range_bounding_rect(range: &IUIAutomationTextRange) -> Option<RECT> {
    let ptr = unsafe { range.GetBoundingRectangles() }.ok()?;
    if ptr.is_null() {
        return None;
    }
    let rect = unsafe { parse_rect_array(ptr) };
    let _ = unsafe { SafeArrayDestroy(ptr) };
    rect
}

// SAFEARRAY<RECT> 파싱 (single dimension). 포인터는 호출 측에서 SafeArrayDestroy 대상.
// SAFETY: 입력은 IUIAutomationTextRange::GetBoundingRectangles가 반환한 SAFEARRAY여야 함.
unsafe fn parse_rect_array(sa_ptr: *const SAFEARRAY) -> Option<RECT> {
    let sa = unsafe { &*sa_ptr };
    if sa.cDims != 1 {
        return None;
    }
    let count = sa.rgsabound[0].cElements as usize;
    if sa.cbElements as usize != std::mem::size_of::<RECT>() {
        return None;
    }
    if sa.pvData.is_null() || count == 0 {
        return None;
    }
    let data = sa.pvData as *const RECT;
    let mut union: Option<RECT> = None;
    for i in 0..count {
        let r = unsafe { *data.offset(i as isize) };
        union = Some(match union {
            Some(u) => RECT { left: u.left.min(r.left), top: u.top.min(r.top), right: u.right.max(r.right), bottom: u.bottom.max(r.bottom) },
            None => r,
        });
    }
    union
}

fn main() -> Result<()> {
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
            lpszClassName: w!("의미들PoC_Class"),
        };

        let registered = unsafe { RegisterClassW(&wnd_class) };
        if registered == 0 {
            let err = GetLastError();
            eprintln!("RegisterClassW 실패 (GetLastError={err:?})");
            return Err(windows::core::Error::from_thread());
        }

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("의미들PoC_Class"),
                w!("의미들 PoC"),
                WINDOW_STYLE(0),
                0, 0, 0, 0,
                None::<HWND>,
                None::<windows::Win32::UI::WindowsAndMessaging::HMENU>,
                Some(HINSTANCE::default()),
                None::<*const std::ffi::c_void>,
            )?
        };

        let modifiers = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0);
        if let Err(e) = unsafe { RegisterHotKey(Some(hwnd), ID_CAPTURE, modifiers, b'S' as u32) } {
            eprintln!("RegisterHotKey (Ctrl+Alt+S) 실패: {e}");
            return Err(e);
        }
        if let Err(e) = unsafe { RegisterHotKey(Some(hwnd), ID_QUITS, modifiers, b'Q' as u32) } {
            eprintln!("RegisterHotKey (Ctrl+Alt+Q) 실패: {e}");
            return Err(e);
        }

        println!("의미들 UIA PoC — Ctrl+Alt+S 선택 텍스트 캡처, Ctrl+Alt+Q 종료");

        let mut msg = MSG::default();
        loop {
            if QUIT.load(Ordering::Relaxed) {
                break;
            }
            let ret = unsafe { GetMessageW(&mut msg, Some(hwnd), 0, 0) };
            let r = ret.0;
            if r == -1 {
                eprintln!("GetMessageW 오류");
                break;
            }
            if r == 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let _ = unsafe { UnregisterHotKey(Some(hwnd), ID_CAPTURE) };
        let _ = unsafe { UnregisterHotKey(Some(hwnd), ID_QUITS) };
    }
    Ok(())
}
