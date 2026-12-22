use rune::tok::type_;
use rune::{AppSpec, Color, Cx, El, el, row, text};

#[derive(Default)]
struct Estado;

fn tela(_: &Estado, _: &mut Cx<Estado>) -> El {
    let nome = el().key("nome").grow(1.0).h_full().center().fill(Color::srgb(0x272727))
        .child(text("Lacre").font(type_::TITLE).color(Color::srgb(0xF4F4F4)));
    let segredo = el().key("segredo").grow(1.0).h_full().fill(Color::srgb(0xE6E7E7));
    row().w_full().h_full().child(nome).child(segredo)
}

fn main() {
    rune::run(AppSpec::new("Lacre", (1280.0, 800.0), Estado::default, tela));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn os_dois_lados_dividem_a_janela() {
        let env = Env { system_dark: true, scale: 1.0 };
        let mut rt = Runtime::new(Estado, tela, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert_eq!(rt.presented("nome").unwrap().0, [0.0, 0.0, 640.0, 800.0]);
        assert_eq!(rt.presented("segredo").unwrap().0, [640.0, 0.0, 640.0, 800.0]);
    }
}
