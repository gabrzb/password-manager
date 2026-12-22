use rune::tok::type_;
use rune::{AppSpec, Color, Cx, El, el, row, text};

#[derive(Default)]
struct State;

fn view(_: &State, _: &mut Cx<State>) -> El {
    let identity = el().key("identity").grow(1.0).h_full().center().fill(Color::srgb(0x272727))
        .child(text("Lacre").font(type_::TITLE).color(Color::srgb(0xF4F4F4)));
    let secret = el().key("secret").grow(1.0).h_full().fill(Color::srgb(0xE6E7E7));
    row().w_full().h_full().child(identity).child(secret)
}

fn main() {
    rune::run(AppSpec::new("Lacre", (1280.0, 800.0), State::default, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn both_sides_share_the_window() {
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(State, view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.presented("identity").unwrap().0, [0.0, 0.0, 640.0, 800.0]);
        assert_eq!(rt.presented("secret").unwrap().0, [640.0, 0.0, 640.0, 800.0]);
    }
}
