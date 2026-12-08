#![forbid(unsafe_code)]
//! SigmaOS-flatpak-builder — flatpak manifest parser & validator.
//!
//! Parses flatpak-builder JSON manifests: app-id, runtime, sdk,
//! command, finish-args (sandbox permissions), modules with
//! buildsystem types, cleanup rules, and sdk extensions.

use std::path::Path;

/// Minimal JSON value (no external deps).
#[derive(Debug, Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(kv) = self {
            kv.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        if let Json::Arr(a) = self {
            Some(a)
        } else {
            None
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }
    /// String array helper.
    pub fn str_vec(&self) -> Vec<String> {
        self.as_arr()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Minimal JSON parser (objects, arrays, strings, numbers, bools, null).
pub fn parse_json(text: &str) -> Result<Json, String> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let v = parse_value(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(format!("trailing data at byte {pos}"));
    }
    Ok(v)
}

fn skip_ws(b: &[u8], p: &mut usize) {
    while *p < b.len() && matches!(b[*p], b' ' | b'\t' | b'\n' | b'\r') {
        *p += 1;
    }
}

fn parse_value(b: &[u8], p: &mut usize) -> Result<Json, String> {
    skip_ws(b, p);
    if *p >= b.len() {
        return Err("unexpected EOF".into());
    }
    match b[*p] {
        b'{' => parse_obj(b, p),
        b'[' => parse_arr(b, p),
        b'"' => parse_str(b, p).map(Json::Str),
        b't' => {
            expect(b, p, "true")?;
            Ok(Json::Bool(true))
        }
        b'f' => {
            expect(b, p, "false")?;
            Ok(Json::Bool(false))
        }
        b'n' => {
            expect(b, p, "null")?;
            Ok(Json::Null)
        }
        _ => parse_num(b, p),
    }
}

fn expect(b: &[u8], p: &mut usize, s: &str) -> Result<(), String> {
    if b[*p..].starts_with(s.as_bytes()) {
        *p += s.len();
        Ok(())
    } else {
        Err(format!("expected {s} at {}", *p))
    }
}

fn parse_obj(b: &[u8], p: &mut usize) -> Result<Json, String> {
    *p += 1; // {
    let mut kv = Vec::new();
    skip_ws(b, p);
    if *p < b.len() && b[*p] == b'}' {
        *p += 1;
        return Ok(Json::Obj(kv));
    }
    loop {
        skip_ws(b, p);
        let k = parse_str(b, p)?;
        skip_ws(b, p);
        if *p >= b.len() || b[*p] != b':' {
            return Err("expected :".into());
        }
        *p += 1;
        let v = parse_value(b, p)?;
        kv.push((k, v));
        skip_ws(b, p);
        match b.get(*p) {
            Some(b',') => *p += 1,
            Some(b'}') => {
                *p += 1;
                return Ok(Json::Obj(kv));
            }
            _ => return Err("expected , or }".into()),
        }
    }
}

fn parse_arr(b: &[u8], p: &mut usize) -> Result<Json, String> {
    *p += 1; // [
    let mut items = Vec::new();
    skip_ws(b, p);
    if *p < b.len() && b[*p] == b']' {
        *p += 1;
        return Ok(Json::Arr(items));
    }
    loop {
        items.push(parse_value(b, p)?);
        skip_ws(b, p);
        match b.get(*p) {
            Some(b',') => *p += 1,
            Some(b']') => {
                *p += 1;
                return Ok(Json::Arr(items));
            }
            _ => return Err("expected , or ]".into()),
        }
    }
}

fn parse_str(b: &[u8], p: &mut usize) -> Result<String, String> {
    if *p >= b.len() || b[*p] != b'"' {
        return Err("expected string".into());
    }
    *p += 1;
    let mut out = String::new();
    while *p < b.len() {
        match b[*p] {
            b'"' => {
                *p += 1;
                return Ok(out);
            }
            b'\\' => {
                *p += 1;
                if *p >= b.len() {
                    break;
                }
                match b[*p] {
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'u' => {
                        // \uXXXX (basic)
                        if *p + 4 < b.len() {
                            let hex = std::str::from_utf8(&b[*p + 1..*p + 5]).unwrap_or("");
                            if let Ok(cp) = u32::from_str_radix(hex, 16) {
                                if let Some(c) = char::from_u32(cp) {
                                    out.push(c);
                                }
                            }
                            *p += 4;
                        }
                    }
                    c => out.push(c as char),
                }
                *p += 1;
            }
            c => {
                out.push(c as char);
                *p += 1;
            }
        }
    }
    Err("unterminated string".into())
}

fn parse_num(b: &[u8], p: &mut usize) -> Result<Json, String> {
    let start = *p;
    while *p < b.len() && matches!(b[*p], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
        *p += 1;
    }
    let s = std::str::from_utf8(&b[start..*p]).map_err(|_| "bad number")?;
    s.parse::<f64>().map(Json::Num).map_err(|e| e.to_string())
}

/// Flatpak manifest model.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub app_id: String,
    pub runtime: String,
    pub runtime_version: String,
    pub sdk: String,
    pub command: String,
    pub finish_args: Vec<String>,
    pub modules: Vec<Module>,
    pub cleanup: Vec<String>,
    pub sdk_extensions: Vec<String>,
    pub rename_desktop_file: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Module {
    pub name: String,
    pub buildsystem: String,
    pub builddir: Option<String>,
    pub sources: Vec<Json>,
    pub buildsystem_requires: Vec<String>,
}

/// Parse manifest JSON → Manifest.
pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let j = parse_json(text)?;
    let app_id = j
        .get("app-id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let runtime = j
        .get("runtime")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let runtime_version = j
        .get("runtime-version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let sdk = j
        .get("sdk")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let command = j
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let finish_args = j
        .get("finish-args")
        .map(|v| v.str_vec())
        .unwrap_or_default();
    let cleanup = j.get("cleanup").map(|v| v.str_vec()).unwrap_or_default();
    let sdk_extensions = j
        .get("sdk-extensions")
        .map(|v| v.str_vec())
        .unwrap_or_default();
    let rename_desktop_file = j
        .get("rename-desktop-file")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let mut modules = Vec::new();
    if let Some(Json::Arr(ms)) = j.get("modules") {
        for m in ms {
            modules.push(Module {
                name: m
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                buildsystem: m
                    .get("buildsystem")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                builddir: m
                    .get("builddir")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                sources: m
                    .get("sources")
                    .and_then(|v| v.as_arr())
                    .map(|a| a.to_vec())
                    .unwrap_or_default(),
                buildsystem_requires: m
                    .get("buildsystem-requires")
                    .map(|v| v.str_vec())
                    .unwrap_or_default(),
            });
        }
    }
    Ok(Manifest {
        app_id,
        runtime,
        runtime_version,
        sdk,
        command,
        finish_args,
        modules,
        cleanup,
        sdk_extensions,
        rename_desktop_file,
    })
}

/// Validate manifest: required fields, app-id format, finish-args sanity.
pub fn validate(m: &Manifest) -> Vec<String> {
    let mut out = Vec::new();
    if m.app_id.is_empty() {
        out.push("missing app-id".into());
    } else if !m.app_id.contains('.') {
        out.push(format!("app-id '{}' lacks domain prefix", m.app_id));
    }
    if m.runtime.is_empty() {
        out.push("missing runtime".into());
    }
    if m.sdk.is_empty() {
        out.push("missing sdk".into());
    }
    if m.command.is_empty() {
        out.push("missing command".into());
    }
    if m.modules.is_empty() {
        out.push("no modules defined".into());
    }
    // risky finish-args
    for a in &m.finish_args {
        if a.contains("--filesystem=host") || a.contains("--filesystem=/") {
            out.push(format!("risky finish-arg: {a}"));
        }
        if a.contains("--socket=session-bus") && m.app_id.contains("org.freedesktop.") {
            // fine for portals
        }
    }
    out
}

/// Read manifest file.
pub fn load(path: &Path) -> Result<Manifest, String> {
    let t = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse_manifest(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip() {
        let t = r#"{"app-id":"org.test.App","runtime":"org.gnome.Platform","modules":[{"name":"foo","buildsystem":"simple"}],"finish-args":["--socket=x11"]}"#;
        let j = parse_json(t).unwrap();
        assert_eq!(j.get("app-id").unwrap().as_str().unwrap(), "org.test.App");
        let m = parse_manifest(t).unwrap();
        assert_eq!(m.app_id, "org.test.App");
        assert_eq!(m.modules.len(), 1);
        assert_eq!(m.finish_args, vec!["--socket=x11"]);
    }

    #[test]
    fn json_nested() {
        let t = r#"{"a":{"b":[1,2,{"c":"x"}]},"d":null,"e":true}"#;
        let j = parse_json(t).unwrap();
        assert!(j.get("a").unwrap().get("b").is_some());
    }

    #[test]
    fn validate_minimal() {
        let m = Manifest {
            app_id: "badid".into(),
            runtime: String::new(),
            runtime_version: String::new(),
            sdk: String::new(),
            command: String::new(),
            finish_args: vec![],
            modules: vec![],
            cleanup: vec![],
            sdk_extensions: vec![],
            rename_desktop_file: None,
        };
        let v = validate(&m);
        assert!(v.iter().any(|x| x.contains("domain prefix")));
        assert!(v.iter().any(|x| x.contains("missing runtime")));
    }
}
