//! 의미들 — 설정 창 디자인 샘플 (Phase 4)
//!
//! 더미 데이터로 실제 스택에서 렌더링되는 설정 창.
//! - 표준 타이틀바 (제목 "설정" + 우상단 × 닫기), 일반 포커스 창
//! - 팝업 카드와 같은 디자인 토큰 공유 (src/tokens.rs) — 밝음/어둠/시스템 따르기
//! - 항목: 단축키 / 테마 / 자동 시작 / 팝업 위치 / 팝업 글자 크기 (design-tray-settings.md §2)
//! - 푸터: 앱 종료 + 버전 표기
//!
//! 샘플 편의: 테마 "시스템 따르기"는 UIMIDEUL_THEME 환경 변수를 프록시로 사용한다.
//! (실 앱은 OS 테마에서 파생). 단축키 충돌 경고는 Ctrl+Shift+Esc 한 조합만 시뮬레이션.

#[path = "tokens.rs"]
mod tokens;

use eframe::NativeOptions;
use egui::{Align, Color32, Pos2, Sense, Vec2, ViewportCommand};

// ─────────────────────────── 앱 ───────────────────────────

const WINDOW_W: f32 = 400.0;
const WINDOW_H: f32 = 460.0;
const PAD: f32 = 20.0;
const ROW_GAP: f32 = 12.0;
const ROW_H: f32 = 52.0;
const CONTENT_W: f32 = WINDOW_W - 2.0 * PAD; // 360
const VERSION: &str = "의미들 v0.1.0";
const CONFLICT_COMBO: &str = "Ctrl+Shift+Esc"; // 샘플 충돌 시뮬레이션 대상

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeSel {
    Light,
    Dark,
    System,
}

impl ThemeSel {
    fn is_dark(self) -> bool {
        match self {
            ThemeSel::Light => false,
            ThemeSel::Dark => true,
            // 샘플: 환경 변수가 프록시 — 실 앱은 OS 테마에서 파생
            ThemeSel::System => std::env::var("UIMIDEUL_THEME")
                .map(|v| v.eq_ignore_ascii_case("dark"))
                .unwrap_or(false),
        }
    }

    fn index(self) -> usize {
        match self {
            ThemeSel::Light => 0,
            ThemeSel::Dark => 1,
            ThemeSel::System => 2,
        }
    }

    fn from_index(i: usize) -> Self {
        match i {
            0 => ThemeSel::Light,
            1 => ThemeSel::Dark,
            _ => ThemeSel::System,
        }
    }
}

/// 팝업이 뜨는 위치 (설정 창에서 선택)
#[derive(Clone, Copy, PartialEq, Eq)]
enum PositionSel {
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl PositionSel {
    fn index(self) -> usize {
        match self {
            PositionSel::Center => 0,
            PositionSel::TopLeft => 1,
            PositionSel::TopRight => 2,
            PositionSel::BottomLeft => 3,
            PositionSel::BottomRight => 4,
        }
    }

    fn from_index(i: usize) -> Self {
        match i {
            1 => PositionSel::TopLeft,
            2 => PositionSel::TopRight,
            3 => PositionSel::BottomLeft,
            4 => PositionSel::BottomRight,
            _ => PositionSel::Center,
        }
    }

    const LABELS: [&'static str; 5] = ["중앙", "좌상", "우상", "좌하", "우하"];
}

struct SettingsApp {
    theme: ThemeSel,
    auto_start: bool,
    font_scale: usize, // 0=100%, 1=125%, 2=150%
    position: PositionSel,
    hotkey: String,
    recording: bool,
    conflict: bool,
}

impl SettingsApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            theme: ThemeSel::System,
            auto_start: false,
            font_scale: 0,
            position: PositionSel::Center,
            hotkey: "Ctrl+Alt+S".to_string(),
            recording: false,
            conflict: false,
        }
    }

    fn scale(&self) -> f32 {
        [1.0, 1.25, 1.5][self.font_scale]
    }


    fn red(&self) -> Color32 {
        if self.theme.is_dark() {
            Color32::from_rgb(0xF0, 0x6A, 0x5A)
        } else {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    }

    /// 녹음 모드일 때 키 이벤트를 소비해 새 조합을 기록
    fn capture_hotkey(&mut self, ctx: &egui::Context) {
        if !self.recording {
            return;
        }
        let mut captured: Option<String> = None;
        let mut cancel = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } = ev
                {
                    // 단독 Esc = 녹음 취소 (모디파이어와 함께면 기록)
                    if *key == egui::Key::Escape
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.shift
                    {
                        cancel = true;
                        break;
                    }
                    // 모디파이어 키만 누르는 건 기록하지 않음
                    if *key == egui::Key::ControlLeft
                        || *key == egui::Key::ControlRight
                        || *key == egui::Key::AltLeft
                        || *key == egui::Key::AltRight
                        || *key == egui::Key::ShiftLeft
                        || *key == egui::Key::ShiftRight
                    {
                        continue;
                    }
                    if let Some(combo) = build_combo(modifiers, *key) {
                        captured = Some(combo);
                        break;
                    }
                }
            }
        });
        if cancel {
            self.recording = false;
            return;
        }
        if let Some(combo) = captured {
            self.hotkey = combo.clone();
            self.conflict = combo == CONFLICT_COMBO;
            self.recording = false;
        }
    }
}

fn build_combo(modifiers: &egui::Modifiers, key: egui::Key) -> Option<String> {
    let mut parts = Vec::new();
    if modifiers.ctrl {
        parts.push("Ctrl".to_string());
    }
    if modifiers.alt {
        parts.push("Alt".to_string());
    }
    if modifiers.shift {
        parts.push("Shift".to_string());
    }
    let k = key_label(key)?;
    parts.push(k);
    Some(parts.join("+"))
}

fn key_label(k: egui::Key) -> Option<String> {
    use egui::Key as K;
    let s = match k {
        K::Space => "Space".to_string(),
        K::Enter => "Enter".to_string(),
        K::Escape => "Esc".to_string(),
        K::Backspace => "Backspace".to_string(),
        K::Delete => "Delete".to_string(),
        K::Tab => "Tab".to_string(),
        K::Home => "Home".to_string(),
        K::End => "End".to_string(),
        K::PageUp => "PageUp".to_string(),
        K::PageDown => "PageDown".to_string(),
        K::ArrowUp => "↑".to_string(),
        K::ArrowDown => "↓".to_string(),
        K::ArrowLeft => "←".to_string(),
        K::ArrowRight => "→".to_string(),
        K::Backtick => "`".to_string(),
        K::Minus => "-".to_string(),
        K::Equals => "=".to_string(),
        K::Comma => ",".to_string(),
        K::Period => ".".to_string(),
        K::Slash => "/".to_string(),
        K::Backslash => "\\".to_string(),
        K::Semicolon => ";".to_string(),
        K::Quote => "'".to_string(),
        K::OpenBracket => "[".to_string(),
        K::CloseBracket => "]".to_string(),
        K::F1 => "F1".to_string(),
        K::F2 => "F2".to_string(),
        K::F3 => "F3".to_string(),
        K::F4 => "F4".to_string(),
        K::F5 => "F5".to_string(),
        K::F6 => "F6".to_string(),
        K::F7 => "F7".to_string(),
        K::F8 => "F8".to_string(),
        K::F9 => "F9".to_string(),
        K::F10 => "F10".to_string(),
        K::F11 => "F11".to_string(),
        K::F12 => "F12".to_string(),
        K::Num0 => "0".to_string(),
        K::Num1 => "1".to_string(),
        K::Num2 => "2".to_string(),
        K::Num3 => "3".to_string(),
        K::Num4 => "4".to_string(),
        K::Num5 => "5".to_string(),
        K::Num6 => "6".to_string(),
        K::Num7 => "7".to_string(),
        K::Num8 => "8".to_string(),
        K::Num9 => "9".to_string(),
        K::A => "A".to_string(),
        K::B => "B".to_string(),
        K::C => "C".to_string(),
        K::D => "D".to_string(),
        K::E => "E".to_string(),
        K::F => "F".to_string(),
        K::G => "G".to_string(),
        K::H => "H".to_string(),
        K::I => "I".to_string(),
        K::J => "J".to_string(),
        K::K => "K".to_string(),
        K::L => "L".to_string(),
        K::M => "M".to_string(),
        K::N => "N".to_string(),
        K::O => "O".to_string(),
        K::P => "P".to_string(),
        K::Q => "Q".to_string(),
        K::R => "R".to_string(),
        K::S => "S".to_string(),
        K::T => "T".to_string(),
        K::U => "U".to_string(),
        K::V => "V".to_string(),
        K::W => "W".to_string(),
        K::X => "X".to_string(),
        K::Y => "Y".to_string(),
        K::Z => "Z".to_string(),
        _ => return None,
    };
    Some(s)
}

// ── 컨트롤 헬퍼 ──

/// 세그먼트 컨트롤: 선택된 조각 = chip_bg + accent 테두리 + accent 텍스트.
fn segmented(
    ui: &mut egui::Ui,
    tok: &tokens::Tokens,
    options: &[&str],
    current: usize,
    width: f32,
    s: f32,
) -> Option<usize> {
    let mut clicked = None;
    let n = options.len() as f32;
    let seg_w = width / n;
    let seg_h = 30.0 * s;
    for (i, opt) in options.iter().enumerate().rev() {
        let selected = i == current;
        let font = egui::FontId::proportional(12.0 * s);
        let color = if selected { tok.accent } else { tok.text_secondary };
        let tsz = ui.painter().layout_no_wrap((*opt).to_string(), font.clone(), color).size();
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(seg_w, seg_h),
            Sense::click(),
        );
        if selected {
            ui.painter().rect_filled(rect, 8.0, tok.chip_bg);
            ui.painter().rect_stroke(
                rect,
                8.0,
                egui::Stroke::new(1.5, tok.accent),
                egui::StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, 8.0, tok.hover_bg);
        }
        ui.painter().galley(
            rect.center() - Vec2::new(tsz.x / 2.0, tsz.y / 2.0),
            ui.painter().layout_no_wrap((*opt).to_string(), font.clone(), color),
            color,
        );
        if resp.clicked() && !selected {
            clicked = Some(i);
        }
    }
    clicked
}

/// 단순 토글 스위치. 클릭 시 Some(bool).
fn toggle(ui: &mut egui::Ui, tok: &tokens::Tokens, on: bool, s: f32) -> Option<bool> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(44.0 * s, 24.0 * s), Sense::click());
    let bg = if on { tok.accent } else { tok.hairline };
    ui.painter().rect_filled(rect, 12.0 * s, bg);
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            12.0 * s,
            egui::Stroke::new(1.0, tok.border),
            egui::StrokeKind::Inside,
        );
    }
    let knob_r = 9.0 * s;
    let knob_x = if on {
        rect.max.x - 2.0 * s - knob_r
    } else {
        rect.min.x + 2.0 * s + knob_r
    };
    ui.painter().circle_filled(
        Pos2::new(knob_x, rect.center().y),
        knob_r,
        Color32::WHITE,
    );
    if resp.clicked() {
        return Some(!on);
    }
    None
}

/// 단축키 입력 박스. 클릭은 토글(녹음 시작/취소), 상태 표기는 박스 안에 인라인.
fn hotkey_box(
    ui: &mut egui::Ui,
    tok: &tokens::Tokens,
    app: &mut SettingsApp,
    s: f32,
) {
    let box_w = ui.available_width();
    let box_h = 34.0 * s;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(box_w, box_h), Sense::click());
    if resp.clicked() {
        app.recording = !app.recording;
        if !app.recording {
            app.conflict = false;
        }
    }
    let bg = if app.recording { tok.accent } else { tok.example_bg };
    let fg = if app.recording { tok.card_bg } else { tok.accent };
    ui.painter().rect_filled(rect, 8.0, bg);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0, if app.recording { tok.accent } else { tok.border }),
        egui::StrokeKind::Inside,
    );
    let text = if app.recording {
        "키를 누르세요…".to_string()
    } else {
        app.hotkey.clone()
    };
    let galley = ui.painter().layout_no_wrap(
        text.clone(),
        egui::FontId::proportional(13.0 * s),
        fg,
    );
    ui.painter().galley(
        rect.center() - Vec2::new(galley.size().x / 2.0, galley.size().y / 2.0),
        galley,
        fg,
    );
}

// ── App ──

struct MainApp {
    inner: SettingsApp,
}

/// 행 하나를 그린다: 좌측 라벨 열(정중앙) + 우측 컨트롤.
/// ctrl 콜백이 ctrl_ui 안에서 컨트롤을 직접 그린다.
fn paint_row(
    ui: &mut egui::Ui,
    row: egui::Rect,
    label_w: f32,
    title: &str,
    sub: &str,
    s: f32,
    tok: &tokens::Tokens,
    ctrl: impl FnOnce(&mut egui::Ui),
) {
    let label_rect = egui::Rect::from_min_max(
        egui::Pos2::new(row.left(), row.top()),
        egui::Pos2::new(row.left() + label_w, row.bottom()),
    );
    let mut label_ui = ui.new_child(egui::UiBuilder::new().max_rect(label_rect));
    let content_h = 34.0 * s;
    label_ui.add_space(((row.height() - content_h) / 2.0).max(0.0));
    label_ui.label(
        egui::RichText::new(title).size(12.5 * s).strong().color(tok.text_primary),
    );
    label_ui.label(
        egui::RichText::new(sub).size(11.5 * s).color(tok.text_muted),
    );

    let ctrl_rect = egui::Rect::from_min_max(
        egui::Pos2::new(row.left() + label_w + 12.0, row.top()),
        egui::Pos2::new(row.right(), row.bottom()),
    );
    let mut ctrl_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(ctrl_rect)
            .layout(egui::Layout::right_to_left(Align::Center)),
    );
    ctrl(&mut ctrl_ui);
}

impl eframe::App for MainApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.inner.capture_hotkey(&ctx);

        let tok = tokens::tokens(self.inner.theme.is_dark());
        let s = 1.0; // 고정 chrome — 샘플 전용 (글자 크기 세그먼트는 상태 시연만)

        // 배경 — 창 전체를 카드 배경으로 채움
        root_ui
            .painter()
            .rect_filled(root_ui.max_rect(), 0.0, tok.card_bg);

        // ── 본문 ──
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(tok.card_bg)
                    .inner_margin(egui::Margin::same(20)),
            )
            .show(root_ui, |ui| {
                let rect = ui.max_rect();
                let row_h = ROW_H * s;
                let gap = ROW_GAP * s;
                let label_w = 180.0;
                let mut y = rect.top() + 8.0;

                // ── 단축키 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left(), y),
                        egui::Pos2::new(rect.right(), y + row_h),
                    ),
                    label_w,
                    "단축키",
                    "선택 텍스트 조회 단축키",
                    s,
                    &tok,
                    |ctrl_ui| {
                        hotkey_box(ctrl_ui, &tok, &mut self.inner, s);
                    },
                );
                y += row_h;

                // 충돌 경고 (1슬롯 예약 — 점프 방지)
                if self.inner.conflict {
                    ui.add(egui::Label::new(
                        egui::RichText::new("OS 예약 조합 — 충돌 가능")
                            .size(11.0)
                            .color(self.inner.red()),
                    ));
                }
                y += 18.0;

                // ── 테마 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left(), y),
                        egui::Pos2::new(rect.right(), y + row_h),
                    ),
                    label_w,
                    "테마",
                    "OS 설정을 따릅니다",
                    s,
                    &tok,
                    |ctrl_ui| {
                        let width = ctrl_ui.available_width();
                        if let Some(i) = segmented(
                            ctrl_ui,
                            &tok,
                            &["밝음", "어둠", "시스템"],
                            self.inner.theme.index(),
                            width,
                            s,
                        ) {
                            self.inner.theme = ThemeSel::from_index(i);
                        }
                    },
                );
                y += row_h + gap;

                // ── 자동 시작 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left(), y),
                        egui::Pos2::new(rect.right(), y + row_h),
                    ),
                    label_w,
                    "자동 시작",
                    "로그인 시 의미들 실행",
                    s,
                    &tok,
                    |ctrl_ui| {
                        if let Some(v) = toggle(ctrl_ui, &tok, self.inner.auto_start, s) {
                            self.inner.auto_start = v;
                        }
                    },
                );
                y += row_h + gap;

                // ── 팝업 위치 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left(), y),
                        egui::Pos2::new(rect.right(), y + row_h),
                    ),
                    label_w,
                    "팝업 위치",
                    "팝업이 뜨는 자리",
                    s,
                    &tok,
                    |ctrl_ui| {
                        let width = ctrl_ui.available_width();
                        if let Some(i) = segmented(
                            ctrl_ui,
                            &tok,
                            &PositionSel::LABELS,
                            self.inner.position.index(),
                            width,
                            s,
                        ) {
                            self.inner.position = PositionSel::from_index(i);
                        }
                    },
                );
                y += row_h + gap;

                // ── 글자 크기 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left(), y),
                        egui::Pos2::new(rect.right(), y + row_h),
                    ),
                    label_w,
                    "글자 크기",
                    "팝업 타이포그래피 스케일",
                    s,
                    &tok,
                    |ctrl_ui| {
                        let width = ctrl_ui.available_width();
                        if let Some(i) = segmented(
                            ctrl_ui,
                            &tok,
                            &["100%", "125%", "150%"],
                            self.inner.font_scale,
                            width,
                            s,
                        ) {
                            self.inner.font_scale = i;
                        }
                    },
                );

                // ── 푸터: 하단 고정 ──
                let foot_h = 44.0;
                let foot_top = rect.bottom() - foot_h;
                ui.painter().hline(
                    rect.x_range(),
                    foot_top,
                    egui::Stroke::new(1.0, tok.hairline),
                );
                let exit_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(rect.left(), foot_top + 12.0),
                    egui::Pos2::new(rect.left() + 90.0, foot_top + 38.0),
                );
                let exit_resp = ui.interact(
                    exit_rect,
                    ui.scope_id().with("exit_btn"),
                    Sense::click(),
                );
                if exit_resp.hovered() {
                    ui.painter().rect_filled(exit_rect, 8.0, tok.hover_bg);
                }
                let exit_color = self.inner.red();
                let exit_galley = ui.painter().layout_no_wrap(
                    "앱 종료".to_string(),
                    egui::FontId::proportional(12.5),
                    exit_color,
                );
                ui.painter().galley(
                    exit_rect.center()
                        - egui::Vec2::new(exit_galley.size().x / 2.0, exit_galley.size().y / 2.0),
                    exit_galley,
                    exit_color,
                );
                if exit_resp.clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                let galley = ui.painter().layout_no_wrap(
                    VERSION.to_string(),
                    egui::FontId::proportional(11.5),
                    tok.text_muted,
                );
                ui.painter().galley(
                    egui::Pos2::new(
                        rect.right() - galley.size().x,
                        foot_top + (foot_h - galley.size().y) / 2.0,
                    ),
                    galley,
                    tok.text_muted,
                );
            });
    }
}

fn main() -> eframe::Result<()> {
    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("의미들")
            .with_inner_size([WINDOW_W, WINDOW_H])
            .with_resizable(false)
            .with_decorations(true)
            .with_transparent(false)
            .with_taskbar(true),
        ..Default::default()
    };

    eframe::run_native(
        "의미들",
        options,
        Box::new(|cc| Ok(Box::new(MainApp { inner: SettingsApp::new(cc) }))),
    )
}
