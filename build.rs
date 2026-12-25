//! Gives keepo.exe its icon: writes assets/logo/icon.ico as a .res file, which MSVC links as is.

use std::{env, fs, path::Path};

const ICON: &str = "assets/logo/icon.ico";
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    let is = |name: &str, value: &str| env::var(name).is_ok_and(|v| v == value);
    if !is("CARGO_CFG_TARGET_OS", "windows") || !is("CARGO_CFG_TARGET_ENV", "msvc") {
        return;
    }
    let ico = fs::read(ICON).expect("read the icon");
    let number = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;

    // Every .res file starts with an empty resource.
    let mut res = Vec::new();
    push(&mut res, 0, 0, &[]);
    // The group is the .ico's own index, with a resource id in place of each image's offset.
    let mut group = ico[..6].to_vec();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    for id in 1..=count {
        let entry = 6 + 16 * (usize::from(id) - 1);
        let (size, start) = (number(entry + 8), number(entry + 12));
        push(&mut res, RT_ICON, id, &ico[start..start + size]);
        group.extend_from_slice(&ico[entry..entry + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    push(&mut res, RT_GROUP_ICON, 1, &group);

    let path = Path::new(&env::var_os("OUT_DIR").unwrap()).join("icon.res");
    fs::write(&path, res).expect("write icon.res");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}

fn push(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    const HEADER_LEN: u32 = 32;
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(HEADER_LEN.to_le_bytes());
    // 0xFFFF: a number follows, not a name.
    for part in [0xFFFF, kind, 0xFFFF, id] {
        res.extend(part.to_le_bytes());
    }
    // Data version, memory flags, language, version and characteristics.
    res.extend([0; 16]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}
