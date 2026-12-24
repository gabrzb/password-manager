use rune::{El, col, icon, row, text};

use super::Side;
use crate::core::crypto;
use crate::ui::icons;
use crate::ui::theme::{self, BODY};

/// What a new vault password needs, ticked off while it is typed.
pub fn password_rules(side: Side, password: &str) -> El {
    let (ink, muted) = match side {
        Side::Identity => (theme::text_on_identity(), theme::text_on_identity_muted()),
        Side::Secret => (theme::text_on_secret(), theme::text_on_secret_muted()),
    };
    let item = |label: &str, met: bool| {
        let (glyph, color, state) =
            if met { (&icons::CHECK_CIRCLE, ink, "cumprido") } else { (&icons::CIRCLE, muted, "falta") };
        row()
            .key(format!("rule-{label}"))
            .role("listitem")
            .label(format!("{label}: {state}"))
            .pr(8.0)
            .gap(6.0)
            .center_y()
            .child(icon(glyph, 18.0).color(color))
            .child(text(label).font(BODY).color(color).a11y_hidden())
    };
    let list = row().key("rules").role("list").flex_wrap().gap(8.0);
    if crypto::is_strong_phrase(password) {
        return list.child(item("Senha forte", true));
    }
    let rules = crypto::master_rules(password);
    let list = list
        .child(item("12 ou mais caracteres", rules.long))
        .child(item("Maiúscula e minúscula", rules.both_cases))
        .child(item("Número", rules.digit))
        .child(item("Símbolo", rules.symbol))
        .child(item("Difícil de adivinhar", rules.hard_to_guess));
    col().gap(8.0).child(list).child(
        text("Ou use uma frase com quatro palavras que não combinam entre si.").font(BODY).color(muted).wrap(),
    )
}
