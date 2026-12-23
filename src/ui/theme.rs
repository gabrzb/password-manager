use rune::tok::TextStyle;
use rune::Color;

macro_rules! colors {
    ($($name:ident = $hex:literal;)*) => {
        $(pub fn $name() -> Color {
            Color::srgb($hex)
        })*
    };
}

colors! {
    surface_navigation = 0x1F1F1F;
    surface_identity = 0x272727;
    surface_secret = 0xE6E7E7;
    surface_raised_identity = 0x363636;
    surface_raised_secret = 0xF7F7F7;
    surface_hover = 0x2B2B2B;
    text_on_identity = 0xF4F4F4;
    text_on_identity_muted = 0xABABAB;
    text_on_secret = 0x272727;
    text_on_secret_muted = 0x5C5C5C;
    border_on_identity = 0x454545;
    border_on_secret = 0xC2C4C4;
    action_on_identity = 0xF4F4F4;
    action_on_identity_hover = 0xD6D7D7;
    action_on_secret = 0x272727;
    action_on_secret_hover = 0x454545;
    focus = 0x90A9B7;
    focus_on_secret = 0x272727;
    switch_off = 0x8A8C8C;
    pin_password = 0xEFD09E;
    pin_note = 0xD2D8B3;
    pin_wifi = 0x90A9B7;
    pin_misaligned = 0xD4AA7D;
    pin_secret = 0x272727;
    pin_secret_division = 0x4C4C4C;
    pin_setting = 0xC9CACA;
    pin_track = 0xD3D5D5;
    pin_hole = 0x1A1A1A;
    spring = 0xC9CACA;
    spring_line = 0x9A9D9D;
    metal = 0xC9CACA;
}

pub fn overlay() -> Color {
    Color::srgb(0x1F1F1F).alpha(0.7)
}

pub const BODY: TextStyle = TextStyle::new(14.0, 400.0);
pub const TITLE: TextStyle = TextStyle::new(20.0, 400.0);
pub const HEADLINE: TextStyle = TextStyle::new(28.0, 400.0);
pub const DISPLAY: TextStyle = TextStyle::new(48.0, 400.0);

pub const CONTROL_HEIGHT: f32 = 40.0;
pub const NAME_WIDTH: f32 = 380.0;
pub const RADIUS_CONTROL: f32 = 10.0;
pub const RADIUS_SURFACE: f32 = 14.0;
pub const RADIUS_PIN: f32 = 20.0;
