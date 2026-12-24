mod bite;
mod button;
mod dial;
mod field;
mod lock;
mod lock_scene;
mod logo;
mod ring;
mod secret;
mod sidebar;
mod split;
mod toggles;

pub use button::{Tone, button, disabled, icon_button};
pub use dial::dial;
pub use field::{field, labeled, search_field};
pub use lock::{Pin, TYPED, lock_row};
pub use lock_scene::{HEIGHT as LOCK_HEIGHT, VAULT_SIDE, lock_scene, padlock};
pub use logo::logo;
pub use ring::{key_link, key_on_ring, key_ring};
pub use secret::{closed_secret, filling_secret, large_secret};
pub use sidebar::sidebar;
pub use split::{name_side, split};
pub use toggles::{segmented, stepper, switch};

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Identity,
    Secret,
}
