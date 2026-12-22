pub mod components;
pub mod theme;

use rune::tok::type_;
use rune::{AppSpec, Cx, El, el, text};

#[derive(Default)]
pub struct State;

pub fn app() -> AppSpec<State> {
    AppSpec::new("Lacre", (1280.0, 800.0), State::default, view)
}

fn view(_: &State, _: &mut Cx<State>) -> El {
    let name = text("Lacre").font(type_::TITLE).color(theme::text_on_identity());
    components::split(name, el())
}
