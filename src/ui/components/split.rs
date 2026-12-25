use rune::{El, col, row};

use crate::ui::{layout, theme};

/// The two sides of a page, one above the other when there is no room for both.
pub fn section(identity: El, secret: El) -> El {
    if layout::compact() {
        col().w_full().child(identity.w_full()).child(secret.w_full())
    } else {
        split(identity, secret)
    }
}

pub fn split(identity: El, secret: El) -> El {
    row().w_full().child(identity).child(secret.grow(1.0).min_w(0.0))
}

pub fn name_side() -> El {
    col().key("name-side").w(layout::name_width()).fill(theme::surface_identity())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn the_cut_line_stays_put_while_the_secret_side_takes_the_rest() {
        let view = |_: &(), _: &mut rune::Cx<()>| split(name_side().h(48.0), col().key("secret"));
        let mut rt = Runtime::new((), view, (1040.0, 48.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(rt.presented("name-side").unwrap().0, [0.0, 0.0, 400.0, 48.0]);
        assert_eq!(rt.presented("secret").unwrap().0, [400.0, 0.0, 640.0, 48.0]);
    }
}
