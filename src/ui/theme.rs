use std::cell::Cell;

use rune::tok::TextStyle;
use rune::Color;

#[derive(Clone, Copy, PartialEq)]
pub enum Palette {
    Contrast,
    Light,
    Dark,
}

thread_local! {
    static PALETTE: Cell<Palette> = const { Cell::new(Palette::Contrast) };
}

pub fn paint_with(palette: Palette) {
    PALETTE.set(palette);
}

macro_rules! colors {
    ($($name:ident = $contrast:literal, $light:literal, $dark:literal;)*) => {
        $(pub fn $name() -> Color {
            Color::srgb(match PALETTE.get() {
                Palette::Contrast => $contrast,
                Palette::Light => $light,
                Palette::Dark => $dark,
            })
        })*
    };
}

colors! {
    surface_navigation = 0x1F1F1F, 0xDADDDD, 0x161616;
    surface_identity = 0x272727, 0xF3F4F4, 0x1F1F1F;
    surface_secret = 0xE6E7E7, 0xE1E4E4, 0x333535;
    surface_raised_identity = 0x363636, 0xFFFFFF, 0x303030;
    surface_raised_secret = 0xF7F7F7, 0xFFFFFF, 0x434545;
    surface_hover = 0x2B2B2B, 0xCFD3D3, 0x232323;
    text_on_identity = 0xF4F4F4, 0x272727, 0xF4F4F4;
    text_on_identity_muted = 0xABABAB, 0x5C5C5C, 0xABABAB;
    text_on_secret = 0x272727, 0x272727, 0xF4F4F4;
    text_on_secret_muted = 0x5C5C5C, 0x565656, 0xBDBDBD;
    text_on_pin = 0x272727, 0x272727, 0x272727;
    text_on_action_identity = 0x272727, 0xF4F4F4, 0x272727;
    text_on_action_secret = 0xF4F4F4, 0xF4F4F4, 0x272727;
    border_on_identity = 0x454545, 0xBFC3C3, 0x454545;
    border_on_secret = 0xC2C4C4, 0xBFC3C3, 0x5A5D5D;
    action_on_identity = 0xF4F4F4, 0x272727, 0xF4F4F4;
    action_on_identity_hover = 0xD6D7D7, 0x454545, 0xD6D7D7;
    action_on_secret = 0x272727, 0x272727, 0xF4F4F4;
    action_on_secret_hover = 0x454545, 0x454545, 0xD6D7D7;
    outline = 0xF4F4F4, 0x272727, 0xF4F4F4;
    focus = 0x90A9B7, 0x47697C, 0x90A9B7;
    focus_on_secret = 0x272727, 0x272727, 0xF4F4F4;
    switch_off = 0x8A8C8C, 0x8A8C8C, 0x7A7D7D;
    pin_password = 0xEFD09E, 0xEFD09E, 0xEFD09E;
    pin_note = 0xD2D8B3, 0xD2D8B3, 0xD2D8B3;
    pin_wifi = 0x90A9B7, 0xA9BFCB, 0x90A9B7;
    mark_password = 0xEFD09E, 0x8F6414, 0xEFD09E;
    mark_note = 0xD2D8B3, 0x626B2E, 0xD2D8B3;
    mark_wifi = 0x90A9B7, 0x47697C, 0x90A9B7;
    pin_misaligned = 0xD4AA7D, 0xD4AA7D, 0xD4AA7D;
    mark_misaligned = 0xD4AA7D, 0x8A5A22, 0xD4AA7D;
    pin_secret = 0x272727, 0x272727, 0x141414;
    pin_secret_division = 0x4C4C4C, 0x4C4C4C, 0x5C5C5C;
    pin_setting = 0xC9CACA, 0xCDD0D0, 0xC9CACA;
    pin_track = 0xD3D5D5, 0xCFD3D3, 0x434545;
    pin_hole = 0x1A1A1A, 0xDDE0E0, 0x141414;
    safe = 0x363636, 0x8A8F8F, 0x2B2B2B;
    safe_inside = 0x1A1A1A, 0x272727, 0x141414;
    text_on_safe = 0xF4F4F4, 0xF4F4F4, 0xF4F4F4;
    wheel_idle = 0x7A6C56, 0x7A6C56, 0x7A6C56;
    spring_line = 0x9A9D9D, 0x9A9D9D, 0x9A9D9D;
    copy_new = 0xE2E4E3, 0xE2E4E3, 0x414444;
    copy_week = 0xB0B5B5, 0xB0B5B5, 0x2A2D2D;
    copy_old = 0x545454, 0x545454, 0x1E1F1F;
    corridor = 0x6B6B6B, 0x6B6B6B, 0x4C4C4C;
    corridor_end = 0x161616, 0x161616, 0x111111;
    metal = 0xC9CACA, 0xA6ABAB, 0xC9CACA;
    key_on_secret = 0x272727, 0x272727, 0xC9CACA;
}

pub fn overlay() -> Color {
    Color::srgb(0x1F1F1F).alpha(0.7)
}

pub const BODY: TextStyle = TextStyle::new(14.0, 400.0);
pub const TITLE: TextStyle = TextStyle::new(20.0, 400.0);
pub const HEADLINE: TextStyle = TextStyle::new(28.0, 400.0);
pub const DISPLAY: TextStyle = TextStyle::new(48.0, 400.0);

pub const CONTROL_HEIGHT: f32 = 40.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_SURFACE: f32 = 14.0;
pub const RADIUS_PIN: f32 = 20.0;
