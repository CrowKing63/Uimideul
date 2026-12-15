use eframe::NativeOptions;
use egui::{Color32, Pos2, Rect, Sense, StrokeKind, Vec2, ViewportCommand};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

pub const BTN_W: f32 = 44.0;
pub const BTN_H: f32 = 44.0;
pub const AUTO_HIDE_MS: u64 = 3500;

const BTN_RADIUS: f32 = 12.0;
const BOOK_SCALE: f32 = 0.75;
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
                let center = pill.center();
                let map = |vx: f32, vy: f32| {
                    Pos2::new(
                        center.x + (vx - 24.0) * BOOK_SCALE,
                        center.y + (vy - 24.0) * BOOK_SCALE,
                    )
                };
                let left_page: Vec<Pos2> = vec![
                    map(24.0, 15.0),
                    map(8.0, 13.5),
                    map(8.0, 34.0),
                    map(24.0, 35.0),
                ];
                let right_page: Vec<Pos2> = vec![
                    map(24.0, 15.0),
                    map(40.0, 13.5),
                    map(40.0, 34.0),
                    map(24.0, 35.0),
                ];
                let book_stroke = egui::Stroke::new(1.5, tok.accent);
                let book_fill = if hovered { tok.card_bg } else { tok.chip_bg };
                let shadow_rgb: (u8, u8, u8) = if self.dark {
                    (0, 0, 0)
                } else {
                    (60, 30, 110)
                };
                for &(dy, alpha) in &[(1.2f32, 70u8), (2.4f32, 45u8)] {
                    let shade = Color32::from_rgba_unmultiplied(
                        shadow_rgb.0,
                        shadow_rgb.1,
                        shadow_rgb.2,
                        alpha,
                    );
                    let left_shadow: Vec<Pos2> =
                        left_page.iter().map(|p| Pos2::new(p.x, p.y + dy)).collect();
                    let right_shadow: Vec<Pos2> =
                        right_page.iter().map(|p| Pos2::new(p.x, p.y + dy)).collect();
                    ui.painter()
                        .add(egui::Shape::convex_polygon(left_shadow, shade, egui::Stroke::NONE));
                    ui.painter()
                        .add(egui::Shape::convex_polygon(right_shadow, shade, egui::Stroke::NONE));
                }
                ui.painter()
                    .add(egui::Shape::convex_polygon(left_page, book_fill, book_stroke));
                ui.painter()
                    .add(egui::Shape::convex_polygon(right_page, book_fill, book_stroke));
                ui.painter().add(egui::Shape::line(
                    vec![map(24.0, 15.0), map(24.0, 35.0)],
                    book_stroke,
                ));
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