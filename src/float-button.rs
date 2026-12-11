use eframe::NativeOptions;
use egui::{Color32, Pos2, Rect, Sense, StrokeKind, Vec2, ViewportCommand};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

pub const BTN_W: f32 = 44.0;
pub const BTN_H: f32 = 32.0;
pub const AUTO_HIDE_MS: u64 = 3500;

const BTN_RADIUS: f32 = 12.0;
const EMOJI_SIZE: f32 = 17.0;
const REPLANT_INTERVAL_MS: u64 = 100;

pub struct FloatButtonApp {
    dark: bool,
    started: Instant,
    hwnd: Option<isize>,
    daemon_hwnd: Option<HWND>,
}

impl FloatButtonApp {
    pub fn new(cc: &eframe::CreationContext<'_>, x: f32, y: f32, dark: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(BTN_W, BTN_H)));

        #[cfg(target_os = "windows")]
        if let Some(window) = cc.winit_window() {
            use winit::platform::windows::WindowExtWindows as _;
            window.set_undecorated_shadow(false);
        }

        let mut hwnd_keep: Option<isize> = None;
        #[cfg(target_os = "windows")]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(handle) = cc.window_handle() {
                if let RawWindowHandle::Win32(w) = handle.as_raw() {
                    unsafe {
                        crate::popup_card::init_window_chrome(w.hwnd.get() as *mut std::os::raw::c_void);
                    }
                    hwnd_keep = Some(w.hwnd.get() as isize);
                }
            }
        }
        #[cfg(target_os = "windows")]
        let daemon = unsafe { FindWindowW(windows::core::w!("의미들_Class"), None) }.ok();
        #[cfg(not(target_os = "windows"))]
        let daemon: Option<HWND> = None;
        #[cfg(target_os = "windows")]
        if daemon.is_none() {
            crate::log("떠 있는 버튼: 부모 창을 찾지 못함 — 클릭 시 조회 없음");
        }

        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));

        Self {
            dark,
            started: Instant::now(),
            hwnd: hwnd_keep,
            daemon_hwnd: daemon,
        }
    }
}

impl eframe::App for FloatButtonApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root_ui.ctx().clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(REPLANT_INTERVAL_MS));

        if self.started.elapsed().as_millis() as u64 >= AUTO_HIDE_MS {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        #[cfg(target_os = "windows")]
        if let Some(hwnd) = self.hwnd {
            unsafe {
                crate::popup_card::ensure_popup_chrome(hwnd as *mut std::os::raw::c_void);
            }
        }

        let tok = tokens::tokens(self.dark);

        let clicked = egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(root_ui, |ui| {
                let pill = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(BTN_W, BTN_H));
                let resp = ui.interact(pill, ui.id().with("pill"), Sense::click());
                let hovered = resp.hovered();
                let bg = if hovered { tok.chip_bg } else { tok.card_bg };
                ui.painter().rect(
                    pill,
                    BTN_RADIUS,
                    bg,
                    egui::Stroke::new(1.0, tok.accent),
                    StrokeKind::Inside,
                );
                let emoji_color = if hovered { tok.text_primary } else { tok.accent };
                let galley = ui.painter().layout_no_wrap(
                    "💡".to_string(),
                    egui::FontId::proportional(EMOJI_SIZE),
                    emoji_color,
                );
                ui.painter().galley(
                    Pos2::new(
                        pill.center().x - galley.size().x / 2.0,
                        pill.center().y - galley.size().y / 2.0,
                    ),
                    galley,
                    emoji_color,
                );
                resp.clicked()
            })
            .inner;

        if clicked {
            if let Some(hwnd) = self.daemon_hwnd {
                unsafe {
                    let _ = PostMessageW(
                        Some(hwnd),
                        crate::WM_APP_BUTTON_TRIGGER,
                        WPARAM::default(),
                        LPARAM::default(),
                    );
                }
                crate::log("떠 있는 버튼 클릭 → 조회 요청");
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

pub fn run_float_button(x: f32, y: f32, dark: bool) -> eframe::Result<()> {
    let vb = egui::ViewportBuilder::default()
        .with_inner_size(Vec2::new(BTN_W, BTN_H))
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_position(Pos2::new(x, y))
        .with_resizable(false);

    let mut opts = NativeOptions {
        viewport: vb,
        ..Default::default()
    };
    opts.event_loop_builder = Some(Box::new(|builder| {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
    }));

    eframe::run_native(
        "의미들",
        opts,
        Box::new(move |cc| {
            Ok(Box::new(FloatButtonApp::new(cc, x, y, dark)) as Box<dyn eframe::App>)
        }),
    )
}

#[path = "tokens.rs"]
mod tokens;