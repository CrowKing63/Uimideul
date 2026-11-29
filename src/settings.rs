//! 의미들 — 실 앱 설정: 설정 영속화 + 설정 창.
//!
//! - `Config` → config.json (exe 옆, portable)
//! - 설정 창은 src/settings-sample.rs와 같은 시각 디자인에서 진짜 설정을 반영
//! - 단축키 녹음: Ctrl/Alt/Shift + 글자/숫자/F1-F12/Space
//! - 테마: 밝음/어둠/시스템 따르기 — 시스템은 OS Personalize 레지스트리로 판별

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub static QUIT_REQUESTED: AtomicBool = AtomicBool::new(false);

pub const VERSION: &str = "의미들 v0.1.0";
/// 오버라이드되지 않는 종료 단축키 — 녹음 충돌 판정 기준
pub const QUIT_COMBO: &str = "Ctrl+Alt+Q";

// ─────────────────────────── 설정 데이터 ───────────────────────────

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ThemeChoice {
    Light,
    Dark,
    System,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PositionChoice {
    Center,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    /// 등록할 캡처 단축키 — modifiers + VK code
    pub hotkey_modifiers: u32,
    pub hotkey_vk: u32,
    pub theme: ThemeChoice,
    pub auto_start: bool,
    pub position: PositionChoice,
    /// 글자 크기 세그먼트 인덱스
    pub font_scale_idx: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey_modifiers: 0x0002 | 0x0001, // Ctrl+Alt
            hotkey_vk: 0x53, // 'S'
            theme: ThemeChoice::System,
            auto_start: false,
            position: PositionChoice::Center,
            font_scale_idx: 0,
        }
    }
}

pub const FONT_SCALES: [f32; 3] = [1.0, 1.25, 1.5];

pub fn font_scale(idx: usize) -> f32 {
    FONT_SCALES.get(idx).copied().unwrap_or(1.0)
}

pub fn config_combo_str(modifiers: u32, vk: u32) -> String {
    let mut parts = Vec::new();
    if modifiers & 0x0002 != 0 {
        parts.push("Ctrl".to_string());
    }
    if modifiers & 0x0001 != 0 {
        parts.push("Alt".to_string());
    }
    if modifiers & 0x0004 != 0 {
        parts.push("Shift".to_string());
    }
    parts.push(vk_label(vk));
    parts.join("+")
}

fn vk_label(vk: u32) -> String {
    if vk >= 0x41 && vk <= 0x5A {
        let ch = ((vk - 0x41) as u8 + b'A') as char;
        return ch.to_string();
    }
    if vk >= 0x30 && vk <= 0x39 {
        let ch = ((vk - 0x30) as u8 + b'0') as char;
        return ch.to_string();
    }
    if vk >= 0x70 && vk <= 0x7B {
        return format!("F{}", vk - 0x70 + 1);
    }
    match vk {
        0x20 => "Space".to_string(),
        _ => format!("0x{vk:02X}"),
    }
}

// ─────────────────────────── 경로·파일 ───────────────────────────

/// exe 옆 config.json (portable). exe 위치를 못 얻으면 CWD fallback.
pub fn config_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
        let mut buf = [0u16; 260];
        let len = unsafe { GetModuleFileNameW(None, &mut buf) };
        if len > 0 {
            let wide: Vec<u16> = buf[..len as usize].to_vec();
            let s = String::from_utf16(&wide).unwrap_or_default();
            if let Some(p) = std::path::Path::new(&s).parent() {
                return p.join("config.json");
            }
        }
    }
    std::env::current_dir()
        .map(|d| d.join("config.json"))
        .unwrap_or_else(|_| PathBuf::from("config.json"))
}

pub fn load_config() -> Config {
    let p = config_path();
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &Config) -> Result<(), String> {
    let p = config_path();
    let s = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(&p, s).map_err(|e| format!("{} 쓰기 실패: {}", p.display(), e))
}

/// 다크 테마 여부 — Config의 주 선택 + OS 감지(System 선택 시)
pub fn dark_theme(cfg: &Config) -> bool {
    match cfg.theme {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => os_is_dark(),
    }
}

// ─────────────────────────── OS 다크 테마 감지 ───────────────────────────

fn wide(s: &str) -> windows::core::HSTRING {
    windows::core::HSTRING::from(s)
}

#[cfg(target_os = "windows")]
pub fn os_is_dark() -> bool {
    use windows::Win32::System::Registry::*;
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value = wide("SystemUsesLightTheme");
    let mut handle = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &key,
            Some(0),
            KEY_QUERY_VALUE,
            &mut handle,
        )
    }
    .is_err()
    {
        return false;
    }
    let mut data = [0u8; 4];
    let mut len = 4u32;
    let mut type_ = REG_VALUE_TYPE(0);
    let res = unsafe {
        RegQueryValueExW(
            handle,
            &value,
            None,
            Some(&mut type_),
            Some(data.as_mut_ptr()),
            Some(&mut len),
        )
    };
    let _ = unsafe { RegCloseKey(handle) };
    res.is_ok() && type_ == REG_DWORD && len >= 4 && u32::from_le_bytes(data) == 0
}

#[cfg(not(target_os = "windows"))]
pub fn os_is_dark() -> bool {
    false
}

// ─────────────────────────── 단축키 녹음 매핑 ───────────────────────────

fn vk_for_egui_key(k: egui::Key) -> Option<u32> {
    use egui::Key;
    match k {
        Key::A => Some(0x41),
        Key::B => Some(0x42),
        Key::C => Some(0x43),
        Key::D => Some(0x44),
        Key::E => Some(0x45),
        Key::F => Some(0x46),
        Key::G => Some(0x47),
        Key::H => Some(0x48),
        Key::I => Some(0x49),
        Key::J => Some(0x4A),
        Key::K => Some(0x4B),
        Key::L => Some(0x4C),
        Key::M => Some(0x4D),
        Key::N => Some(0x4E),
        Key::O => Some(0x4F),
        Key::P => Some(0x50),
        Key::Q => Some(0x51),
        Key::R => Some(0x52),
        Key::S => Some(0x53),
        Key::T => Some(0x54),
        Key::U => Some(0x55),
        Key::V => Some(0x56),
        Key::W => Some(0x57),
        Key::X => Some(0x58),
        Key::Y => Some(0x59),
        Key::Z => Some(0x5A),
        Key::Num0 => Some(0x30),
        Key::Num1 => Some(0x31),
        Key::Num2 => Some(0x32),
        Key::Num3 => Some(0x33),
        Key::Num4 => Some(0x34),
        Key::Num5 => Some(0x35),
        Key::Num6 => Some(0x36),
        Key::Num7 => Some(0x37),
        Key::Num8 => Some(0x38),
        Key::Num9 => Some(0x39),
        Key::F1 => Some(0x70),
        Key::F2 => Some(0x71),
        Key::F3 => Some(0x72),
        Key::F4 => Some(0x73),
        Key::F5 => Some(0x74),
        Key::F6 => Some(0x75),
        Key::F7 => Some(0x76),
        Key::F8 => Some(0x77),
        Key::F9 => Some(0x78),
        Key::F10 => Some(0x79),
        Key::F11 => Some(0x7A),
        Key::F12 => Some(0x7B),
        Key::Space => Some(0x20),
        _ => None,
    }
}

// ─────────────────────────── 설정 화면 ───────────────────────────

const WINDOW_W: f32 = 400.0;
const WINDOW_H: f32 = 470.0;
const ROW_H: f32 = 54.0;
const ROW_GAP: f32 = 8.0;

struct SettingsApp {
    config: Config,
    recording: bool,
    conflict: bool,
}

impl SettingsApp {
    fn new(config: Config) -> Self {
        Self {
            config,
            recording: false,
            conflict: false,
        }
    }

    fn save(&self) {
        let _ = save_config(&self.config);
    }

    fn current_combo(&self) -> String {
        config_combo_str(self.config.hotkey_modifiers, self.config.hotkey_vk)
    }

    fn red(&self) -> egui::Color32 {
        if dark_theme(&self.config) {
            egui::Color32::from_rgb(0xF0, 0x6A, 0x5A)
        } else {
            egui::Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    }

    /// 녹음 모드 — 키 이벤트 소비해 새 조합을 기록
    fn capture_hotkey(&mut self, ctx: &egui::Context) {
        if !self.recording {
            return;
        }
        let mut captured: Option<(u32, u32)> = None;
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
                    if *key == egui::Key::Escape
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && !modifiers.shift
                    {
                        cancel = true;
                        break;
                    }
                    if *key == egui::Key::ControlLeft
                        || *key == egui::Key::ControlRight
                        || *key == egui::Key::AltLeft
                        || *key == egui::Key::AltRight
                        || *key == egui::Key::ShiftLeft
                        || *key == egui::Key::ShiftRight
                    {
                        continue;
                    }
                    if let Some(vk) = vk_for_egui_key(*key) {
                        let mut mods = 0u32;
                        if modifiers.ctrl {
                            mods |= 0x0002;
                        }
                        if modifiers.alt {
                            mods |= 0x0001;
                        }
                        if modifiers.shift {
                            mods |= 0x0004;
                        }
                        captured = Some((mods, vk));
                        break;
                    }
                }
            }
        });
        if cancel {
            self.recording = false;
            return;
        }
        if let Some((mods, vk)) = captured {
            self.config.hotkey_modifiers = mods;
            self.config.hotkey_vk = vk;
            let combo = config_combo_str(mods, vk);
            self.conflict = combo == QUIT_COMBO;
            self.recording = false;
        }
    }
}

// ─────────────────────────── 헬퍼 위젯 ───────────────────────────

fn segmented(
    ui: &mut egui::Ui,
    tok: &tokens::Tokens,
    options: &[&str],
    current: usize,
    s: f32,
) -> Option<usize> {
    let max = ui.max_rect();
    let gap = 4.0 * s;
    let seg_w = (max.width() - gap * (options.len() as f32 - 1.0)) / options.len() as f32;
    let mut clicked = None;
    ui.horizontal(|ui| {
        for (i, opt) in options.iter().enumerate() {
            let selected = i == current;
            let seg_h = 30.0 * s;
            let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(seg_w, seg_h), egui::Sense::click());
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
            let color = if selected { tok.accent } else { tok.text_secondary };
            let galley = ui.painter().layout_no_wrap(
                (*opt).to_string(),
                egui::FontId::proportional(12.0 * s),
                color,
            );
            ui.painter().galley(
                rect.center() - egui::Vec2::new(galley.size().x / 2.0, galley.size().y / 2.0),
                galley,
                color,
            );
            if resp.clicked() && !selected {
                clicked = Some(i);
            }
            if i != options.len() - 1 {
                ui.add_space(4.0);
            }
        }
    });
    clicked
}

fn toggle(ui: &mut egui::Ui, tok: &tokens::Tokens, on: bool, s: f32) -> Option<bool> {
    let (rect, resp) = ui.allocate_exact_size(
        egui::Vec2::new(44.0 * s, 24.0 * s),
        egui::Sense::click(),
    );
    let bg = if on { tok.accent } else { tok.hairline };
    ui.painter().rect_filled(rect, 12.0 * s, bg);
    if resp.hovered() {
        ui.painter()
            .rect_stroke(rect, 12.0 * s, egui::Stroke::new(1.0, tok.border), egui::StrokeKind::Inside);
    }
    let knob_r = 9.0 * s;
    let knob_x = if on {
        rect.max.x - 2.0 * s - knob_r
    } else {
        rect.min.x + 2.0 * s + knob_r
    };
    ui.painter().circle_filled(
        egui::Pos2::new(knob_x, rect.center().y),
        knob_r,
        egui::Color32::WHITE,
    );
    if resp.clicked() {
        return Some(!on);
    }
    None
}

fn hotkey_box(ui: &mut egui::Ui, tok: &tokens::Tokens, app: &mut SettingsApp, s: f32) {
    let box_w = ui.available_width();
    let box_h = 34.0 * s;
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::new(box_w, box_h), egui::Sense::click());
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
        app.current_combo()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.clone(), egui::FontId::proportional(13.0 * s), fg);
    ui.painter().galley(
        rect.center() - egui::Vec2::new(galley.size().x / 2.0, galley.size().y / 2.0),
        galley,
        fg,
    );
}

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
    {
        let mut label_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(label_rect).layout(egui::Layout::top_down(egui::Align::Center)),
        );
        label_ui.label(
            egui::RichText::new(title).size(12.5 * s).strong().color(tok.text_primary),
        );
        label_ui.label(
            egui::RichText::new(sub).size(11.5 * s).color(tok.text_muted),
        );
    }
    let ctrl_rect = egui::Rect::from_min_max(
        egui::Pos2::new(row.left() + label_w + 12.0, row.top()),
        egui::Pos2::new(row.right(), row.bottom()),
    );
    {
        let mut ctrl_ui = ui.new_child(egui::UiBuilder::new().max_rect(ctrl_rect));
        ctrl_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ctrl(ui);
        });
    }
}

#[path = "tokens.rs"]
mod tokens;

#[path = "assets/tray_icon.rs"]
mod tray_icon_asset;

/// 자체 아이콘(트레이와 동일한 c2 mini-card 컨셉) — 설정 창 타이틀바/태스크바에도 사용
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

fn make_icon() -> egui::IconData {
    let raw = decode_hex(tray_icon_asset::ICON_RGBA_HEX);
    egui::IconData {
        width: 32,
        height: 32,
        rgba: raw,
    }
}


struct MainApp {
    inner: SettingsApp,
    last_scale: f32,
}

impl eframe::App for MainApp {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        self.inner.capture_hotkey(&ctx);

        let tok = tokens::tokens(dark_theme(&self.inner.config));
        let s = font_scale(self.inner.config.font_scale_idx);
        // 글자 크기 변경 시 창 높이 실시간 조정
        if (s - self.last_scale).abs() > 0.01 {
            self.last_scale = s;
            let rows_h = ROW_H * s * 5.0 + ROW_GAP * 4.0;
            let needed_h = (20.0 + rows_h + 46.0).ceil() as u32;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(WINDOW_W, needed_h as f32)));
        }

        root_ui.painter().rect_filled(root_ui.max_rect(), 0.0, tok.card_bg);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(tok.card_bg))
            .show(root_ui, |ui| {
                let rect = ui.max_rect();
                let mut y = rect.top() + 20.0;

                // ── 단축키 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y),
                        egui::Pos2::new(rect.right() - 20.0, y + ROW_H * s),
                    ),
                    150.0,
                    "단축키",
                    "선택 텍스트 조회 단축키",
                    s,
                    &tok,
                    |ctrl_ui| {
                        hotkey_box(ctrl_ui, &tok, &mut self.inner, s);
                    },
                );
                y += ROW_H * s;

                if self.inner.conflict {
                    let err_rect = egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y + 2.0),
                        egui::Pos2::new(rect.right() - 20.0, y + 22.0),
                    );
                    let galley = ui.painter().layout_no_wrap(
                        "종료 단축키와 겹칩니다".to_string(),
                        egui::FontId::proportional(11.0),
                        self.inner.red(),
                    );
                    ui.painter().galley(
                        err_rect.center() - egui::Vec2::new(galley.size().x / 2.0, galley.size().y / 2.0),
                        galley,
                        self.inner.red(),
                    );
                    y += 20.0;
                }
                y += ROW_GAP;

                // ── 테마 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y),
                        egui::Pos2::new(rect.right() - 20.0, y + ROW_H * s),
                    ),
                    150.0,
                    "테마",
                    "OS 설정을 따릅니다",
                    s,
                    &tok,
                    |ctrl_ui| {
                        let cur = match self.inner.config.theme {
                            ThemeChoice::Light => 0,
                            ThemeChoice::Dark => 1,
                            ThemeChoice::System => 2,
                        };
                        if let Some(i) = segmented(ctrl_ui, &tok, &["밝음", "어둠", "시스템"], cur, s) {
                            self.inner.config.theme = match i {
                                0 => ThemeChoice::Light,
                                1 => ThemeChoice::Dark,
                                _ => ThemeChoice::System,
                            };
                        }
                    },
                );
                y += ROW_H * s + ROW_GAP;

                // ── 자동 시작 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y),
                        egui::Pos2::new(rect.right() - 20.0, y + ROW_H * s),
                    ),
                    150.0,
                    "자동 시작",
                    "로그인 시 의미들 실행",
                    s,
                    &tok,
                    |ctrl_ui| {
                        if let Some(v) = toggle(ctrl_ui, &tok, self.inner.config.auto_start, s) {
                            self.inner.config.auto_start = v;
                        }
                    },
                );
                y += ROW_H * s + ROW_GAP;

                // ── 팝업 위치 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y),
                        egui::Pos2::new(rect.right() - 20.0, y + ROW_H * s),
                    ),
                    150.0,
                    "팝업 위치",
                    "팝업이 뜨는 자리",
                    s,
                    &tok,
                    |ctrl_ui| {
                        let cur = match self.inner.config.position {
                            PositionChoice::Center => 0,
                            PositionChoice::TopLeft => 1,
                            PositionChoice::TopRight => 2,
                            PositionChoice::BottomLeft => 3,
                            PositionChoice::BottomRight => 4,
                        };
                        if let Some(i) = segmented(
                            ctrl_ui,
                            &tok,
                            &["중앙", "좌상", "우상", "좌하", "우하"],
                            cur,
                            s,
                        ) {
                            self.inner.config.position = match i {
                                1 => PositionChoice::TopLeft,
                                2 => PositionChoice::TopRight,
                                3 => PositionChoice::BottomLeft,
                                4 => PositionChoice::BottomRight,
                                _ => PositionChoice::Center,
                            };
                        }
                    },
                );
                y += ROW_H * s + ROW_GAP;

                // ── 글자 크기 행 ──
                paint_row(
                    ui,
                    egui::Rect::from_min_max(
                        egui::Pos2::new(rect.left() + 20.0, y),
                        egui::Pos2::new(rect.right() - 20.0, y + ROW_H * s),
                    ),
                    150.0,
                    "글자 크기",
                    "팝업 타이포그래피 스케일",
                    s,
                    &tok,
                    |ctrl_ui| {
                        if let Some(i) = segmented(
                            ctrl_ui,
                            &tok,
                            &["100%", "125%", "150%"],
                            self.inner.config.font_scale_idx,
                            s,
                        ) {
                            self.inner.config.font_scale_idx = i;
                        }
                    },
                );

                // ── 푸터: 하단 고정 ──
                let foot_h = 46.0;
                let foot_top = rect.bottom() - foot_h;
                ui.painter().hline(
                    rect.left()..=rect.right(),
                    foot_top,
                    egui::Stroke::new(1.0, tok.hairline),
                );
                let exit_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(rect.left() + 20.0, foot_top + 11.0),
                    egui::Pos2::new(rect.left() + 110.0, foot_top + 35.0),
                );
                let exit_resp = ui.interact(
                    exit_rect,
                    ui.scope_id().with("exit_btn"),
                    egui::Sense::click(),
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
                    exit_rect.center() - egui::Vec2::new(exit_galley.size().x / 2.0, exit_galley.size().y / 2.0),
                    exit_galley,
                    exit_color,
                );
                if exit_resp.clicked() {
                    QUIT_REQUESTED.store(true, Ordering::Relaxed);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                let galley = ui.painter().layout_no_wrap(
                    VERSION.to_string(),
                    egui::FontId::proportional(11.0),
                    tok.text_muted,
                );
                ui.painter().galley(
                    egui::Pos2::new(rect.right() - 20.0 - galley.size().x,
                        foot_top + (foot_h - galley.size().y) / 2.0),
                    galley,
                    tok.text_muted,
                );
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.inner.save();
    }
}

/// 설정 창을 열고 닫을 때까지 잠든다.
/// - 종료 버튼: QUIT_REQUESTED 세팅 + 창 닫기 (앱은 main에서 감지해 종료)
/// - 다른 경로로 창이 닫혀도 설정을 저장한다.
pub fn run_settings() -> eframe::Result<()> {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("의미들")
            .with_icon(make_icon())
            .with_inner_size([WINDOW_W, WINDOW_H])
            .with_resizable(false)
            .with_decorations(true)
            .with_transparent(false)
            .with_taskbar(true),
        ..Default::default()
    };
    options.event_loop_builder = Some(Box::new(|builder| {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
    }));
    let cfg = load_config();
    let app = Box::new(move |_cc: &eframe::CreationContext<'_>| {
        Ok(Box::new(MainApp {
            inner: SettingsApp::new(cfg.clone()),
            last_scale: font_scale(cfg.font_scale_idx),
        }) as Box<dyn eframe::App>)
    });
    let _ = cfg; // 클로저가 cfg를 이동시키고 저장은 on_exit에서 처리
    eframe::run_native("의미들", options, app)
}
