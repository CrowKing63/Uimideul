//! 공유 디자인 토큰 — design-popup-card.md §3 (밝음) + 다크 테마 표와 1:1.
//! 두 샘플(의미들, 의미들-설정)이 이 모듈을 공유해 디자인 일관성을 유지한다.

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

/// dark=true 면 다크 토큰 (design-popup-card.md §3 "다크 테마" 표 값).
pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            card_bg: Color32::from_rgb(0x1E, 0x1A, 0x28), // #1E1A28
            border: Color32::from_rgb(0x3A, 0x33, 0x50), // #3A3350
            text_primary: Color32::from_rgb(0xF2, 0xF0, 0xF7), // #F2F0F7
            text_meaning: Color32::from_rgb(0xE3, 0xE0, 0xEB), // #E3E0EB
            text_secondary: Color32::from_rgb(0xA6, 0xA3, 0xB6), // #A6A3B6
            text_muted: Color32::from_rgb(0x7E, 0x7B, 0x8E), // #7E7B8E
            accent: Color32::from_rgb(0xC4, 0xB5, 0xFD), // #C4B5FD 라벤더
            chip_bg: Color32::from_rgb(0x2E, 0x28, 0x40), // #2E2840
            example_bg: Color32::from_rgb(0x26, 0x20, 0x31), // #262031
            hairline: Color32::from_rgb(0x33, 0x2D, 0x42), // #332D42
            hover_bg: Color32::from_rgb(0x33, 0x2D, 0x42), // #332D42
            accent_bar: Color32::from_rgb(0xC4, 0xB5, 0xFD), // #C4B5FD 라벤더
        }
    } else {
        Tokens {
            card_bg: Color32::WHITE, // #FFFFFF
            border: Color32::from_rgb(0xE8, 0xE4, 0xF0), // #E8E4F0
            text_primary: Color32::from_rgb(0x17, 0x15, 0x1F), // #17151F
            text_meaning: Color32::from_rgb(0x26, 0x23, 0x2E), // #26232E
            text_secondary: Color32::from_rgb(0x5A, 0x57, 0x64), // #5A5764
            text_muted: Color32::from_rgb(0x92, 0x8E, 0x9E), // #928E9E
            accent: Color32::from_rgb(0x7C, 0x3A, 0xED), // #7C3AED violet-600
            chip_bg: Color32::from_rgb(0xF1, 0xEB, 0xFB), // #F1EBFB
            example_bg: Color32::from_rgb(0xF8, 0xF6, 0xFC), // #F8F6FC
            hairline: Color32::from_rgb(0xEC, 0xE8, 0xF4), // #ECE8F4
            hover_bg: Color32::from_rgb(0xF0, 0xEC, 0xF8), // #F0ECF8
            accent_bar: Color32::from_rgb(0xC4, 0xB5, 0xFD), // #C4B5FD 라벤더
        }
    }
}
