mod button;
mod field;
mod lock;
mod logo;
mod secret;
mod sidebar;
mod split;
mod spring;
mod toggles;

pub use button::{Tone, button, disabled, icon_button};
pub use field::{field, labeled, search_field};
pub use lock::{Pin, PinState, TYPED, cut_key, key_cell, key_tip, lock_face, lock_row, typing_pins};
pub use logo::logo;
pub use secret::{closed_secret, filling_secret, open_secret};
pub use sidebar::sidebar;
pub use split::{name_side, split};
pub use spring::coil;
pub use toggles::{segmented, stepper, switch};

/// Which half of the lock a control sits on.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Identity,
    Secret,
}
