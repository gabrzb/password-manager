use std::cell::Cell;

/// Smallest window that fits the names and the secrets side by side.
pub const DESKTOP: (f32, f32) = (1100.0, 660.0);
/// Narrowest phone the stacked pages are drawn for.
const PHONE_WIDTH: f32 = 360.0;
/// Height that a floating button takes at the bottom of a page.
pub const FLOATING_ROOM: f32 = 88.0;
const SIDEBAR: f32 = 240.0;
const NAME_SIDE: f32 = 380.0;

#[derive(Clone, Copy)]
struct Layout {
    width: f32,
    height: f32,
    compact: bool,
}

thread_local! {
    static LAYOUT: Cell<Layout> =
        const { Cell::new(Layout { width: DESKTOP.0, height: DESKTOP.1, compact: false }) };
}

/// Zoom for a window of `size` points, which also decides between the two layouts.
pub fn zoom(size: (f32, f32), wanted: f32) -> f32 {
    let compact = size.0 < DESKTOP.0;
    let room = if compact { size.0 / PHONE_WIDTH } else { (size.0 / DESKTOP.0).min(size.1 / DESKTOP.1) };
    LAYOUT.set(Layout { compact, ..LAYOUT.get() });
    wanted.min(room.max(1.0))
}

pub fn measure(width: f32, height: f32) {
    LAYOUT.set(Layout { width, height, ..LAYOUT.get() });
}

pub fn size() -> (f32, f32) {
    let Layout { width, height, .. } = LAYOUT.get();
    (width, height)
}

/// Too narrow for the sidebar and the two sides: one column, with the pages in a menu.
pub fn compact() -> bool {
    LAYOUT.get().compact
}

pub fn page_width() -> f32 {
    let Layout { width, compact, .. } = LAYOUT.get();
    if compact { width } else { width - SIDEBAR }
}

/// Width of the names in a list, where they stay beside the secrets in both layouts.
pub fn name_width() -> f32 {
    if compact() { (page_width() * 0.64).round() } else { NAME_SIDE }
}

/// Space at the sides of a page.
pub fn margin() -> f32 {
    if compact() { 16.0 } else { 24.0 }
}

/// A phone on its side, or a small one with the keyboard open: no height to spare for drawings.
pub fn short() -> bool {
    compact() && size().1 < 400.0
}

/// Share of the login screen taken by the drawing of the lock.
pub fn lock_share() -> f32 {
    if short() {
        0.0
    } else if compact() {
        0.42
    } else {
        0.64
    }
}
