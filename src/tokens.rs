
use egui::Color32;

#[derive(Clone, Copy)]
pub struct Tokens {
    pub card_bg: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_meaning: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub chip_bg: Color32,
    pub example_bg: Color32,
    pub hairline: Color32,
    pub hover_bg: Color32,
    pub accent_bar: Color32,
}

pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            card_bg: Color32::from_rgb(0x1E, 0x1A, 0x28),
            border: Color32::from_rgb(0x3A, 0x33, 0x50),
            text_primary: Color32::from_rgb(0xF2, 0xF0, 0xF7),
            text_meaning: Color32::from_rgb(0xE3, 0xE0, 0xEB),
            text_secondary: Color32::from_rgb(0xA6, 0xA3, 0xB6),
            text_muted: Color32::from_rgb(0x7E, 0x7B, 0x8E),
            accent: Color32::from_rgb(0xC4, 0xB5, 0xFD),
            chip_bg: Color32::from_rgb(0x2E, 0x28, 0x40),
            example_bg: Color32::from_rgb(0x26, 0x20, 0x31),
            hairline: Color32::from_rgb(0x33, 0x2D, 0x42),
            hover_bg: Color32::from_rgb(0x33, 0x2D, 0x42),
            accent_bar: Color32::from_rgb(0xC4, 0xB5, 0xFD),
        }
    } else {
        Tokens {
            card_bg: Color32::WHITE,
            border: Color32::from_rgb(0xE8, 0xE4, 0xF0),
            text_primary: Color32::from_rgb(0x17, 0x15, 0x1F),
            text_meaning: Color32::from_rgb(0x26, 0x23, 0x2E),
            text_secondary: Color32::from_rgb(0x5A, 0x57, 0x64),
            text_muted: Color32::from_rgb(0x92, 0x8E, 0x9E),
            accent: Color32::from_rgb(0x7C, 0x3A, 0xED),
            chip_bg: Color32::from_rgb(0xF1, 0xEB, 0xFB),
            example_bg: Color32::from_rgb(0xF8, 0xF6, 0xFC),
            hairline: Color32::from_rgb(0xEC, 0xE8, 0xF4),
            hover_bg: Color32::from_rgb(0xF0, 0xEC, 0xF8),
            accent_bar: Color32::from_rgb(0xC4, 0xB5, 0xFD),
        }
    }
}
