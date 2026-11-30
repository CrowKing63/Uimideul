//! 의미들 — 팝업 카드 렌더러 (샘플·실앱 공유 모듈)
//!
//! 샘플(`의미들-샘플` — src/main.rs)과 실앱(`의미들` — src/real-app.rs)이 이 모듈을 공유한다.
//! - 무경계선·투명·항상-최상위 윈도우, WS_EX_NOACTIVATE(포커스 비탈취) + WS_EX_TOOLWINDOW
//! - 닫기: × 버튼 클릭 또는 Esc — NOACTIVATE 창이라 키 이벤트를 수신하지 못하므로 GetAsyncKeyState로 폴링
//! - 카드: 라운딩 모서리, **최대 높이 한도 + 내부 스크롤** (모니터 높이의 65%)
//! - 헤더(단어 + ×) 고정 핀, 품사 배지·의미 목록·동의어·푸터는 스크롤 영역
//!
//! 페이지 모드:
//! - 엔트리 모드 — 단어 → 뜻풀이/예문/동의어 카드. 동의어 칩 클릭 → 해당 항목으로 교체.
//! - 후보 모드 (§5.2) — 복합어 분할로 2개 이상 후보: 헤드워드는 원래 선택 단어 유지,
//!   가운데 라벨 "단어를 선택해 보세요", 하단 칩 목록 (최대 8개 + "…"). 칩 클릭 → 엔트리 교체.
//! - 단어 없음 — 엔트리가 None일 때 노트만 렌더링.

use eframe::NativeOptions;
use egui::{
    Align, Color32, PointerButton, Pos2, Rect, Sense, StrokeKind, UiBuilder, Vec2, ViewportCommand,
};

// ─────────────────────────── 데이터 타입 ───────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct Meaning {
    pub definition: String,
    pub example: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub word: String,
    pub pos: Vec<String>,
    pub meanings: Vec<Meaning>,
    pub synonyms: Vec<String>,
    /// 항목 없음 플래그 — 카드는 노트만 렌더링한다
    pub notfound: bool,
}

impl Entry {
    pub fn empty(word: &str) -> Self {
        Self {
            word: word.to_string(),
            pos: Vec::new(),
            meanings: Vec::new(),
            synonyms: Vec::new(),
            notfound: true,
        }
    }
}

/// 칩 클릭 콜백 — 해당 단어의 엔트리를 돌려준다 (없으면 단어 없음 엔트리)
pub type WordLookup = Box<dyn FnMut(&str) -> Entry + Send>;

// ─────────────────────────── 위치 ───────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PopupPosition {
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// UIMIDEUL_POSITION 환경 변수에서 파생 (샘플 편의 — 실앱은 기본 중앙)
pub fn position_from_env() -> PopupPosition {
    match std::env::var("UIMIDEUL_POSITION")
        .map(|v| v.to_ascii_lowercase())
        .as_deref()
    {
        Ok("top-left") => PopupPosition::TopLeft,
        Ok("top-right") => PopupPosition::TopRight,
        Ok("bottom-left") => PopupPosition::BottomLeft,
        Ok("bottom-right") => PopupPosition::BottomRight,
        _ => PopupPosition::Center,
    }
}

/// 위치를 정해서 창의 외곽 좌표 반환 (모니터 크기 기준)
fn popup_outer(pos: PopupPosition, win_w: f32, win_h: f32, msize: egui::Vec2) -> egui::Pos2 {
    const MARGIN: f32 = 16.0;
    match pos {
        PopupPosition::Center => egui::Pos2::new(
            (msize.x - win_w) * 0.5,
            (msize.y - win_h) * 0.35,
        ),
        PopupPosition::TopLeft => egui::Pos2::new(MARGIN, MARGIN),
        PopupPosition::TopRight => egui::Pos2::new(msize.x - win_w - MARGIN, MARGIN),
        PopupPosition::BottomLeft => egui::Pos2::new(MARGIN, msize.y - win_h - MARGIN),
        PopupPosition::BottomRight => egui::Pos2::new(
            msize.x - win_w - MARGIN,
            msize.y - win_h - MARGIN,
        ),
    }
}

// ── DWM: 무경계선 투명 창에 붙는 시스템 그림자·테두리 제거 ──
#[cfg(target_os = "windows")]
mod dwm {
    use std::os::raw::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct DwmMargins {
        pub cx_left_window: i32,
        pub cy_top_window: i32,
        pub cx_right_window: i32,
        pub cy_bottom_window: i32,
    }

    // -1 마진 = 클라이언트 영역으로 프레임을 확장 → DWM 그림자/테두리 그려지지 않음
    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmExtendFrameIntoClientArea(
            hwnd: *mut c_void,
            margins: *const DwmMargins,
        ) -> i32;
        // attr 34 = DWMWA_BORDER_COLOR (Win11) — 0xFFFFFFFE(NONE)로 회색 테두리 제거
        pub fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attr: u32,
            data: *const c_void,
            size: u32,
        ) -> i32;
    }

    // winit의 1px 스트립을 없애려면 프레임 재계산이 필요
    #[link(name = "user32")]
    extern "system" {
        pub fn SetWindowPos(
            hwnd: *mut c_void,
            hwnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> bool;
    }

    // WS_EX_NOACTIVATE — 창이 절대 활성(포커스) 창이 되지 않음 (툴팁 방식)
    pub const GWL_EXSTYLE: i32 = -20;
    pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    // WS_EX_TOOLWINDOW — 작업표시줄/Alt+Tab에서 제외
    pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

    #[link(name = "user32")]
    extern "system" {
        pub fn GetWindowLongPtrW(hwnd: *mut c_void, index: i32) -> isize;
        pub fn SetWindowLongPtrW(hwnd: *mut c_void, index: i32, new_style: isize) -> isize;
    }

    pub const SWP_RECALC_FRAME: u32 = 0x0217; // NOMOVE|NOSIZE|NOZORDER|NOACTIVATE|FRAMECHANGED

    pub const NO_SHADOW: DwmMargins = DwmMargins {
        cx_left_window: -1,
        cy_top_window: -1,
        cx_right_window: -1,
        cy_bottom_window: -1,
    };

    // NOACTIVATE 창은 포커스 키 이벤트를 받지 못한다 — Esc는 GetAsyncKeyState로 폴링해야 한다
    #[link(name = "user32")]
    extern "system" {
        pub fn GetAsyncKeyState(vkey: i32) -> i16;
    }
}

/// Windows: VK 키 상태 (key down은 high bit 기준)
#[cfg(target_os = "windows")]
unsafe fn get_async_key_state(vkey: i32) -> bool {
    (dwm::GetAsyncKeyState(vkey) as u16 & 0x8000) != 0
}

#[cfg(not(target_os = "windows"))]
unsafe fn get_async_key_state(_vkey: i32) -> bool {
    false
}

const VK_ESCAPE: i32 = 0x1B;

// 레이아웃 상수 (논리 픽셀)
pub const CARD_W: f32 = 392.0; // 카드 폭
pub const CARD_RADIUS: f32 = 16.0;
const PAD_X: f32 = 22.0;
const PAD_TOP: f32 = 20.0;
const PAD_BOTTOM: f32 = 18.0;
/// 헤더(단어 + ×) 고정 높이
const HEADER_H: f32 = 34.0;
/// 카드 최대 높이 캡 비율 — 모니터 높이의 65% (docs/design-popup-card.md §7)
const CARD_CAP_RATIO: f32 = 0.65;
/// 모니터 크기를 아직 모르는 첫 프레임용 폴백
pub const CARD_H_FALLBACK: f32 = 320.0;
/// 복합어 후보 최대 표시 개수 (§5.2 — 측정상 최대 후보 3, 8개 캡으로 여유)
pub const MAX_CANDIDATES: usize = 8;

// ─────────────────────────── 앱 ───────────────────────────

#[derive(Clone, Copy)]
struct DragState {
    start_screen: Pos2,
    start_outer: Pos2,
}

/// 팝업 카드 앱 — 샘플과 실앱이 같은 렌더러·상태 머신을 공유
pub struct PopupApp {
    position: PopupPosition,
    entry: Entry,
    candidates: Option<Vec<String>>,
    /// 후보 모드에서 헤드워드(원래 선택 단어) — 그 외엔 entry.word와 동일
    title: String,
    callback: Option<WordLookup>,
    footer_right: String,
    debug: bool,
    scroll_hint: Option<f32>,

    card_h: f32,
    content_h: f32,
    scroll_y: f32,
    centered: bool,
    drag: Option<DragState>,
    hwnd: Option<isize>,
    last_outer: Option<Pos2>,
    user_dragged: bool,
    /// true면 실앱처럼 외부에서 위치를 지정 — 중앙 정렬/재중앙 스킵
    skip_position: bool,
    /// 다크 테마 여부
    dark_theme: bool,
    /// notice 모드 — Some(메시지)면 안내 메시지 카드로 렌더링하고 3초 후 자동 닫기
    notice: Option<String>,
    notice_started: Option<std::time::Instant>,
    /// Esc 폴링 edge-trigger 상태
    esc_down: bool,
}

impl PopupApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        position: PopupPosition,
        entry: Entry,
        candidates: Option<Vec<String>>,
        callback: Option<WordLookup>,
        footer_right: String,
        debug: bool,
        scroll_hint: Option<f32>,
        initial_position: Option<Pos2>,
        dark_theme: bool,
        notice: Option<String>,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
            CARD_W,
            CARD_H_FALLBACK,
        )));

        #[cfg(target_os = "windows")]
        if let Some(window) = cc.winit_window() {
            use winit::platform::windows::WindowExtWindows as _;
            window.set_undecorated_shadow(false);
        }

        // DWM 시스템 그림자·테두리 제거 + 툴립 동작 — hwnd는 매 프레임 NOACTIVATE 재확인에 필요하다
        let mut hwnd_keep: Option<isize> = None;
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(w) = handle.as_raw() {
                    let hwnd = w.hwnd.get() as *mut std::os::raw::c_void;
                    unsafe {
                        dwm::DwmExtendFrameIntoClientArea(hwnd, &dwm::NO_SHADOW);
                        let border_none: u32 = 0xFFFF_FFFE;
                        dwm::DwmSetWindowAttribute(
                            hwnd,
                            34,
                            &border_none as *const _ as *const std::os::raw::c_void,
                            4,
                        );
                        dwm::SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            0, 0, 0, 0,
                            dwm::SWP_RECALC_FRAME,
                        );
                        dwm::SetWindowLongPtrW(
                            hwnd,
                            dwm::GWL_EXSTYLE,
                            (dwm::GetWindowLongPtrW(hwnd, dwm::GWL_EXSTYLE) as u32
                                | dwm::WS_EX_NOACTIVATE
                                | dwm::WS_EX_TOOLWINDOW) as isize,
                        );
                    }
                    hwnd_keep = Some(w.hwnd.get() as isize);
                }
            }
        }

        if let Some(pos) = initial_position {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
        }

        let title = entry.word.clone();
        Self {
            position,
            title,
            entry,
            candidates,
            callback,
            footer_right,
            debug,
            scroll_hint,
            card_h: CARD_H_FALLBACK,
            content_h: 0.0,
            scroll_y: 0.0,
            centered: false,
            drag: None,
            hwnd: hwnd_keep,
            last_outer: None,
            user_dragged: false,
            skip_position: initial_position.is_some(),
            dark_theme,
            notice_started: notice.as_ref().map(|_| std::time::Instant::now()),
            notice,
            esc_down: false,
        }
    }

    /// 모니터 정보가 준비되면 한 번만 위치 배치
    fn center_if_ready(&mut self, ctx: &egui::Context) -> bool {
        if self.centered {
            return true;
        }
        if self.skip_position {
            self.centered = true;
            return true;
        }
        let win_w = CARD_W;
        let win_h = self.card_h;
        if let Some(msize) = ctx.input(|i| i.viewport().monitor_size) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(popup_outer(
                self.position, win_w, win_h, msize,
            )));
            self.centered = true;
        }
        self.centered
    }

    fn card_cap(&self, ctx: &egui::Context) -> f32 {
        ctx.input(|i| i.viewport().monitor_size)
            .map(|m| m.y * CARD_CAP_RATIO)
            .unwrap_or(CARD_H_FALLBACK)
    }

    fn recenter_for_card_h(&mut self, ctx: &egui::Context) {
        if !self.centered || self.user_dragged || self.skip_position {
            return;
        }
        let win_w = CARD_W;
        let win_h = self.card_h;
        if let Some(msize) = ctx.input(|i| i.viewport().monitor_size) {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(popup_outer(
                self.position, win_w, win_h, msize,
            )));
        }
    }
}

// ─────────────────────────── eframe::App ───────────────────────────

impl eframe::App for PopupApp {
    // eframe 기본값은 rgba(12,12,12,180) — 카드 둥근 모서리 바깥으로 어두운 레이어가 비친다.
    // 윈도우는 투명으로 둘 것이므로 완전 투명으로 덮어쓴다.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();

        // ── Esc 폴링 — NOACTIVATE 창은 키 이벤트를 받지 못하므로 GetAsyncKeyState로 감지 ──
        let esc_pressed = unsafe { get_async_key_state(VK_ESCAPE) };
        if esc_pressed && !self.esc_down {
            self.esc_down = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.esc_down = esc_pressed;
        ctx.request_repaint_after(std::time::Duration::from_millis(50));

        // ── notice 모드 — 안내 메시지 카드 (3초 자동 닫기, §5.3) ──
        if let Some(notice_msg) = self.notice.clone() {
            let elapsed = self.notice_started.map(|s| s.elapsed()).unwrap_or_default();
            if elapsed >= std::time::Duration::from_secs(3) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));

            #[cfg(target_os = "windows")]
            if let Some(hwnd) = self.hwnd {
                unsafe {
                    let cur = dwm::GetWindowLongPtrW(hwnd as *mut std::os::raw::c_void, dwm::GWL_EXSTYLE) as u32;
                    let want = dwm::WS_EX_NOACTIVATE | dwm::WS_EX_TOOLWINDOW;
                    if (cur & want) != want {
                        dwm::SetWindowLongPtrW(
                            hwnd as *mut std::os::raw::c_void,
                            dwm::GWL_EXSTYLE,
                            (cur | want) as isize,
                        );
                    }
                }
            }

            if !self.center_if_ready(&ctx) {
                return;
            }

            let tok = tokens::tokens(self.dark_theme);
            let pad_x = PAD_X;
            let pad_top = PAD_TOP;
            let pad_bottom = PAD_BOTTOM;
            let header_h = HEADER_H;
            let text_w = CARD_W - 2.0 * pad_x;

            let mut close_clicked = false;
            let galley = root_ui.painter().layout(
                notice_msg.clone(),
                egui::FontId::proportional(14.5),
                tok.text_meaning,
                text_w,
            );
            let msg_h = galley.size().y;
            // 메시지 줄 수만큼 높이 추정 (폰트 지터 0.5 + 간격)
            let full_h = pad_top + header_h + 14.0 + msg_h + 20.0 + 1.0 + 12.0 + 20.0 + pad_bottom;

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
                .show(root_ui, |ui| {
                    let card = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(CARD_W, self.card_h));
                    ui.painter().rect(
                        card,
                        CARD_RADIUS,
                        tok.card_bg,
                        egui::Stroke::new(1.0, tok.border),
                        StrokeKind::Middle,
                    );

                    // 헤더 — "의미들" 제목 + ×
                    let header_rect = Rect::from_min_size(Pos2::new(pad_x, pad_top), Vec2::new(text_w, header_h));
                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(header_rect)
                            .layout(egui::Layout::top_down(Align::LEFT)),
                        |ui| {
                            let close_size = Vec2::new(26.0, 26.0);
                            ui.horizontal(|ui| {
                                ui.add(egui::Label::new(
                                    egui::RichText::new("의미들").size(20.0).strong().color(tok.text_primary),
                                ));
                                ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                                    let (close_rect, resp) = ui.allocate_exact_size(close_size, Sense::click());
                                    if resp.hovered() {
                                        ui.painter().rect(close_rect, 8.0, tok.hover_bg, egui::Stroke::NONE, StrokeKind::Middle);
                                    }
                                    let mid = close_rect.center();
                                    let c = if resp.hovered() { tok.text_secondary } else { tok.text_muted };
                                    ui.painter().line_segment([mid - Vec2::new(5.0, 5.0), mid + Vec2::new(5.0, 5.0)], egui::Stroke::new(1.6, c));
                                    ui.painter().line_segment([mid + Vec2::new(-5.0, 5.0), mid + Vec2::new(5.0, -5.0)], egui::Stroke::new(1.6, c));
                                    if resp.clicked() {
                                        close_clicked = true;
                                    }
                                });
                            });
                        },
                    );

                    // 본문 메시지 — content scope로 위치를 정확하게
                    let content_rect = Rect::from_min_size(
                        Pos2::new(pad_x, pad_top + header_h + 14.0),
                        Vec2::new(text_w, msg_h),
                    );
                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(content_rect)
                            .layout(egui::Layout::top_down(Align::LEFT)),
                        |ui| {
                            let (msg_rect, _) = ui.allocate_exact_size(Vec2::new(text_w, msg_h), Sense::hover());
                            ui.painter().galley(msg_rect.min, galley.clone(), tok.text_meaning);
                        },
                    );

                    // 푸터: 헤어라인 + 자동 사라짐 안내용
                    let footer_rect = Rect::from_min_size(
                        Pos2::new(pad_x, pad_top + header_h + 14.0 + msg_h + 20.0),
                        Vec2::new(text_w, 20.0),
                    );
                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(footer_rect)
                            .layout(egui::Layout::top_down(Align::LEFT)),
                        |ui| {
                            let (foot_rect, _) = ui.allocate_exact_size(Vec2::new(text_w, 20.0), Sense::hover());
                            ui.painter().hline(foot_rect.x_range(), foot_rect.min.y, egui::Stroke::new(1.0, tok.hairline));
                            ui.horizontal(|ui| {
                                ui.add(egui::Label::new(
                                    egui::RichText::new("자동으로 잠시 후 사라집니다").size(12.0).color(tok.text_muted),
                                ));
                            });
                        },
                    );
                });

            // 높이 측정 → resize
            if (full_h - self.card_h).abs() > 1.5 {
                self.card_h = full_h;
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(CARD_W, full_h)));
            }

            if close_clicked {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }
        let tok = tokens::tokens(self.dark_theme);
        let card_w = CARD_W;
        let pad_x = PAD_X;
        let pad_top = PAD_TOP;
        let pad_bottom = PAD_BOTTOM;
        let header_h = HEADER_H;
        let card_radius = CARD_RADIUS;

        // winit가 창 재크기 때 ex style을 덮어쓸 수 있어 매 프레임 다시 확인
        #[cfg(target_os = "windows")]
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let cur = dwm::GetWindowLongPtrW(hwnd as *mut std::os::raw::c_void, dwm::GWL_EXSTYLE) as u32;
                let want = dwm::WS_EX_NOACTIVATE | dwm::WS_EX_TOOLWINDOW;
                if (cur & want) != want {
                    dwm::SetWindowLongPtrW(
                        hwnd as *mut std::os::raw::c_void,
                        dwm::GWL_EXSTYLE,
                        (cur | want) as isize,
                    );
                }
            }
        }

        // 휠 스크롤 처리
        let raw_delta = ctx.input(|i| i.smooth_scroll_delta.y);
        if raw_delta != 0.0 {
            let viewport_h = (self.card_h - pad_top - header_h - pad_bottom).max(0.0);
            let max_scroll = (self.content_h - viewport_h).max(0.0);
            self.scroll_y = (self.scroll_y - raw_delta).clamp(0.0, max_scroll);
            ctx.input_mut(|i| i.smooth_scroll_delta[1] = 0.0);
        }

        if !self.center_if_ready(&ctx) {
            return;
        }

        let text_w = card_w - 2.0 * pad_x;
        let mut close_clicked = false;
        let mut tap: Option<String> = None;
        let mut measured_content_h: f32 = 0.0;

        // UIMIDEUL_DEBUG: 레이아웃 숫자 덤프 (샘플/검증 편의)
        if self.debug {
            eprintln!("[dbg] position={:?} candidates={}", self.position, self.candidates.as_ref().map(|c| c.len()).unwrap_or(0));
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(root_ui, |ui| {
                let card = Rect::from_min_size(
                    Pos2::new(0.0, 0.0),
                    Vec2::new(card_w, self.card_h),
                );
                ui.painter().rect(
                    card,
                    card_radius,
                    tok.card_bg,
                    egui::Stroke::new(1.0, tok.border),
                    StrokeKind::Middle,
                );

                // ── 헤더 (고정 핀): 단어 + × ──
                let header_rect = Rect::from_min_size(
                    Pos2::new(pad_x, pad_top),
                    Vec2::new(text_w, header_h),
                );
                let header_word = self.title.clone();
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(header_rect)
                        .layout(egui::Layout::top_down(Align::LEFT)),
                    |ui| {
                        let close_size = Vec2::new(26.0, 26.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(
                                egui::RichText::new(header_word).size(27.0).strong().color(tok.text_primary),
                            ));
                            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                                let (close_rect, resp) = ui.allocate_exact_size(close_size, Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect(close_rect, 8.0, tok.hover_bg, egui::Stroke::NONE, StrokeKind::Middle);
                                }
                                let mid = close_rect.center();
                                let c = if resp.hovered() { tok.text_secondary } else { tok.text_muted };
                                ui.painter().line_segment([mid - Vec2::new(5.0, 5.0), mid + Vec2::new(5.0, 5.0)], egui::Stroke::new(1.6, c));
                                ui.painter().line_segment([mid + Vec2::new(-5.0, 5.0), mid + Vec2::new(5.0, -5.0)], egui::Stroke::new(1.6, c));
                                if resp.clicked() {
                                    close_clicked = true;
                                }
                            });
                        });
                    },
                );

                // ── 스크롤 영역 ──
                let content_y = pad_top + header_h;
                let viewport_h = (self.card_h - pad_top - header_h - pad_bottom).max(40.0);
                let content_w = text_w - 12.0;
                let content_rect = Rect::from_min_size(
                    Pos2::new(pad_x, content_y),
                    Vec2::new(content_w, viewport_h),
                );
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(Align::LEFT)),
                    |ui| {
                        ui.set_clip_rect(content_rect.intersect(ui.clip_rect()));
                        ui.add_space(-self.scroll_y);

                        if let Some(cands) = self.candidates.clone() {
                            // ── 후보 목록 모드 (§5.2) ──
                            ui.add_space(2.0);
                            ui.add(egui::Label::new(
                                egui::RichText::new("단어를 선택해 보세요").size(14.0).strong().color(tok.text_secondary),
                            ));
                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.spacing_mut().item_spacing.y = 6.0;
                                for cand in cands.iter().take(MAX_CANDIDATES) {
                                    let tsz = ui
                                        .painter()
                                        .layout_no_wrap(cand.to_string(), egui::FontId::proportional(13.0), tok.accent)
                                        .size();
                                    let (chip_rect, resp) = ui.allocate_exact_size(Vec2::new(tsz.x + 20.0, 26.0), Sense::click());
                                    let hovered = resp.hovered();
                                    ui.painter().rect(
                                        chip_rect, 13.0,
                                        if hovered { tok.hover_bg } else { tok.chip_bg },
                                        egui::Stroke::NONE, StrokeKind::Middle,
                                    );
                                    let galley = ui
                                        .painter()
                                        .layout_no_wrap(cand.to_string(), egui::FontId::proportional(13.0), tok.accent);
                                    ui.painter().galley(chip_rect.center() - Vec2::new(tsz.x / 2.0, tsz.y / 2.0), galley, tok.accent);
                                    if resp.clicked() {
                                        tap = Some(cand.clone());
                                    }
                                }
                                if cands.len() > MAX_CANDIDATES {
                                    ui.add(egui::Label::new(
                                        egui::RichText::new("…").size(13.0).color(tok.text_muted),
                                    ));
                                }
                            });
                        } else if self.entry.notfound {
                            // ── 단어 없음 ──
                            ui.add_space(4.0);
                            let galley = ui.painter().layout(
                                "사전에 등록된 항목이 없습니다.".to_string(),
                                egui::FontId::proportional(14.0),
                                tok.text_muted,
                                content_w,
                            );
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(content_w, galley.size().y), Sense::hover());
                            ui.painter().galley(rect.min, galley, tok.text_muted);
                        } else {
                            // ── 품사 배지 (pill) — 여러 줄 줄바꿈 ──
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.spacing_mut().item_spacing.y = 8.0;
                                for pos in &self.entry.pos {
                                    let tsz = ui
                                        .painter()
                                        .layout_no_wrap(pos.to_string(), egui::FontId::proportional(12.5), tok.accent)
                                        .size();
                                    let (pill_rect, _) = ui.allocate_exact_size(Vec2::new(tsz.x + 20.0, 24.0), Sense::hover());
                                    ui.painter().rect(pill_rect, 12.0, tok.chip_bg, egui::Stroke::NONE, StrokeKind::Middle);
                                    let galley = ui
                                        .painter()
                                        .layout_no_wrap(pos.to_string(), egui::FontId::proportional(12.5), tok.accent);
                                    ui.painter().galley(pill_rect.center() - Vec2::new(tsz.x / 2.0, tsz.y / 2.0), galley, tok.accent);
                                }
                            });

                            // 헤어라인
                            ui.add_space(14.0);
                            let (line_rect, _) = ui.allocate_exact_size(Vec2::new(content_w, 1.0), Sense::hover());
                            ui.painter().hline(line_rect.x_range(), line_rect.min.y, egui::Stroke::new(1.0, tok.hairline));

                            // 뜻풀이 블록
                            for (i, meaning) in self.entry.meanings.iter().enumerate() {
                                ui.add_space(16.0);
                                ui.horizontal(|ui| {
                                    let (num_rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 22.0), Sense::hover());
                                    let num_galley = ui
                                        .painter()
                                        .layout_no_wrap((i + 1).to_string(), egui::FontId::proportional(14.5), tok.accent);
                                    ui.painter().galley(num_rect.min + Vec2::new(4.0, 1.5), num_galley, tok.accent);
                                    ui.add_space(2.0);
                                    let avail_w = ui.available_width();
                                    let galley = ui.painter().layout(
                                        meaning.definition.to_string(),
                                        egui::FontId::proportional(14.5),
                                        tok.text_meaning,
                                        avail_w,
                                    );
                                    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, galley.size().y), Sense::hover());
                                    ui.painter().galley(rect.min, galley, tok.text_meaning);
                                });

                                // 예문 블록 (있으면)
                                if let Some(example) = &meaning.example {
                                    ui.add_space(8.0);
                                    let ex_pad = 12.0;
                                    let galley = ui.painter().layout(
                                        example.to_string(),
                                        egui::FontId::proportional(13.0),
                                        tok.text_secondary,
                                        content_w - 2.0 * ex_pad - 8.0,
                                    );
                                    let block_h = galley.size().y + 2.0 * ex_pad;
                                    let (ex_rect, _) = ui.allocate_exact_size(Vec2::new(content_w, block_h), Sense::hover());
                                    ui.painter().rect(ex_rect, 8.0, tok.example_bg, egui::Stroke::NONE, StrokeKind::Middle);
                                    ui.painter().rect(
                                        Rect::from_min_size(
                                            ex_rect.min + Vec2::new(5.0, ex_pad - 3.0),
                                            Vec2::new(3.0, block_h - 2.0 * (ex_pad - 3.0)),
                                        ),
                                        1.5,
                                        tok.accent_bar,
                                        egui::Stroke::NONE,
                                        StrokeKind::Middle,
                                    );
                                    ui.painter().galley(ex_rect.min + Vec2::new(ex_pad + 4.0, ex_pad), galley, tok.text_secondary);
                                }
                            }

                            // 동의어 (chips) — 여러 줄 줄바꿈. 비어 있으면 섹션 생략 (§5.1)
                            if !self.entry.synonyms.is_empty() {
                                ui.add_space(20.0);
                                ui.add(egui::Label::new(
                                    egui::RichText::new("동의어").size(12.0).strong().color(tok.text_muted),
                                ));
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    for syn in &self.entry.synonyms {
                                        let tsz = ui
                                            .painter()
                                            .layout_no_wrap(syn.to_string(), egui::FontId::proportional(13.0), tok.accent)
                                            .size();
                                        let (chip_rect, resp) = ui.allocate_exact_size(Vec2::new(tsz.x + 20.0, 26.0), Sense::click());
                                        let hovered = resp.hovered();
                                        ui.painter().rect(
                                            chip_rect, 13.0,
                                            if hovered { tok.hover_bg } else { tok.chip_bg },
                                            egui::Stroke::NONE, StrokeKind::Middle,
                                        );
                                        let galley = ui
                                            .painter()
                                            .layout_no_wrap(syn.to_string(), egui::FontId::proportional(13.0), tok.accent);
                                        ui.painter().galley(chip_rect.center() - Vec2::new(tsz.x / 2.0, tsz.y / 2.0), galley, tok.accent);
                                        if resp.clicked() {
                                            tap = Some(syn.clone());
                                        }
                                    }
                                });
                            }
                        }

                        // 푸터: 출처 + 힌트
                        ui.add_space(20.0);
                        let (foot_rect, _) = ui.allocate_exact_size(Vec2::new(content_w, 20.0), Sense::hover());
                        ui.painter().hline(foot_rect.x_range(), foot_rect.min.y, egui::Stroke::new(1.0, tok.hairline));
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(
                                egui::RichText::new("출처 · 표준국어대사전 (NIKL)").size(12.0).color(tok.text_muted),
                            ));
                            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                                if !self.footer_right.is_empty() {
                                    ui.add(egui::Label::new(
                                        egui::RichText::new(self.footer_right.clone()).size(12.0).color(tok.text_muted),
                                    ));
                                }
                            });
                        });

                        measured_content_h = ui.cursor().min.y - content_rect.min.y + self.scroll_y;
                    },
                );

                // ── 높이 측정 + 한도 캡 → resize ──
                let full_h = pad_top + header_h + measured_content_h + pad_bottom;
                let target_card_h = full_h.min(self.card_cap(&ctx));
                if (target_card_h - self.card_h).abs() > 1.5 {
                    self.card_h = target_card_h;
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                        card_w,
                        target_card_h,
                    )));
                    self.recenter_for_card_h(&ctx);
                }
                self.content_h = measured_content_h;

                // 스크롤 안전 클램프
                let viewport_h = (self.card_h - pad_top - header_h - pad_bottom).max(0.0);
                let max_scroll = (self.content_h - viewport_h).max(0.0);
                self.scroll_y = self.scroll_y.clamp(0.0, max_scroll);
                if let Some(target) = self.scroll_hint.take() {
                    self.scroll_y = target.clamp(0.0, max_scroll);
                }

                if self.debug {
                    eprintln!(
                        "[dbg] card_h={:.1} content_h={:.1} viewport_h={:.1} max_scroll={:.1} scroll_y={:.1}",
                        self.card_h, self.content_h, viewport_h, max_scroll, self.scroll_y
                    );
                }

                // ── 스크롤 시각 큐 ──
                if max_scroll > 0.5 {
                    let thumb_w = 4.0;
                    let thumb_h = (viewport_h * viewport_h / self.content_h).clamp(24.0, viewport_h);
                    let travel = (viewport_h - thumb_h).max(0.0);
                    let frac = self.scroll_y / max_scroll;
                    let thumb_x = pad_x + text_w - 8.0;
                    let thumb_y = content_y + frac * travel;
                    ui.painter().rect(
                        Rect::from_min_size(
                            Pos2::new(thumb_x, thumb_y),
                            Vec2::new(thumb_w, thumb_h),
                        ),
                        2.0,
                        tok.text_muted.gamma_multiply(0.55),
                        egui::Stroke::NONE,
                        StrokeKind::Middle,
                    );
                }

                // 후보/동의어 칩 클릭 처리
                if let Some(word) = tap {
                    if let Some(cb) = &mut self.callback {
                        self.entry = cb(&word);
                        self.candidates = None;
                        self.title = self.entry.word.clone();
                        self.scroll_y = 0.0;
                    }
                }
            });

        if close_clicked {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        // ── 드래그 (논리 좌표 기준) ──
        {
            let mut maybe_new_outer: Option<Pos2> = None;
            ctx.input(|i| {
                let pointer = &i.pointer;
                if let Some(sp) = pointer.latest_pos() {
                    if pointer.button_down(PointerButton::Primary) {
                        match self.drag {
                            Some(d) => {
                                let new_outer = d.start_outer + (sp - d.start_screen);
                                match self.last_outer {
                                    None => {
                                        self.last_outer = Some(new_outer);
                                    }
                                    Some(prev) if (prev - new_outer).length() > 0.5 => {
                                        self.user_dragged = true;
                                        maybe_new_outer = Some(new_outer);
                                    }
                                    _ => {}
                                }
                            }
                            None => {
                                if let Some(outer) = i.viewport().outer_rect {
                                    self.drag = Some(DragState {
                                        start_screen: sp,
                                        start_outer: outer.min,
                                    });
                                    self.user_dragged = true;
                                }
                            }
                        }
                    } else {
                        self.drag = None;
                        self.last_outer = None;
                    }
                }
            });
            if let Some(o) = maybe_new_outer {
                self.last_outer = Some(o);
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(o));
            }
        }
    }
}

// ─────────────────────────── main ───────────────────────────

pub fn run_popup(
    app_name: &str,
    position: PopupPosition,
    entry: Entry,
    candidates: Option<Vec<String>>,
    callback: Option<WordLookup>,
    footer_right: String,
    debug: bool,
    scroll_hint: Option<f32>,
    initial_position: Option<Pos2>,
    dark_theme: bool,
    notice: Option<String>,
) -> eframe::Result<()> {
    let mut vb = egui::ViewportBuilder::default()
        .with_inner_size(Vec2::new(
            CARD_W,
            CARD_H_FALLBACK,
        ))
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true);
    if let Some(pos) = initial_position {
        vb = vb.with_position(pos);
    }

    let mut opts = NativeOptions { viewport: vb, ..Default::default() };
    opts.event_loop_builder = Some(Box::new(|builder| {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
    }));
    // 인스턴스 해시 호스트 대기 — 실제 크래시 방지용 with_inner_size만

    eframe::run_native(
        app_name,
        opts,
        Box::new(|cc| {
            Ok(Box::new(PopupApp::new(cc, position, entry, candidates, callback, footer_right, debug, scroll_hint, initial_position, dark_theme, notice)))
        }),
    )
}

#[path = "tokens.rs"]
mod tokens;
