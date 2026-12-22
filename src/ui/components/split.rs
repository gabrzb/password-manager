use rune::{El, el, row};

use crate::ui::theme;

/// The dark identity side and the light secret side shared by every screen.
pub fn split(identity: El, secret: El) -> El {
    let identity = el().key("identity").grow(1.0).h_full().center().fill(theme::surface_identity()).child(identity);
    let secret = el().key("secret").grow(1.0).h_full().center().fill(theme::surface_secret()).child(secret);
    row().w_full().h_full().child(identity).child(secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn both_sides_share_the_window() {
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new((), |_, _| split(el(), el()), (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.presented("identity").unwrap().0, [0.0, 0.0, 640.0, 800.0]);
        assert_eq!(rt.presented("secret").unwrap().0, [640.0, 0.0, 640.0, 800.0]);
    }
}
