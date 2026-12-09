use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::PathBuf;

use crate::i18n::Lang;
use crate::network::{dns_ipv4_problem, is_valid_ipv4};
use crate::theme::ThemeMode;
use crate::win_sys::generate_unique_hex;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_FILE_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), ".0");
pub const APP_COPYRIGHT: &str = "Copyright 2026 JoJiu All rights reserved.";
pub const APP_COPYRIGHT_UI: &str = "Copyright © 2026 JoJiu All rights reserved.";

pub const HANDOVER_TIMEOUT_SEC: f64 = 60.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NaturalPart {
    Num(u128),
    Str(String),
}

impl Ord for NaturalPart {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (NaturalPart::Num(a), NaturalPart::Num(b)) => a.cmp(b),
            (NaturalPart::Num(_), NaturalPart::Str(_)) => Ordering::Less,
            (NaturalPart::Str(_), NaturalPart::Num(_)) => Ordering::Greater,
            (NaturalPart::Str(a), NaturalPart::Str(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for NaturalPart {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn natural_sort_key(text: &str) -> Vec<NaturalPart> {
    let trimmed = text.trim();
    let mut parts = Vec::new();
    let mut cur_digits = String::new();
    let mut cur_text = String::new();

    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            if !cur_text.is_empty() {
                parts.push(NaturalPart::Str(cur_text.to_lowercase()));
                cur_text.clear();
            }
            cur_digits.push(ch);
        } else {
            if !cur_digits.is_empty() {
                let n = cur_digits.parse::<u128>().unwrap_or(u128::MAX);
                parts.push(NaturalPart::Num(n));
                cur_digits.clear();
            }
            cur_text.push(ch);
        }
    }
    if !cur_digits.is_empty() {
        let n = cur_digits.parse::<u128>().unwrap_or(u128::MAX);
        parts.push(NaturalPart::Num(n));
    }
    if !cur_text.is_empty() {
        parts.push(NaturalPart::Str(cur_text.to_lowercase()));
    }
    parts
}

#[derive(Debug, Clone)]
pub struct DnsEntry {
    pub id: String,
    pub name: String,
    pub primary: String,
    pub secondary: String,
    pub imported: bool,
}

pub fn preset_dns_list() -> Vec<DnsEntry> {
    vec![
        DnsEntry {
            id: "google".to_string(),
            name: "谷歌 DNS".to_string(),
            primary: "8.8.8.8".to_string(),
            secondary: "8.8.4.4".to_string(),
            imported: false,
        },
        DnsEntry {
            id: "ali".to_string(),
            name: "阿里 DNS".to_string(),
            primary: "223.5.5.5".to_string(),
            secondary: "223.6.6.6".to_string(),
            imported: false,
        },
        DnsEntry {
            id: "tencent".to_string(),
            name: "腾讯 DNS".to_string(),
            primary: "119.29.29.29".to_string(),
            secondary: "182.254.116.116".to_string(),
            imported: false,
        },
        DnsEntry {
            id: "baidu".to_string(),
            name: "百度 DNS".to_string(),
            primary: "180.76.76.76".to_string(),
            secondary: String::new(),
            imported: false,
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PingState {
    Idle,
    Testing,
    Fast,
    Mid,
    Slow,
    Fail,
}

#[derive(Debug, Clone)]
pub struct PingBadge {
    pub text: String,
    pub state: PingState,
}

impl Default for PingBadge {
    fn default() -> Self {
        Self {
            text: "主:- / 备:-".to_string(),
            state: PingState::Idle,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTag {
    Info,
    Ok,
    Warn,
    Err,
}

#[derive(Debug, Clone)]
pub struct LogRecord {
    pub timestamp: String,
    pub raw_message: String,
    pub tag: LogTag,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct NetworkInfo {
    pub connected: bool,
    pub degraded: bool,
    pub if_index: Option<u32>,
    pub interface_alias: String,
    pub media_type: String,
    pub adapter_display: String,
    pub dns_mode: String,
    pub primary_dns: String,
    pub secondary_dns: String,
    pub effective_dns: Vec<String>,
    pub ipv4: String,
    pub note: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PendingAction {
    pub action: String,
    pub choice: Option<String>,
    pub custom_raw: Option<String>,
}

// ==================== 零外部依赖轻量 RFC 8259 JSON 编解码器 ====================

#[derive(Debug, Clone)]
pub enum MiniJson {
    Null,
    Bool(bool),
    Str(String),
    Arr(Vec<MiniJson>),
    Obj(Vec<(String, MiniJson)>),
}

impl MiniJson {
    pub fn get_str(&self, key: &str) -> Option<&str> {
        let MiniJson::Obj(pairs) = self else {
            return None;
        };
        pairs.iter().find_map(|(k, v)| {
            if k == key {
                if let MiniJson::Str(s) = v {
                    return Some(s.as_str());
                }
            }
            None
        })
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        let MiniJson::Obj(pairs) = self else {
            return None;
        };
        pairs.iter().find_map(|(k, v)| {
            if k == key {
                if let MiniJson::Bool(b) = v {
                    return Some(*b);
                }
            }
            None
        })
    }
}

pub fn json_escape_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        let trimmed = src.trim_start_matches('\u{feff}');
        Self {
            bytes: trimmed.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn parse_value(&mut self) -> Option<MiniJson> {
        self.skip_ws();
        let b = *self.bytes.get(self.pos)?;
        match b {
            b'"' => self.parse_string().map(MiniJson::Str),
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b't' if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Some(MiniJson::Bool(true))
            }
            b'f' if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Some(MiniJson::Bool(false))
            }
            b'n' if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Some(MiniJson::Null)
            }
            b'-' | b'0'..=b'9' => self.parse_number_as_null_or_skip(),
            _ => None,
        }
    }

    fn parse_number_as_null_or_skip(&mut self) -> Option<MiniJson> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.pos += 1;
        }
        if self.pos > start {
            Some(MiniJson::Null)
        } else {
            None
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        if self.pos + 4 > self.bytes.len() {
            return None;
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).ok()?;
        let v = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(v)
    }

    fn parse_string(&mut self) -> Option<String> {
        if *self.bytes.get(self.pos)? != b'"' {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Some(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.bytes.get(self.pos)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let u1 = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&u1) {
                            if self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u") {
                                self.pos += 2;
                                let u2 = self.parse_hex4()?;
                                let cp = 0x10000
                                    + (((u1 as u32 - 0xD800) << 10) | (u2 as u32 - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                            }
                        } else if let Some(ch) = char::from_u32(u1 as u32) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
            } else {
                let start = self.pos;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                let chunk = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
                out.push_str(chunk);
            }
        }
        None
    }

    fn parse_array(&mut self) -> Option<MiniJson> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if *self.bytes.get(self.pos)? == b']' {
                self.pos += 1;
                return Some(MiniJson::Arr(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(MiniJson::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn parse_object(&mut self) -> Option<MiniJson> {
        self.pos += 1; // '{'
        let mut pairs = Vec::new();
        loop {
            self.skip_ws();
            if *self.bytes.get(self.pos)? == b'}' {
                self.pos += 1;
                return Some(MiniJson::Obj(pairs));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if *self.bytes.get(self.pos)? != b':' {
                return None;
            }
            self.pos += 1;
            let val = self.parse_value()?;
            pairs.push((key, val));
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(MiniJson::Obj(pairs));
                }
                _ => return None,
            }
        }
    }
}

pub fn parse_mini_json(src: &str) -> Option<MiniJson> {
    let mut parser = JsonParser::new(src);
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos == parser.bytes.len() {
        Some(val)
    } else {
        None
    }
}

impl PendingAction {
    pub fn to_json_string(&self) -> String {
        let mut out = String::with_capacity(96);
        out.push_str("{\"action\":");
        json_escape_str(&self.action, &mut out);
        if let Some(ref c) = self.choice {
            out.push_str(",\"choice\":");
            json_escape_str(c, &mut out);
        }
        if let Some(ref r) = self.custom_raw {
            out.push_str(",\"custom_raw\":");
            json_escape_str(r, &mut out);
        }
        out.push('}');
        out
    }

    pub fn from_json_str(text: &str) -> Option<Self> {
        let root = parse_mini_json(text)?;
        let action = root.get_str("action")?.to_string();
        let choice = root.get_str("choice").map(|s| s.to_string());
        let custom_raw = root.get_str("custom_raw").map(|s| s.to_string());
        Some(Self {
            action,
            choice,
            custom_raw,
        })
    }
}

pub fn app_config_dir() -> PathBuf {
    let base = env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .or_else(|| env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("DnsSwitcher")
}

pub fn prefs_file_path() -> PathBuf {
    app_config_dir().join("theme.json")
}

pub fn legacy_prefs_file_path() -> PathBuf {
    env::temp_dir().join("dns_switcher_theme_v2.json")
}

pub fn imported_dns_file_path() -> PathBuf {
    app_config_dir().join("imported_dns.json")
}

pub fn load_saved_theme_and_lang() -> (ThemeMode, Lang) {
    let mut theme_opt: Option<ThemeMode> = None;
    let mut lang_opt: Option<Lang> = None;

    for path in [prefs_file_path(), legacy_prefs_file_path()] {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Some(root) = parse_mini_json(&content) {
                if theme_opt.is_none() {
                    if let Some(t) = root.get_str("theme") {
                        if !t.trim().is_empty() {
                            theme_opt = Some(ThemeMode::from_code(t));
                        }
                    }
                }
                if lang_opt.is_none() {
                    if let Some(l) = root.get_str("lang") {
                        if !l.trim().is_empty() {
                            lang_opt = Some(Lang::from_code(l));
                        }
                    }
                }
            }
        }
    }

    (
        theme_opt.unwrap_or(ThemeMode::Dark),
        lang_opt.unwrap_or_else(Lang::detect_system),
    )
}

pub fn save_prefs(theme: ThemeMode, lang: Lang) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut out = String::with_capacity(64);
    out.push_str("{\"theme\":");
    json_escape_str(theme.code(), &mut out);
    out.push_str(",\"lang\":");
    json_escape_str(lang.code(), &mut out);
    out.push('}');
    let _ = fs::write(prefs_file_path(), out);
}

pub fn new_import_id() -> String {
    format!("imp_{}", generate_unique_hex(10))
}

pub fn load_imported_dns() -> Vec<DnsEntry> {
    let path = imported_dns_file_path();
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Some(MiniJson::Arr(raw_list)) = parse_mini_json(&content) else {
        return Vec::new();
    };

    let mut valid = Vec::with_capacity(raw_list.len());
    for item in raw_list {
        let pri = item.get_str("primary").unwrap_or("").trim().to_string();
        let mut sec = item.get_str("secondary").unwrap_or("").trim().to_string();
        let name_trimmed = item.get_str("name").unwrap_or("").trim().to_string();
        let raw_id = item.get_str("id").unwrap_or("").trim();
        let _ = item.get_bool("imported");

        if pri.is_empty() || !is_valid_ipv4(&pri) || dns_ipv4_problem(&pri).is_some() {
            continue;
        }
        if !sec.is_empty()
            && (!is_valid_ipv4(&sec) || dns_ipv4_problem(&sec).is_some() || sec == pri)
        {
            sec.clear();
        }
        let id = if raw_id.is_empty() {
            new_import_id()
        } else {
            raw_id.to_string()
        };
        let name = if name_trimmed.is_empty() {
            format!("DNS {pri}")
        } else {
            name_trimmed
        };
        valid.push(DnsEntry {
            id,
            name,
            primary: pri,
            secondary: sec,
            imported: true,
        });
    }

    sort_dns_entries(&mut valid);
    valid.shrink_to_fit();
    valid
}

pub fn save_imported_dns(entries: &[DnsEntry]) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut out = String::with_capacity(entries.len() * 96 + 4);
    out.push_str("[\n");
    for (idx, e) in entries.iter().enumerate() {
        if idx > 0 {
            out.push_str(",\n");
        }
        out.push_str("  {\"id\":");
        json_escape_str(&e.id, &mut out);
        out.push_str(",\"name\":");
        json_escape_str(&e.name, &mut out);
        out.push_str(",\"primary\":");
        json_escape_str(&e.primary, &mut out);
        out.push_str(",\"secondary\":");
        json_escape_str(&e.secondary, &mut out);
        out.push_str(",\"imported\":");
        out.push_str(if e.imported { "true" } else { "false" });
        out.push('}');
    }
    if !entries.is_empty() {
        out.push('\n');
    }
    out.push(']');
    let _ = fs::write(imported_dns_file_path(), out);
}

pub fn sort_dns_entries(entries: &mut [DnsEntry]) {
    entries.sort_by(|a, b| {
        natural_sort_key(&a.name)
            .cmp(&natural_sort_key(&b.name))
            .then_with(|| a.primary.cmp(&b.primary))
    });
}
