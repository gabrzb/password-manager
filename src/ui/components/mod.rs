mod bite;
mod button;
mod dial;
mod field;
mod lock;
mod lock_scene;
mod logo;
mod ring;
mod rules;
mod secret;
mod sidebar;
mod split;
mod toggles;

pub use button::{Tone, button, disabled, floating_button, icon_button};
pub use dial::{Dial, Scale};
pub use field::{field, labeled, search_field};
pub use lock::{Pin, TYPED, lock_row};
pub use lock_scene::{VAULT_SIDE, lock_scene, padlock};
pub use logo::logo;
pub use ring::{key_link, key_on_ring, key_ring};
pub use rules::password_rules;
pub use secret::{closed_secret, filling_secret, large_secret};
pub use sidebar::{sidebar, title};
pub use split::{name_side, section, split};
pub use toggles::{segmented, stepper, switch};

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Identity,
    Secret,
}
