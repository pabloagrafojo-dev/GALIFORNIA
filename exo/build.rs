//! Puts GALIFORNIA's icon (`ui/galifornia.ico`: the AI mark of the menus) into GALIFORNIA.exe,
//! with no crate.
//!
//! - Microsoft's linker (`-msvc`): the icon file becomes a compiled resource
//!   file (`.res`), which that linker takes as it is.
//! - The GNU one (`-gnu`, MinGW's `ld`, the toolchain of this PC): it takes
//!   resources only inside an object file, as a `.rsrc` section. That object
//!   is `ui/galifornia-icono.o`, made once from the same `.res` with
//!   `windres -J res -O coff`, and linked here as it is.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=ui/galifornia.ico");
    println!("cargo:rerun-if-changed=ui/galifornia-icono.o");
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" {
        return;
    }
    if env == "gnu" {
        let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
        let object = dir.join("ui").join("galifornia-icono.o");
        if object.is_file() {
            println!("cargo:rustc-link-arg-bins={}", object.display());
        } else {
            println!("cargo:warning=no encuentro ui/galifornia-icono.o: GALIFORNIA.exe sin icono");
        }
        return;
    }
    if env != "msvc" {
        return;
    }
    let Ok(ico) = std::fs::read("ui/galifornia.ico") else {
        println!("cargo:warning=no encuentro ui/galifornia.ico: GALIFORNIA.exe sin icono");
        return;
    };
    let Some(res) = icon_res(&ico) else {
        println!("cargo:warning=ui/galifornia.ico no es un icono que entienda: GALIFORNIA.exe sin icono");
        return;
    };
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("galifornia.res");
    std::fs::write(&out, res).expect("writing galifornia.res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// The `.res` of an `.ico`: an image resource (`RT_ICON`) per image, and the
/// group (`RT_GROUP_ICON`, number 1) that names them, which is the program's icon.
fn icon_res(ico: &[u8]) -> Option<Vec<u8>> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(ico.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(ico.get(at..at + 4)?.try_into().ok()?));
    if u16_at(0)? != 0 || u16_at(2)? != 1 {
        return None;
    }
    let count = usize::from(u16_at(4)?);
    let mut res = Vec::new();
    // Every .res begins with an empty entry.
    entry(&mut res, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(count as u16).to_le_bytes());
    for i in 0..count {
        let at = 6 + 16 * i;
        let dir = ico.get(at..at + 16)?;
        let (size, offset) = (u32_at(at + 8)? as usize, u32_at(at + 12)? as usize);
        let image = ico.get(offset..offset.checked_add(size)?)?;
        let id = (i + 1) as u16;
        entry(&mut res, 3, id, image);
        // Width, height, colours, reserved, planes, bits, bytes: as in the
        // file; then the image's resource number instead of its offset.
        group.extend_from_slice(&dir[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    entry(&mut res, 14, 1, &group);
    Some(res)
}

/// One resource with a numbered type and name, its data padded to four bytes.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    let flags: u16 = match kind {
        0 => 0,
        14 => 0x1030,
        _ => 0x1010,
    };
    let language: u16 = if kind == 0 { 0 } else { 0x0409 };
    res.extend_from_slice(&(data.len() as u32).to_le_bytes());
    res.extend_from_slice(&32u32.to_le_bytes());
    for word in [0xFFFF, kind, 0xFFFF, name] {
        res.extend_from_slice(&u16::to_le_bytes(word));
    }
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&language.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes());
    res.extend_from_slice(data);
    while !res.len().is_multiple_of(4) {
        res.push(0);
    }
}
