use super::layout;
use super::state::{Page, Screen, State};
use crate::core::model::{Kind, TRASH_DAYS};

/// What is worth knowing about the page the user is on, and does not show by itself.
pub fn about(state: &State) -> Option<(&'static str, String)> {
    let Screen::Page(page) = state.screen else {
        return None;
    };
    if state.editor.active {
        let text = "Guardar a chave 2FA junta a senha e o segundo fator no mesmo cofre: quem abrir o cofre terá os dois.";
        return (state.editor.kind == Kind::Password).then(|| ("Chave 2FA", text.into()));
    }
    let days = format!("Um registro excluído fica aqui por {TRASH_DAYS} dias e depois some de vez.");
    Some(match page {
        Page::Home if state.search.text.is_empty() => (
            "Geral",
            "Cada pino é um registro. Os que estão fora da linha são senhas com aviso.\n\
             Os últimos registros usados aparecem embaixo até o cofre ser bloqueado."
                .into(),
        ),
        Page::Generator => (
            "Gerador",
            "Cada bit dobra as tentativas necessárias para adivinhar a senha. A partir de 75, ela é forte.\n\
             As senhas descartadas ficam na lista até o cofre ser bloqueado."
                .into(),
        ),
        Page::Backup if state.app_folder.is_some() => (
            "Backup",
            "O cofre some se o app for desinstalado. Guarde uma cópia em outro lugar.\n\
             A cópia é cifrada com a senha do cofre. Para abrir, use Trocar de cofre e depois Buscar arquivo."
                .into(),
        ),
        Page::Backup => (
            "Backup",
            "As cópias são cifradas com a senha do cofre. Prefira uma pasta em outro disco.\n\
             Com o backup automático ligado, o Keepo grava uma cópia por dia e outra ao fechar o cofre. \
             Desligado, só grava quando você mandar."
                .into(),
        ),
        Page::Security => (
            "Segurança",
            "Uma senha ganha aviso quando é curta, fraca, muito comum, repetida ou tem mais de 1 ano. \
             O aviso de 1 ano pode ser desligado em Preferências.\n\
             A conta é feita aqui, sem mandar nada para fora."
                .into(),
        ),
        Page::Trash => ("Lixeira", format!("{days}\nOs backups já gravados ainda podem ter esse registro.")),
        Page::Home | Page::All | Page::Kind(_) | Page::Preferences => return None,
    })
}

/// A phone shows it in the bar at the top, and the other platforms beside the actions of the page.
pub fn beside_actions(state: &State) -> bool {
    !layout::compact() && about(state).is_some()
}
