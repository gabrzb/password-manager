use rune::{El, col, icon, row, text};

use super::Side;
use crate::core::crypto;
use crate::ui::icons;
use crate::ui::theme::{self, BODY};

pub const PHRASE_HINT: &str = "Ou use uma frase com quatro palavras que não combinam entre si.";

/// What a new vault password needs, and whether `password` has it.
pub fn rules(password: &str) -> [(&'static str, bool); 5] {
    let rules = crypto::master_rules(password);
    [
        ("12 ou mais caracteres", rules.long),
        ("Maiúscula e minúscula", rules.both_cases),
        ("Número", rules.digit),
        ("Símbolo", rules.symbol),
        ("Difícil de adivinhar", rules.hard_to_guess),
    ]
}

pub fn rule_label(label: &str, met: bool) -> String {
    format!("{label}: {}", if met { "cumprido" } else { "falta" })
}

/// What a new vault password needs, ticked off while it is typed.
pub fn password_rules(side: Side, password: &str) -> El {
    let (ink, muted) = match side {
        Side::Identity => (theme::text_on_identity(), theme::text_on_identity_muted()),
        Side::Secret => (theme::text_on_secret(), theme::text_on_secret_muted()),
    };
    let item = |(label, met): (&str, bool)| {
        let (glyph, color) = if met { (&icons::CHECK_CIRCLE, ink) } else { (&icons::CIRCLE, muted) };
        row()
            .key(format!("rule-{label}"))
            .role("listitem")
            .label(rule_label(label, met))
            .pr(8.0)
            .gap(6.0)
            .center_y()
            .child(icon(glyph, 18.0).color(color))
            .child(text(label).font(BODY).color(color).a11y_hidden())
    };
    let list = row().key("rules").role("list").flex_wrap().gap(8.0);
    if crypto::is_strong_phrase(password) {
        return list.child(item(("Senha forte", true)));
    }
    col()
        .gap(8.0)
        .child(list.children(rules(password).map(item)))
        .child(text(PHRASE_HINT).font(BODY).color(muted).wrap())
}
