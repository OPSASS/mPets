use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use image::RgbaImage;

use crate::mods::art::{built_in_file, ATLAS, ATLAS_LAYOUT};
use crate::mods::atlas::SETS;
use crate::mods::{self, Base};

const PAGE: &str = include_str!("../assets/editor.html");
/// Biggest upload accepted: a whole `all.png`.
const MAX_BODY: usize = 48 << 20;
/// What can be made in the editor: its `mod.txt` section and the folder of its picture.
const KINDS: [(&str, &str); 3] = [("character", "characters"), ("gesture", "gestures"), ("item", "shop")];

/// What the editor page asks of the app.
pub enum Msg {
    /// The user's art was saved: read the mods again, then put to use what was made, by its
    /// key (`my-art/<id>`): the pet becomes a new character, new furniture goes on the desktop.
    Apply(Option<String>),
}

/// The art editor, served to the user's browser from this machine only while the app runs.
pub struct Server {
    pub url: String,
    rx: Receiver<Msg>,
}

impl Server {
    /// Starts serving on a free local port. Every API call must carry the random token of
    /// the page's address, so other web pages cannot reach it.
    pub fn start(hwnd: usize) -> std::io::Result<Server> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let mut raw = [0u8; 16];
        crate::lan::random(&mut raw);
        let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let (tx, rx) = mpsc::channel();
        let key = token.clone();
        std::thread::spawn(move || {
            let mut templates = HashMap::new();
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
                let _ = handle(stream, &key, &tx, hwnd, &mut templates);
            }
        });
        Ok(Server { url: format!("http://127.0.0.1:{port}/?t={token}"), rx })
    }

    pub fn take(&self) -> Vec<Msg> {
        self.rx.try_iter().collect()
    }
}

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    token: Option<String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut r = BufReader::new(stream);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let (mut len, mut token) = (0usize, None);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => len = v.trim().parse().ok()?,
                "x-token" => token = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }
    if len > MAX_BODY {
        return None;
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    let query = q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), decode(v))).collect();
    Some(Request { method, path: path.to_string(), query, token, body })
}

/// A query value as the page's `encodeURIComponent` wrote it.
fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => match b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(x) => {
                    out.push(x);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A string as a JSON literal.
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A name typed in the page, safe for one line of `mod.txt`.
fn one_line(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control() && !matches!(c, '[' | ']' | '#' | ';')).take(max).collect::<String>().trim().to_string()
}

type Sections = Vec<(String, Vec<(String, String)>)>;

fn field<'a>(pairs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// The "my art" mod's `mod.txt`: its own lines first, then what was made in the editor.
fn read_own() -> Sections {
    mods::sections(&std::fs::read_to_string(mods::own_mod_dir().join("mod.txt")).unwrap_or_default())
}

fn write_own(secs: &Sections) -> std::io::Result<()> {
    let mut out = String::from("# Ảnh vẽ và đồ tạo trong menu Mod > Chỉnh ảnh mod.\n");
    for (i, (name, pairs)) in secs.iter().enumerate() {
        if i > 0 {
            out.push_str(&format!("\n[{name}]\n"));
        }
        for (k, v) in pairs {
            out.push_str(&format!("{k} = {v}\n"));
        }
    }
    std::fs::write(mods::own_mod_dir().join("mod.txt"), out)
}

/// The section of what was made with id `id`, and the path of its picture.
fn made(secs: &Sections, id: &str) -> Option<(usize, std::path::PathBuf)> {
    let i = secs.iter().skip(1).position(|(kind, p)| KINDS.iter().any(|(k, _)| k == kind) && field(p, "id") == Some(id))? + 1;
    let (kind, pairs) = &secs[i];
    let file = field(pairs, if kind == "character" { "sheet" } else { "image" })?;
    // Only pictures in the editor's own folders, never a path leaving the mod.
    let ok = KINDS.iter().any(|(_, dir)| file.strip_prefix(dir).and_then(|f| f.strip_prefix('/')).is_some_and(|f| !f.contains(['/', '\\']) && !f.contains("..")));
    ok.then(|| (i, mods::own_mod_dir().join(file)))
}

fn png_bytes(img: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(png)
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body)
}

/// Where the user's own art goes: the folders of the "my art" mod.
fn own_dir(set: &str) -> std::path::PathBuf {
    mods::own_mod_dir().join(set)
}

fn ok_json(stream: &mut TcpStream, body: &str) -> std::io::Result<()> {
    respond(stream, "200 OK", "application/json; charset=utf-8", body.as_bytes())
}

fn bad(stream: &mut TcpStream, why: &str) -> std::io::Result<()> {
    respond(stream, "400 Bad Request", "text/plain; charset=utf-8", why.as_bytes())
}

fn done(stream: &mut TcpStream, r: std::io::Result<()>) -> std::io::Result<()> {
    match r {
        Ok(()) => respond(stream, "200 OK", "text/plain", b"ok"),
        Err(e) => respond(stream, "500 Internal Server Error", "text/plain; charset=utf-8", e.to_string().as_bytes()),
    }
}

fn handle(mut stream: TcpStream, token: &str, tx: &Sender<Msg>, hwnd: usize, templates: &mut HashMap<String, (Vec<u8>, String)>) -> std::io::Result<()> {
    let Some(req) = read_request(&mut stream) else {
        return respond(&mut stream, "400 Bad Request", "text/plain", b"bad request");
    };
    if req.method == "GET" && req.path == "/" {
        return respond(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes());
    }
    if req.token.as_deref() != Some(token) {
        return respond(&mut stream, "403 Forbidden", "text/plain", b"forbidden");
    }
    let q = |k: &str| req.query.get(k).map(String::as_str);
    let set = q("set").filter(|s| SETS.iter().any(|(id, _)| id == s));
    let template = |templates: &mut HashMap<String, (Vec<u8>, String)>, set: &str| -> Option<(Vec<u8>, String)> {
        if !templates.contains_key(set) {
            let (img, txt) = crate::mods::atlas::template(set)?;
            templates.insert(set.to_string(), (png_bytes(&img)?, txt));
        }
        templates.get(set).cloned()
    };
    let current = q("from") != Some("template");
    // The atlas the app uses now: the user's own, else the one packed into the program.
    let in_use = |part: &str| -> Option<Vec<u8>> {
        let set = set?;
        std::fs::read(own_dir(set).join(part)).ok().or_else(|| built_in_file(&format!("{set}/{part}")).map(<[u8]>::to_vec))
    };
    match (req.method.as_str(), req.path.as_str(), set) {
        ("GET", "/api/sets", _) => {
            let list: Vec<String> =
                SETS.iter().map(|(id, name)| format!("{{\"id\":\"{id}\",\"name\":{},\"saved\":{}}}", json(name), own_dir(id).join(ATLAS).is_file())).collect();
            ok_json(&mut stream, &format!("[{}]", list.join(",")))
        }
        ("GET", "/api/png", Some(set)) => {
            let png = if current { in_use(ATLAS).filter(|_| in_use(ATLAS_LAYOUT).is_some()) } else { None }.or_else(|| template(templates, set).map(|t| t.0));
            match png {
                Some(png) => respond(&mut stream, "200 OK", "image/png", &png),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"none"),
            }
        }
        ("GET", "/api/txt", Some(set)) => {
            let txt = if current { in_use(ATLAS_LAYOUT).filter(|_| in_use(ATLAS).is_some()).and_then(|b| String::from_utf8(b).ok()) } else { None }
                .or_else(|| template(templates, set).map(|t| t.1));
            match txt {
                Some(t) => respond(&mut stream, "200 OK", "text/plain; charset=utf-8", t.as_bytes()),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"none"),
            }
        }
        ("POST", "/api/save", Some(set)) => {
            let dir = own_dir(set);
            let saved = match q("part") {
                Some("png") if image::load_from_memory(&req.body).is_ok() => std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(ATLAS), &req.body)),
                Some("txt") if std::str::from_utf8(&req.body).is_ok() => std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(ATLAS_LAYOUT), &req.body)),
                _ => return bad(&mut stream, "bad part"),
            };
            done(&mut stream, saved)
        }
        ("GET", "/api/made", _) => {
            let secs = read_own();
            let list: Vec<String> = secs
                .iter()
                .skip(1)
                .filter(|(kind, _)| KINDS.iter().any(|(k, _)| k == kind))
                .filter_map(|(kind, p)| {
                    let id = field(p, "id")?;
                    made(&secs, id)?;
                    let extra = |k: &str| field(p, k).map(|v| format!(",{}:{}", json(k), json(v))).unwrap_or_default();
                    Some(format!("{{\"kind\":{},\"id\":{},\"name\":{}{}{}{}}}", json(kind), json(id), json(field(p, "name").unwrap_or(id)), extra("base"), extra("say"), extra("price")))
                })
                .collect();
            ok_json(&mut stream, &format!("[{}]", list.join(",")))
        }
        ("GET", "/api/made/png", _) => match q("id").and_then(|id| made(&read_own(), id)).and_then(|(_, path)| std::fs::read(path).ok()) {
            Some(png) => respond(&mut stream, "200 OK", "image/png", &png),
            None => respond(&mut stream, "404 Not Found", "text/plain", b"none"),
        },
        ("POST", "/api/made/new", _) => {
            let Some(&(kind, folder)) = KINDS.iter().find(|(k, _)| Some(*k) == q("kind")) else { return bad(&mut stream, "bad kind") };
            let name = one_line(q("name").unwrap_or(""), 40);
            if name.is_empty() {
                return bad(&mut stream, "Cần đặt tên");
            }
            let base = q("base").and_then(mods::base_of).unwrap_or(Base::Animal(crate::voxel::Species::Cat));
            let mut secs = read_own();
            let taken = |id: &str| secs.iter().any(|(_, p)| field(p, "id") == Some(id));
            let id = (1..).map(|n| format!("{kind}{n}")).find(|id| !taken(id)).unwrap_or_default();
            let file = format!("{folder}/{id}.png");
            let img = match kind {
                "character" => base.labeled_template(),
                "gesture" => crate::mods::atlas::gesture_template(),
                _ => RgbaImage::new(48, 48),
            };
            let path = mods::own_mod_dir().join(&file);
            if let Err(e) = std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| img.save(&path).map_err(std::io::Error::other)) {
                return done(&mut stream, Err(e));
            }
            let mut pairs = vec![("id".to_string(), id.clone()), ("name".to_string(), name)];
            match kind {
                "character" => pairs.extend([("base".to_string(), base.file()), ("sheet".to_string(), file)]),
                "gesture" => {
                    pairs.push(("image".to_string(), file));
                    let say = one_line(q("say").unwrap_or(""), 60);
                    if !say.is_empty() {
                        pairs.push(("say".to_string(), say));
                    }
                }
                _ => pairs.extend([("image".to_string(), file), ("price".to_string(), q("price").and_then(|p| p.parse::<u32>().ok()).unwrap_or(10).min(9999).to_string())]),
            }
            secs.push((kind.to_string(), pairs));
            match write_own(&secs) {
                Ok(()) => ok_json(&mut stream, &format!("{{\"id\":{}}}", json(&id))),
                Err(e) => done(&mut stream, Err(e)),
            }
        }
        ("POST", "/api/made/save", _) => {
            let Some((_, path)) = q("id").and_then(|id| made(&read_own(), id)) else { return bad(&mut stream, "no such id") };
            if image::load_from_memory(&req.body).is_err() {
                return bad(&mut stream, "not a picture");
            }
            done(&mut stream, std::fs::create_dir_all(path.parent().unwrap_or(&path)).and_then(|_| std::fs::write(&path, &req.body)))
        }
        ("POST", "/api/made/delete", _) => {
            let mut secs = read_own();
            let Some((i, path)) = q("id").and_then(|id| made(&secs, id)) else { return bad(&mut stream, "no such id") };
            secs.remove(i);
            let _ = std::fs::remove_file(path);
            done(&mut stream, write_own(&secs))
        }
        ("POST", "/api/apply", _) => {
            let used = q("use").filter(|id| made(&read_own(), id).is_some()).map(|id| format!("{}/{id}", mods::OWN_MOD));
            let _ = tx.send(Msg::Apply(used));
            crate::win::post_wake(hwnd);
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(url: &str, method: &str, path: &str, token: Option<&str>, body: &[u8]) -> (String, Vec<u8>) {
        let addr = url.trim_start_matches("http://").split('/').next().unwrap();
        let mut s = TcpStream::connect(addr).unwrap();
        let tok = token.map(|t| format!("X-Token: {t}\r\n")).unwrap_or_default();
        write!(s, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{tok}Content-Length: {}\r\n\r\n", body.len()).unwrap();
        s.write_all(body).unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        let split = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&out[..split]).into_owned(), out[split + 4..].to_vec())
    }

    #[test]
    fn the_page_is_served_and_the_api_needs_the_token() {
        let srv = Server::start(0).unwrap();
        let token = srv.url.split("t=").nth(1).unwrap().to_string();
        let (head, page) = call(&srv.url, "GET", "/", None, b"");
        assert!(head.starts_with("HTTP/1.1 200") && String::from_utf8_lossy(&page).contains("<html"));
        let (head, _) = call(&srv.url, "GET", "/api/sets", None, b"");
        assert!(head.starts_with("HTTP/1.1 403"));
        let (head, _) = call(&srv.url, "GET", "/api/sets", Some("wrong"), b"");
        assert!(head.starts_with("HTTP/1.1 403"));
        let (head, body) = call(&srv.url, "GET", "/api/sets", Some(&token), b"");
        assert!(head.starts_with("HTTP/1.1 200") && String::from_utf8_lossy(&body).contains("\"items\""), "{head}");
        let (head, png) = call(&srv.url, "GET", "/api/png?set=items&from=template", Some(&token), b"");
        assert!(head.starts_with("HTTP/1.1 200") && image::load_from_memory(&png).is_ok());
        let (_, txt) = call(&srv.url, "GET", "/api/txt?set=items&from=template", Some(&token), b"");
        assert!(String::from_utf8_lossy(&txt).contains("bowl_full.png"));
        let (head, _) = call(&srv.url, "GET", "/api/png?set=../../x", Some(&token), b"");
        assert!(head.starts_with("HTTP/1.1 404"));
        let (head, _) = call(&srv.url, "POST", "/api/save?set=items&part=png", Some(&token), b"not a png");
        assert!(head.starts_with("HTTP/1.1 400"));
    }

    /// The page's copy of the sheet rows (labels and key numbers), as `character::SHEET_ROWS`.
    #[test]
    fn the_page_knows_the_sheet_rows() {
        use crate::character::{LABEL_CELLS, SHEET_COLS, SHEET_ROWS};
        let rows: Vec<String> = SHEET_ROWS
            .iter()
            .map(|(label, ks)| format!("[\"{label}\", [{}]]", ks.iter().map(|&k| (k as u8).to_string()).collect::<Vec<_>>().join(", ")))
            .collect();
        let line = format!("const SHEET_ROWS = [{}], SHEET_COLS = {SHEET_COLS}, LABEL_CELLS = {LABEL_CELLS};", rows.join(", "));
        assert!(PAGE.contains(&line), "editor.html should have:\n{line}");
    }
}
