mod parse;

use std::collections::HashMap;
use std::fmt;

use super::crypto;
use super::model::{Content, Entry, Id, Item, Kind};

pub use parse::parse;

#[derive(Debug, PartialEq)]
pub enum Error {
    UnknownFormat,
    NotUtf8,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::UnknownFormat => {
                "Não reconheci este CSV. Exporte de novo pelo navegador ou gerenciador de senhas"
            }
            Error::NotUtf8 => "O arquivo não está em UTF-8. Exporte de novo sem abrir em planilha",
        })
    }
}

impl std::error::Error for Error {}

pub struct Draft {
    folder: String,
    entry: Entry,
    has_extras: bool,
}

pub struct Parsed {
    pub drafts: Vec<Draft>,
    pub invalid: usize,
}

/// Everything `Vault::apply` needs, plus the numbers to show before saving.
pub struct Plan {
    pub save: Vec<(Id, Item)>,
    pub new: usize,
    pub repeated: usize,
    pub invalid: usize,
    /// Entries whose custom fields or unreadable one-time codes went into the notes.
    pub extras: usize,
}

pub fn plan(parsed: Parsed, existing: &[(Id, Item)]) -> Result<Plan, crypto::Error> {
    let mut folders: HashMap<(String, Kind), Id> = existing
        .iter()
        .filter_map(|(id, item)| match item {
            Item::Folder { name, kind } => Some(((name.clone(), *kind), *id)),
            Item::Entry(_) => None,
        })
        .collect();
    let mut known: HashMap<String, Vec<Entry>> = HashMap::new();
    for (_, item) in existing {
        if let Item::Entry(entry) = item
            && entry.deleted.is_none()
        {
            known.entry(identity(entry)).or_default().push(entry.clone());
        }
    }

    let mut plan = Plan { save: Vec::new(), new: 0, repeated: 0, invalid: parsed.invalid, extras: 0 };
    for Draft { folder, mut entry, has_extras } in parsed.drafts {
        let twins = known.entry(identity(&entry)).or_default();
        if twins.iter().any(|twin| repeats(&entry, twin)) {
            plan.repeated += 1;
            continue;
        }
        if !folder.is_empty() {
            let kind = entry.content.kind();
            entry.folder = Some(match folders.get(&(folder.clone(), kind)) {
                Some(id) => *id,
                None => {
                    let id = crypto::random_bytes()?;
                    plan.save.push((id, Item::Folder { name: folder.clone(), kind }));
                    folders.insert((folder, kind), id);
                    id
                }
            });
        }
        twins.push(entry.clone());
        plan.save.push((crypto::random_bytes()?, Item::Entry(entry)));
        plan.new += 1;
        plan.extras += usize::from(has_extras);
    }
    Ok(plan)
}

fn identity(entry: &Entry) -> String {
    match &entry.content {
        Content::Password { username, site, .. } => format!("p\0{site}\0{username}"),
        _ => format!("n\0{}", entry.name),
    }
}

fn repeats(new: &Entry, old: &Entry) -> bool {
    match (&new.content, &old.content) {
        (
            Content::Password { password: a, notes, totp, .. },
            Content::Password { password: b, notes: old_notes, totp: old_totp, .. },
        ) => a == b && (notes.is_empty() || notes == old_notes) && (totp.is_empty() || totp == old_totp),
        (Content::Note { text: a }, Content::Note { text: b }) => a == b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::testing::{LIGHT, PASSWORD, TempDir};
    use crate::core::vault::Vault;

    const CHROME: &str = "name,url,username,password,note\n\
        Banco,https://banco.example/login,marina,\"a,b\"\"c\",\"linha 1\nlinha 2 ção\"\n\
        ,https://loja.example/x,ana,s2,\n\
        Vazio,https://vazio.example,,,\n\
        quebrada,só,três\n\
        Banco,https://banco.example/login,marina,\"a,b\"\"c\",\n";

    fn entries(plan: &Plan) -> Vec<&Entry> {
        plan.save.iter().filter_map(|(_, i)| if let Item::Entry(e) = i { Some(e) } else { None }).collect()
    }

    fn run(csv: &str) -> Plan {
        plan(parse(csv.as_bytes(), 7).unwrap(), &[]).unwrap()
    }

    fn login(entry: &Entry) -> (&str, &str, &str, &str) {
        match &entry.content {
            Content::Password { username, site, password, notes, .. } => (username, site, password, notes),
            _ => panic!("not a password"),
        }
    }

    #[test]
    fn chrome_quotes_newlines_repeats_and_broken_rows() {
        let plan = run(CHROME);
        assert_eq!((plan.new, plan.repeated, plan.invalid, plan.extras), (2, 1, 2, 0));
        let all = entries(&plan);
        assert_eq!(login(all[0]), ("marina", "https://banco.example/login", "a,b\"c", "linha 1\nlinha 2 ção"));
        assert_eq!((all[1].name.as_str(), all[1].created), ("loja.example", 7));
    }

    #[test]
    fn firefox_keeps_its_dates() {
        let plan = run("\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"\n\
            \"https://www.site.example\",\"u\",\"p\",,\"https://site.example\",\"{g}\",\"1500000000000\",\"1600000000000\",\"1550000000000\"\n");
        let entry = entries(&plan)[0];
        assert_eq!((entry.name.as_str(), entry.created, entry.updated), ("site.example", 1_500_000_000, 1_550_000_000));
    }

    #[test]
    fn one_time_codes_get_their_own_place_and_are_not_repeats() {
        let csv = |totp: &str| format!("Title,URL,Username,Password,Notes,OTPAuth\nA,https://a.example,u,p,,{totp}\n");
        let first = run(&csv(""));
        let coded = csv("otpauth://totp/x?secret=GEZDGNBV");
        let second = plan(parse(coded.as_bytes(), 9).unwrap(), &first.save).unwrap();
        assert_eq!((second.new, second.repeated, second.extras), (1, 0, 0));
        assert!(entries(&second)[0].content.totp().is_some());
        assert_eq!(login(entries(&second)[0]).3, "");
        assert_eq!(plan(parse(coded.as_bytes(), 9).unwrap(), &second.save).unwrap().repeated, 1);
    }

    #[test]
    fn safari_keeps_an_unreadable_code_in_the_notes() {
        let plan = run("\u{feff}Title,URL,Username,Password,Notes,OTPAuth\nA,https://a.example,u,p,oi,otpauth://totp/x\n");
        assert_eq!(plan.extras, 1);
        assert_eq!(login(entries(&plan)[0]).3, "oi\nTOTP: otpauth://totp/x");
    }

    #[test]
    fn bitwarden_logins_notes_and_folders() {
        let plan = run("folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
            Casa,,login,A,,pin: 1,0,https://a.example,u,p,\n\
            Casa,,login,B,,,0,https://b.example,u,p,\n\
            Casa,,note,Alarme,90218,,0,,,,\n\
            ,,card,Cartão,x,,0,,,,\n");
        assert_eq!((plan.new, plan.invalid, plan.extras), (3, 1, 1));
        let folders = plan.save.iter().filter(|(_, i)| matches!(i, Item::Folder { .. })).count();
        assert_eq!(folders, 2);
        let all = entries(&plan);
        assert!(all[0].folder == all[1].folder && all[0].folder.is_some() && all[2].folder != all[0].folder);
        assert!(matches!(&all[2].content, Content::Note { text } if text.as_str() == "90218"));
    }

    #[test]
    fn keepassxc_groups_lose_the_root() {
        let plan = run("\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\",\"Last Modified\",\"Created\"\n\
            \"Root/Trabalho\",\"A\",\"u\",\"p\",\"https://a.example\",\"\",\"\",\"0\",\"2024-01-02T03:04:05Z\",\"2023-01-02T03:04:05Z\"\n\
            \"Root\",\"B\",\"u\",\"p\",\"\",\"\",\"\",\"0\",\"\",\"\"\n");
        assert!(matches!(&plan.save[0].1, Item::Folder { name, .. } if name == "Trabalho"));
        assert_eq!(entries(&plan)[0].updated, 1_704_164_645);
        assert_eq!(entries(&plan)[1].folder, None);
    }

    #[test]
    fn rejects_unknown_files() {
        assert_eq!(parse(b"a,b\n1,2\n", 0).err(), Some(Error::UnknownFormat));
        assert_eq!(parse(b"", 0).err(), Some(Error::UnknownFormat));
        assert_eq!(parse(b"name,url,username,password\n\xe7,a,b,c\n", 0).err(), Some(Error::NotUtf8));
    }

    #[test]
    fn importing_twice_adds_nothing_and_a_new_password_is_kept_apart() {
        let dir = TempDir::new();
        let mut vault = Vault::create_with(&dir.vault(), PASSWORD, LIGHT).unwrap();
        vault.apply(&run(CHROME).save, &[]).unwrap();
        let again = plan(parse(CHROME.as_bytes(), 9).unwrap(), &vault.items().unwrap()).unwrap();
        assert_eq!((again.new, again.repeated), (0, 3));
        assert!(again.save.is_empty());
        let changed = CHROME.replace(",s2,", ",s3,");
        let changed = plan(parse(changed.as_bytes(), 9).unwrap(), &vault.items().unwrap()).unwrap();
        assert_eq!((changed.new, changed.repeated), (1, 2));
    }
}
