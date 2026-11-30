//! Files the agent sends to the chat: fetched from the gateway and saved in the person's Downloads folder.
//!
//! The gateway serves them as JSON with the bytes in base64 (`GET /api/documents/download`), only from the
//! agent's own folder. The name it gives is never trusted as a path: it is cleaned, and a file that already exists
//! is never overwritten (`name (2).ext`).
use crate::settings::api::Conn;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Largest answer read from the gateway: the 25 MB it serves, in base64, with some margin.
const MAX_RESPONSE_BYTES: u64 = 40 * 1024 * 1024;

/// A file name that cannot name another place: no directories, no characters Windows refuses, no control
/// characters, not hidden, at most 120 characters.
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_control() || ":*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let clean = clean.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if clean.is_empty() {
        "archivo".to_owned()
    } else {
        clean.to_owned()
    }
}

/// The Downloads folder: `XDG_DOWNLOAD_DIR` of `user-dirs.dirs` when there is one (it follows the language),
/// else `Downloads` or `Descargas` under the home folder if it exists, else the home folder.
pub fn resolve_downloads(home: &Path, user_dirs: Option<&str>) -> PathBuf {
    let expand = |raw: &str| {
        let value = raw.trim().trim_matches('"');
        match value.strip_prefix("$HOME") {
            Some(rest) => home.join(rest.trim_start_matches('/')),
            None => PathBuf::from(value),
        }
    };
    if let Some(text) = user_dirs {
        for line in text.lines() {
            if let Some(value) = line.trim().strip_prefix("XDG_DOWNLOAD_DIR=") {
                let path = expand(value);
                if path.is_absolute() {
                    return path;
                }
            }
        }
    }
    ["Downloads", "Descargas"]
        .iter()
        .map(|name| home.join(name))
        .find(|path| path.is_dir())
        .unwrap_or_else(|| home.to_path_buf())
}

pub fn downloads_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    let user_dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).ok();
    resolve_downloads(&home, user_dirs.as_deref())
}

/// Create `name` in `dir` without overwriting anything: `name`, then `name (2).ext`, `name (3).ext`…
pub fn create_unique(dir: &Path, name: &str) -> std::io::Result<(PathBuf, std::fs::File)> {
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    for attempt in 1..=1000 {
        let candidate = if attempt == 1 {
            name.to_owned()
        } else {
            format!("{stem} ({attempt}){extension}")
        };
        let path = dir.join(candidate);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(std::io::Error::other("demasiados archivos con ese nombre"))
}

/// Largest document that can be attached: it travels as base64 inside one websocket frame.
pub const MAX_ATTACHMENT_BYTES: u64 = 10 * 1024 * 1024;

/// A file chosen to go with the next message, already read and encoded.
#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub mime: String,
    pub size: usize,
    pub base64: std::sync::Arc<str>,
}

/// The type a file is sent with, from its extension.
pub fn mime_of(name: &str) -> &'static str {
    match name
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase()
        .as_str()
    {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "csv" => "text/csv",
        "txt" | "md" => "text/plain",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Read a file the person chose, refusing what cannot be sent.
pub fn read_attachment(path: &Path) -> Result<Attachment, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or("ese no es un archivo")?;
    let metadata = std::fs::metadata(path).map_err(|_| format!("No pude abrir «{name}»."))?;
    if !metadata.is_file() {
        return Err(format!("«{name}» no es un archivo."));
    }
    if metadata.len() == 0 {
        return Err(format!("«{name}» está vacío."));
    }
    if metadata.len() > MAX_ATTACHMENT_BYTES {
        return Err(format!(
            "«{name}» pesa más de {} MB; adjunta uno más liviano.",
            MAX_ATTACHMENT_BYTES / 1_048_576
        ));
    }
    let bytes = std::fs::read(path).map_err(|_| format!("No pude leer «{name}»."))?;
    Ok(Attachment {
        mime: mime_of(&name).to_owned(),
        size: bytes.len(),
        base64: STANDARD.encode(&bytes).into(),
        name,
    })
}

/// The dialogs this system offers for choosing a file, in order of preference.
fn picker_commands() -> Vec<(&'static str, Vec<String>)> {
    #[cfg(target_os = "macos")]
    {
        vec![(
            "osascript",
            vec![
                "-e".into(),
                "POSIX path of (choose file with prompt \"Adjuntar un archivo\")".into(),
            ],
        )]
    }
    #[cfg(target_os = "windows")]
    {
        vec![(
            "powershell",
            vec![
                "-NoProfile".into(),
                "-Command".into(),
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Adjuntar un archivo'; if ($d.ShowDialog() -eq 'OK') { $d.FileName }".into(),
            ],
        )]
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        vec![
            (
                "zenity",
                vec![
                    "--file-selection".into(),
                    "--title=Adjuntar un archivo".into(),
                ],
            ),
            ("kdialog", vec!["--getopenfilename".into(), ".".into()]),
            (
                "yad",
                vec!["--file".into(), "--title=Adjuntar un archivo".into()],
            ),
        ]
    }
}

/// The path a dialog printed, if it printed one (cancelling prints nothing).
pub fn parse_picked(stdout: &str) -> Option<PathBuf> {
    let line = stdout.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(PathBuf::from(line))
}

/// Ask the person for a file with the system's own dialog. `Ok(None)` is a cancel. Blocks until the dialog closes:
/// call it from a thread.
pub fn pick() -> Result<Option<PathBuf>, String> {
    for (program, args) in picker_commands() {
        match std::process::Command::new(program).args(&args).output() {
            Ok(output) => return Ok(parse_picked(&String::from_utf8_lossy(&output.stdout))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("no se pudo abrir el selector de archivos".into()),
        }
    }
    Err("No hay un selector de archivos instalado (por ejemplo zenity o kdialog).".into())
}

/// Fetch a file of the agent's folder from the gateway: its name and bytes.
pub fn fetch(conn: &Conn, path: &str) -> Result<(String, Vec<u8>), String> {
    let url = format!(
        "{}/api/documents/download?path={}",
        conn.base,
        crate::chat::urlenc(path)
    );
    let mut request = ureq::get(&url);
    if let Some(token) = &conn.token {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    let response = match request.call() {
        Ok(response) => response,
        Err(ureq::Error::Status(401, _)) => return Err("Inicia sesión de nuevo".into()),
        Err(ureq::Error::Status(_, response)) => {
            let text = response.into_string().unwrap_or_default();
            let reason = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .and_then(|v| v["error"].as_str().map(str::to_owned));
            return Err(reason.unwrap_or_else(|| "el gateway no entregó el archivo".into()));
        }
        Err(error) => return Err(format!("sin conexión con el gateway ({error})")),
    };
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES)
        .read_to_end(&mut body)
        .map_err(|_| "no se pudo leer la respuesta del gateway".to_owned())?;
    let value: serde_json::Value = serde_json::from_slice(&body)
        .map_err(|_| "respuesta del gateway ilegible o demasiado grande".to_owned())?;
    let data = value["data"]
        .as_str()
        .ok_or("el gateway no envió el archivo")?;
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| "el archivo llegó dañado".to_owned())?;
    Ok((
        safe_name(value["filename"].as_str().unwrap_or("archivo")),
        bytes,
    ))
}

/// Download a file and save it in Downloads. Returns where it was saved.
pub fn save(conn: &Conn, path: &str) -> Result<PathBuf, String> {
    let (name, bytes) = fetch(conn, path)?;
    let dir = downloads_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|_| "no se pudo abrir la carpeta de descargas".to_owned())?;
    let (saved, mut file) =
        create_unique(&dir, &name).map_err(|_| "no se pudo guardar el archivo".to_owned())?;
    file.write_all(&bytes)
        .map_err(|_| "no se pudo escribir el archivo".to_owned())?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh empty directory under the system temp folder, removed on drop.
    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir()
                .join(format!("rune-files-{tag}-{}-{nanos}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn names_cannot_name_another_place() {
        assert_eq!(
            safe_name("informe_corregido.docx"),
            "informe_corregido.docx"
        );
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name("C:\\Users\\a\\carta.docx"), "carta.docx");
        assert_eq!(safe_name("a:b*c?.xlsx"), "a_b_c_.xlsx");
        assert_eq!(safe_name(".bashrc"), "bashrc");
        assert_eq!(safe_name("..."), "archivo");
        assert_eq!(safe_name(""), "archivo");
        assert_eq!(safe_name(&"a".repeat(300)).chars().count(), 120);
        assert_eq!(
            safe_name("Presentación — Q3.pptx"),
            "Presentación — Q3.pptx"
        );
    }

    #[test]
    fn downloads_follow_the_users_folders_then_the_usual_names_then_home() {
        let home = TempDir::new("home");
        let h = home.path();
        let dirs = "XDG_DESKTOP_DIR=\"$HOME/Escritorio\"\nXDG_DOWNLOAD_DIR=\"$HOME/Descargas\"\n";
        assert_eq!(resolve_downloads(h, Some(dirs)), h.join("Descargas"));
        assert_eq!(
            resolve_downloads(h, Some("XDG_DOWNLOAD_DIR=\"/mnt/datos/bajados\"")),
            PathBuf::from("/mnt/datos/bajados")
        );
        // A relative or missing entry is ignored.
        assert_eq!(
            resolve_downloads(h, Some("XDG_DOWNLOAD_DIR=\"relativa\"")),
            h.to_path_buf()
        );
        std::fs::create_dir(h.join("Downloads")).unwrap();
        assert_eq!(resolve_downloads(h, None), h.join("Downloads"));
    }

    /// A one-shot HTTP server: answers the next request with `status` and `body`, and hands back the request line and
    /// headers it received.
    fn serve_once(status: &str, body: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let status = status.to_owned();
        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut seen = Vec::new();
            let mut chunk = [0u8; 1024];
            while !seen.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = socket.read(&mut chunk).unwrap();
                if n == 0 {
                    break;
                }
                seen.extend_from_slice(&chunk[..n]);
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).unwrap();
            String::from_utf8_lossy(&seen).into_owned()
        });
        (base, handle)
    }

    #[test]
    fn a_file_is_fetched_with_the_token_and_its_name_is_cleaned() {
        let body = serde_json::json!({"filename":"../../informe corregido.docx","data":STANDARD.encode(b"contenido-corregido")}).to_string();
        let (base, server) = serve_once("200 OK", body);
        let conn = Conn {
            base,
            token: Some("TOKEN-SECRETO".into()),
        };
        let (name, bytes) = fetch(&conn, "adjuntos/2026-11-20/a b.docx").unwrap();
        assert_eq!(
            (name.as_str(), bytes.as_slice()),
            ("informe corregido.docx", &b"contenido-corregido"[..])
        );
        let request = server.join().unwrap();
        assert!(
            request.starts_with(
                "GET /api/documents/download?path=adjuntos%2F2026-11-20%2Fa%20b.docx "
            ),
            "{request}"
        );
        assert!(
            request
                .to_lowercase()
                .contains("authorization: bearer token-secreto"),
            "{request}"
        );
    }

    #[test]
    fn the_gateways_reason_is_shown_when_it_refuses() {
        let (base, server) = serve_once(
            "404 Not Found",
            "{\"error\":\"ese archivo no existe en tu carpeta\"}".into(),
        );
        let error = fetch(&Conn { base, token: None }, "nada.docx").unwrap_err();
        assert_eq!(error, "ese archivo no existe en tu carpeta");
        server.join().unwrap();
        let (base, server) = serve_once("200 OK", "{\"data\":\"@@@no-es-base64@@@\"}".into());
        assert!(
            fetch(&Conn { base, token: None }, "a.docx")
                .unwrap_err()
                .contains("dañado")
        );
        server.join().unwrap();
        // Nobody listening: said plainly, not a panic.
        assert!(
            fetch(
                &Conn {
                    base: "http://127.0.0.1:1".into(),
                    token: None
                },
                "a.docx"
            )
            .unwrap_err()
            .contains("sin conexión")
        );
    }

    #[test]
    fn an_attachment_is_read_encoded_and_refused_when_it_cannot_be_sent() {
        let dir = TempDir::new("attach");
        let word = dir.path().join("Informe Q3.docx");
        std::fs::write(&word, b"PK-word").unwrap();
        let attachment = read_attachment(&word).unwrap();
        assert_eq!(attachment.name, "Informe Q3.docx");
        assert_eq!(attachment.size, 7);
        assert!(attachment.mime.contains("wordprocessingml"));
        assert_eq!(STANDARD.decode(&*attachment.base64).unwrap(), b"PK-word");

        std::fs::write(dir.path().join("vacio.pdf"), b"").unwrap();
        assert!(
            read_attachment(&dir.path().join("vacio.pdf"))
                .unwrap_err()
                .contains("vacío")
        );
        assert!(
            read_attachment(dir.path())
                .unwrap_err()
                .contains("no es un archivo")
        );
        assert!(
            read_attachment(&dir.path().join("no-existe.pdf"))
                .unwrap_err()
                .contains("No pude abrir")
        );
        let big = std::fs::File::create(dir.path().join("grande.xlsx")).unwrap();
        big.set_len(MAX_ATTACHMENT_BYTES + 1).unwrap();
        assert!(
            read_attachment(&dir.path().join("grande.xlsx"))
                .unwrap_err()
                .contains("pesa más de 10 MB")
        );
    }

    #[test]
    fn the_dialogs_answer_is_a_path_or_nothing_when_cancelled() {
        assert_eq!(
            parse_picked("/home/yo/Descargas/ventas.xlsx\n"),
            Some(PathBuf::from("/home/yo/Descargas/ventas.xlsx"))
        );
        assert_eq!(
            parse_picked("\n\n  /tmp/a.pdf  \n"),
            Some(PathBuf::from("/tmp/a.pdf"))
        );
        assert_eq!(parse_picked(""), None);
        assert_eq!(parse_picked("  \n"), None);
        assert!(!picker_commands().is_empty());
    }

    #[test]
    fn a_file_that_exists_is_never_overwritten() {
        let dir = TempDir::new("unique");
        let (first, mut file) = create_unique(dir.path(), "informe.docx").unwrap();
        file.write_all(b"uno").unwrap();
        let (second, _) = create_unique(dir.path(), "informe.docx").unwrap();
        let (third, _) = create_unique(dir.path(), "informe.docx").unwrap();
        assert!(first.ends_with("informe.docx"));
        assert!(second.ends_with("informe (2).docx"), "{second:?}");
        assert!(third.ends_with("informe (3).docx"), "{third:?}");
        assert_eq!(std::fs::read(&first).unwrap(), b"uno");
        let (no_extension, _) = create_unique(dir.path(), "LEEME").unwrap();
        let (again, _) = create_unique(dir.path(), "LEEME").unwrap();
        assert!(
            no_extension.ends_with("LEEME") && again.ends_with("LEEME (2)"),
            "{again:?}"
        );
    }
}
