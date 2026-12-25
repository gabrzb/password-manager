mod button;
mod dial;
mod field;
mod login_lock;
mod logo;
mod padlock;
mod pen;
mod pins;
mod ring;
mod rules;
mod safe;
mod secret;
mod sidebar;
mod split;
mod toggles;

pub use button::{Tone, button, disabled, icon_button, round_button};
pub use dial::{Dial, Scale};
pub use field::{DOTS, field, labeled, search_field};
pub use login_lock::LoginLock;
pub use logo::logo;
pub use padlock::{VAULT_SIDE, padlock};
pub use pins::{Pin, VaultLock};
pub use ring::{bracket, key_link, key_on_ring, key_ring};
pub use rules::password_rules;
pub use safe::Safe;
pub use secret::{closed_secret, filling_secret};
pub use sidebar::{sidebar, title};
pub use split::{name_side, section, split};
pub use toggles::{segmented, stepper, switch};

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Identity,
    Secret,
}
