use std::fmt::Write as _;
use std::path::Path;

/// Builds in every PNG under `mods/builtin/hands`, `pets` and `items`, with each folder's
/// `all.txt`, as a list of (name, bytes) the app looks art up in.
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("mods").join("builtin");
    println!("cargo:rerun-if-changed=mods/builtin");
    let mut out = String::from("pub static BUILT_IN: &[(&str, &[u8])] = &[\n");
    for dir in ["hands", "pets", "items"] {
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else { continue };
        let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) || p.file_name().is_some_and(|n| n == "all.txt")).collect();
        files.sort();
        for p in files {
            let name = format!("{dir}/{}", p.file_name().unwrap().to_string_lossy().to_lowercase());
            let _ = writeln!(out, "    ({name:?}, include_bytes!({:?})),", p.display().to_string());
        }
    }
    out.push_str("];\n");
    let out_dir = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out_dir).join("art.rs"), out).unwrap();
    icon(Path::new(&out_dir));
}

/// Gives the program `assets/icon.ico` as its icon: a resource file the linker takes as is.
fn icon(out_dir: &Path) {
    let ico_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let Ok(ico) = std::fs::read(&ico_path) else { return };
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") || ico.len() < 6 {
        return;
    }
    let word = |i: usize| u16::from_le_bytes([ico[i], ico[i + 1]]);
    let dword = |i: usize| u32::from_le_bytes([ico[i], ico[i + 1], ico[i + 2], ico[i + 3]]);
    let count = word(4) as usize;
    let mut res = Vec::new();
    // A .res file starts with an empty entry.
    entry(&mut res, 0, 0, 0, &[]);
    let mut group = vec![0, 0, 1, 0];
    group.extend((count as u16).to_le_bytes());
    for n in 0..count {
        let e = 6 + 16 * n;
        let (size, offset) = (dword(e + 8) as usize, dword(e + 12) as usize);
        let Some(data) = ico.get(offset..offset + size) else { return };
        entry(&mut res, 3, n as u16 + 1, 0x1010, data);
        group.extend(&ico[e..e + 8]);
        group.extend((size as u32).to_le_bytes());
        group.extend((n as u16 + 1).to_le_bytes());
    }
    entry(&mut res, 14, 1, 0x1030, &group);
    let res_path = out_dir.join("icon.res");
    std::fs::write(&res_path, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

/// One resource of a .res file: numeric type and name, US English, padded to 4 bytes.
fn entry(res: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for v in [0xFFFF, kind, 0xFFFF, name] {
        res.extend(v.to_le_bytes());
    }
    res.extend(0u32.to_le_bytes());
    res.extend(flags.to_le_bytes());
    res.extend((if kind == 0 { 0u16 } else { 0x0409 }).to_le_bytes());
    res.extend(0u32.to_le_bytes());
    res.extend(0u32.to_le_bytes());
    res.extend(data);
    while res.len() % 4 != 0 {
        res.push(0);
    }
}
