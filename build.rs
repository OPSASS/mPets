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
    resources(Path::new(&out_dir));
}

/// Gives the program its icon from `assets/icon.ico` and its version and copyright details,
/// as a resource file the linker takes as is.
fn resources(out_dir: &Path) {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let mut res = Vec::new();
    // A .res file starts with an empty entry.
    entry(&mut res, 0, 0, 0, &[]);
    icon(&mut res);
    entry(&mut res, 16, 1, 0x0030, &version_info());
    let res_path = out_dir.join("app.res");
    std::fs::write(&res_path, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", res_path.display());
}

/// Adds the icons of `assets/icon.ico` and the group that lists them.
fn icon(res: &mut Vec<u8>) {
    let ico_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icon.ico");
    let Ok(ico) = std::fs::read(&ico_path) else { return };
    if ico.len() < 6 {
        return;
    }
    let word = |i: usize| u16::from_le_bytes([ico[i], ico[i + 1]]);
    let dword = |i: usize| u32::from_le_bytes([ico[i], ico[i + 1], ico[i + 2], ico[i + 3]]);
    let count = word(4) as usize;
    let mut images = Vec::new();
    let mut group = vec![0, 0, 1, 0];
    group.extend((count as u16).to_le_bytes());
    for n in 0..count {
        let e = 6 + 16 * n;
        let (size, offset) = (dword(e + 8) as usize, dword(e + 12) as usize);
        let Some(data) = ico.get(offset..offset + size) else { return };
        images.push(data);
        group.extend(&ico[e..e + 8]);
        group.extend((size as u32).to_le_bytes());
        group.extend((n as u16 + 1).to_le_bytes());
    }
    for (n, data) in images.into_iter().enumerate() {
        entry(res, 3, n as u16 + 1, 0x1010, data);
    }
    entry(res, 14, 1, 0x1030, &group);
}

/// The VS_VERSIONINFO block: the crate version, OPSASS as owner, Vietnamese in Unicode.
fn version_info() -> Vec<u8> {
    let part = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (major, minor, patch) = (part("CARGO_PKG_VERSION_MAJOR"), part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH"));
    let version = format!("{major}.{minor}.{patch}");
    let file_version = format!("{version}.0");
    let copyright = "Copyright (c) 2026 OPSASS. All rights reserved.";
    let mut fixed = Vec::new();
    // Signature, structure version, file and product versions, flags mask and flags,
    // VOS_NT_WINDOWS32, VFT_APP, no subtype and no date.
    for v in [0xFEEF04BD, 0x0001_0000, major << 16 | minor, patch << 16, major << 16 | minor, patch << 16, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0] {
        fixed.extend((v as u32).to_le_bytes());
    }
    let strings: Vec<Vec<u8>> = [
        ("CompanyName", "OPSASS"),
        ("FileDescription", "MPets"),
        ("FileVersion", file_version.as_str()),
        ("InternalName", "mpets"),
        ("LegalCopyright", copyright),
        ("OriginalFilename", "mpets.exe"),
        ("ProductName", "MPets"),
        ("ProductVersion", version.as_str()),
    ]
    .iter()
    .map(|(k, v)| {
        let text: Vec<u16> = v.encode_utf16().chain([0]).collect();
        let bytes: Vec<u8> = text.iter().flat_map(|c| c.to_le_bytes()).collect();
        block(k, text.len() as u16, 1, &bytes, &[])
    })
    .collect();
    // Language 0x042A (Vietnamese) with code page 1200 (UTF-16).
    let table = block("042A04B0", 0, 1, &[], &strings);
    let string_info = block("StringFileInfo", 0, 1, &[], &[table]);
    let translation: Vec<u8> = [0x042Au16, 1200].iter().flat_map(|v| v.to_le_bytes()).collect();
    let var = block("Translation", 4, 0, &translation, &[]);
    let var_info = block("VarFileInfo", 0, 1, &[], &[var]);
    block("VS_VERSION_INFO", fixed.len() as u16, 0, &fixed, &[string_info, var_info])
}

/// One node of a version resource: length, value length, type, key, value and children,
/// each part aligned to 4 bytes.
fn block(key: &str, value_len: u16, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0];
    b.extend(value_len.to_le_bytes());
    b.extend(kind.to_le_bytes());
    for c in key.encode_utf16().chain([0]) {
        b.extend(c.to_le_bytes());
    }
    let pad = |b: &mut Vec<u8>| {
        while b.len() % 4 != 0 {
            b.push(0);
        }
    };
    pad(&mut b);
    b.extend(value);
    for child in children {
        pad(&mut b);
        b.extend(child);
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    pad(&mut b);
    b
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
