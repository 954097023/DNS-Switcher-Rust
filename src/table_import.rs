//! 超轻量纯 Rust 解析 Excel (.xlsx) 与 CSV (.csv) DNS 表格文件
//!
//! 零重型第三方库依赖（仅复用 `miniz_oxide` 解压 DEFLATE 流 + Win32 原生 CP936 解码 GBK）：
//! - `.xlsx`：直接解析 ZIP 中央目录提取 `xl/sharedStrings.xml` 与第一个工作表 XML
//! - `.csv`：完整遵循 RFC 4180 引号转义规范，自动识别 UTF-8 / UTF-8-BOM / GBK 编码
//! - 自动识别中英文表头（名称 / 主 DNS / 备 DNS）或无表头三列格式，严格校验 IPv4 并自然排序

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::models::natural_sort_key;
use crate::network::{dns_ipv4_problem, is_valid_ipv4};
use crate::win_sys::decode_ansi_or_gbk;

#[derive(Debug, Clone)]
pub struct ImportedDnsRow {
    pub name: String,
    pub primary: String,
    pub secondary: String,
}

// ==================== 轻量 ZIP 中央目录读取器（专为 .xlsx 设计） ====================

struct ZipEntryMeta {
    name: String,
    method: u16,
    comp_size: usize,
    local_hdr_off: usize,
}

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let s = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let s = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn parse_zip_directory(buf: &[u8]) -> Result<Vec<ZipEntryMeta>, String> {
    if buf.len() < 22 {
        return Err("文件不是有效的 .xlsx 工作簿（文件过小）。".to_string());
    }
    let min_eocd = buf.len().saturating_sub(22 + 65535);
    let mut eocd_off = None;
    let mut i = buf.len() - 22;
    loop {
        if read_u32_le(buf, i) == Some(0x0605_4B50) {
            if let Some(cmt_len) = read_u16_le(buf, i + 20) {
                if i + 22 + (cmt_len as usize) <= buf.len() {
                    eocd_off = Some(i);
                    break;
                }
            }
        }
        if i <= min_eocd {
            break;
        }
        i -= 1;
    }

    let eocd = eocd_off.ok_or_else(|| {
        "文件不是有效的 .xlsx 工作簿（可能已损坏或实为旧版 .xls）。".to_string()
    })?;
    let total_entries = read_u16_le(buf, eocd + 10).unwrap_or(0) as usize;
    let cd_offset = read_u32_le(buf, eocd + 16).unwrap_or(0) as usize;

    let mut entries = Vec::with_capacity(total_entries.min(256));
    let mut pos = cd_offset;
    for _ in 0..total_entries {
        if read_u32_le(buf, pos) != Some(0x0201_4B50) {
            break;
        }
        let method = read_u16_le(buf, pos + 10).unwrap_or(0);
        let comp_size = read_u32_le(buf, pos + 20).unwrap_or(0) as usize;
        let name_len = read_u16_le(buf, pos + 28).unwrap_or(0) as usize;
        let extra_len = read_u16_le(buf, pos + 30).unwrap_or(0) as usize;
        let cmt_len = read_u16_le(buf, pos + 32).unwrap_or(0) as usize;
        let local_hdr_off = read_u32_le(buf, pos + 42).unwrap_or(0) as usize;

        let Some(name_bytes) = buf.get(pos + 46..pos + 46 + name_len) else {
            break;
        };
        let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
        entries.push(ZipEntryMeta {
            name,
            method,
            comp_size,
            local_hdr_off,
        });
        pos += 46 + name_len + extra_len + cmt_len;
    }

    if entries.is_empty() {
        return Err("文件不是有效的 .xlsx 工作簿（压缩目录为空）。".to_string());
    }
    Ok(entries)
}

fn extract_zip_entry_string(buf: &[u8], entry: &ZipEntryMeta) -> Result<String, String> {
    let lh = entry.local_hdr_off;
    if read_u32_le(buf, lh) != Some(0x0403_4B50) {
        return Err("读取 Excel 内部组件失败（本地头损坏）。".to_string());
    }
    let l_name_len = read_u16_le(buf, lh + 26).unwrap_or(0) as usize;
    let l_extra_len = read_u16_le(buf, lh + 28).unwrap_or(0) as usize;
    let data_start = lh + 30 + l_name_len + l_extra_len;
    let data_end = data_start.saturating_add(entry.comp_size);
    let comp_slice = buf
        .get(data_start..data_end)
        .ok_or_else(|| "读取 Excel 内部数据越界。".to_string())?;

    let raw_bytes = match entry.method {
        0 => comp_slice.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec(comp_slice)
            .map_err(|_| "解压 Excel 工作表 XML 数据失败。".to_string())?,
        m => return Err(format!("不支持的 .xlsx 压缩算法（method={m}）。")),
    };

    String::from_utf8(raw_bytes)
        .map(|s| s.trim_start_matches('\u{feff}').to_string())
        .map_err(|e| format!("读取 Excel XML 文本失败：{e}"))
}

// ==================== 轻量 OOXML 扫描解析器 ====================

fn unescape_xml(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => {
                    ent[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
            } else {
                out.push('&');
                out.push_str(ent);
                out.push(';');
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn local_tag_name(raw_tag: &str) -> &str {
    let name_end = raw_tag
        .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
        .unwrap_or(raw_tag.len());
    let full = &raw_tag[..name_end];
    full.rsplit_once(':').map(|(_, local)| local).unwrap_or(full)
}

fn extract_xml_attr<'a>(tag_header: &'a str, attr_name: &str) -> Option<&'a str> {
    let bytes = tag_header.as_bytes();
    let mut i = tag_header
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(tag_header.len());

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'/' {
            break;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let raw_key = &tag_header[k_start..i];
        let local_key = raw_key.rsplit_once(':').map(|(_, k)| k).unwrap_or(raw_key);

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            i += 1;
            let v_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let val = &tag_header[v_start..i];
            if i < bytes.len() {
                i += 1;
            }
            if local_key == attr_name {
                return Some(val);
            }
        } else {
            let v_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' {
                i += 1;
            }
            let val = &tag_header[v_start..i];
            if local_key == attr_name {
                return Some(val);
            }
        }
    }
    None
}

enum XmlToken<'a> {
    Start {
        name: &'a str,
        attrs: &'a str,
        self_closing: bool,
    },
    End {
        name: &'a str,
    },
    Text(&'a str),
}

struct XmlScanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> XmlScanner<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn next_token(&mut self) -> Option<XmlToken<'a>> {
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() {
            let rem = &self.src[self.pos..];
            if rem.starts_with("<!--") {
                if let Some(end) = rem[4..].find("-->") {
                    self.pos += 4 + end + 3;
                    continue;
                }
                self.pos = bytes.len();
                return None;
            }
            if rem.starts_with("<![CDATA[") {
                if let Some(end) = rem[9..].find("]]>") {
                    let txt = &rem[9..9 + end];
                    self.pos += 9 + end + 3;
                    return Some(XmlToken::Text(txt));
                }
                self.pos = bytes.len();
                return None;
            }
            if rem.starts_with("<?") {
                if let Some(end) = rem[2..].find("?>") {
                    self.pos += 2 + end + 2;
                    continue;
                }
                self.pos = bytes.len();
                return None;
            }
            if rem.starts_with("<!") {
                if let Some(end) = rem[2..].find('>') {
                    self.pos += 2 + end + 1;
                    continue;
                }
                self.pos = bytes.len();
                return None;
            }
            if bytes[self.pos] == b'<' {
                let close_rel = rem[1..].find('>')?;
                let inner = &rem[1..1 + close_rel];
                self.pos += 1 + close_rel + 1;
                let trimmed = inner.trim();
                if let Some(rest_end) = trimmed.strip_prefix('/') {
                    return Some(XmlToken::End {
                        name: local_tag_name(rest_end.trim()),
                    });
                }
                let self_closing = trimmed.ends_with('/');
                let clean = if self_closing {
                    trimmed[..trimmed.len() - 1].trim_end()
                } else {
                    trimmed
                };
                return Some(XmlToken::Start {
                    name: local_tag_name(clean),
                    attrs: clean,
                    self_closing,
                });
            } else {
                let next_lt = rem.find('<').unwrap_or(rem.len());
                let txt = &rem[..next_lt];
                self.pos += next_lt;
                if !txt.is_empty() {
                    return Some(XmlToken::Text(txt));
                }
            }
        }
        None
    }
}

fn parse_shared_strings_xml(xml: &str) -> Vec<String> {
    let mut list = Vec::new();
    let mut scan = XmlScanner::new(xml);
    let mut in_si = false;
    let mut in_t = false;
    let mut rph_depth = 0usize;
    let mut cur_si = String::new();

    while let Some(tok) = scan.next_token() {
        match tok {
            XmlToken::Start {
                name, self_closing, ..
            } => {
                if name == "si" {
                    cur_si.clear();
                    in_si = !self_closing;
                    if self_closing {
                        list.push(String::new());
                    }
                } else if in_si && name == "rPh" && !self_closing {
                    rph_depth += 1;
                } else if in_si && rph_depth == 0 && name == "t" && !self_closing {
                    in_t = true;
                }
            }
            XmlToken::End { name } => {
                if name == "t" {
                    in_t = false;
                } else if name == "rPh" {
                    rph_depth = rph_depth.saturating_sub(1);
                } else if name == "si" && in_si {
                    list.push(std::mem::take(&mut cur_si));
                    in_si = false;
                    in_t = false;
                    rph_depth = 0;
                }
            }
            XmlToken::Text(raw) => {
                if in_si && in_t && rph_depth == 0 {
                    cur_si.push_str(&unescape_xml(raw));
                }
            }
        }
    }
    list
}

/// 将 Excel 单元格坐标（如 "A2", "AB5"）转换为 0 起始列索引
fn col_letters_to_index(cell_ref: &str) -> Option<usize> {
    let letters_len = cell_ref
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    if letters_len == 0 {
        return None;
    }
    let mut idx = 0usize;
    for &b in &cell_ref.as_bytes()[..letters_len] {
        let upper = b.to_ascii_uppercase() as usize;
        idx = idx * 26 + (upper - (b'A' as usize) + 1);
    }
    idx.checked_sub(1)
}

fn read_xlsx_rows(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let buf = fs::read(path).map_err(|e| format!("读取文件失败：{e}"))?;
    let entries = parse_zip_directory(&buf)?;

    // 1. 解析共享字符串表 xl/sharedStrings.xml
    let mut shared_strings: Vec<String> = Vec::new();
    if let Some(ss_entry) = entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("xl/sharedStrings.xml"))
    {
        let ss_xml = extract_zip_entry_string(&buf, ss_entry)?;
        if !ss_xml.is_empty() {
            shared_strings = parse_shared_strings_xml(&ss_xml);
        }
    }

    // 2. 定位第一个工作表
    let sheet_entry = entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case("xl/worksheets/sheet1.xml"))
        .or_else(|| {
            entries
                .iter()
                .filter(|e| {
                    let low = e.name.to_ascii_lowercase();
                    low.starts_with("xl/worksheets/sheet") && low.ends_with(".xml")
                })
                .min_by(|a, b| a.name.cmp(&b.name))
        })
        .ok_or_else(|| "未在 Excel 文件中找到工作表".to_string())?;

    let sheet_xml = extract_zip_entry_string(&buf, sheet_entry)?;

    let mut rows = Vec::new();
    let mut scan = XmlScanner::new(&sheet_xml);

    let mut in_row = false;
    let mut row_map: HashMap<usize, String> = HashMap::new();
    let mut max_col: Option<usize> = None;
    let mut seq_col = 0usize;

    let mut in_c = false;
    let mut cur_col_idx = 0usize;
    let mut cur_c_type = String::new();
    let mut in_v = false;
    let mut in_t = false;
    let mut cur_v_buf = String::new();
    let mut cur_t_buf = String::new();

    while let Some(tok) = scan.next_token() {
        match tok {
            XmlToken::Start {
                name,
                attrs,
                self_closing,
            } => {
                if name == "row" {
                    row_map.clear();
                    max_col = None;
                    seq_col = 0;
                    in_row = !self_closing;
                } else if in_row && name == "c" {
                    let cell_ref = extract_xml_attr(attrs, "r").unwrap_or("");
                    cur_col_idx = col_letters_to_index(cell_ref).unwrap_or(seq_col);
                    seq_col = cur_col_idx + 1;
                    cur_c_type.clear();
                    if let Some(ct) = extract_xml_attr(attrs, "t") {
                        cur_c_type.push_str(ct);
                    }
                    cur_v_buf.clear();
                    cur_t_buf.clear();
                    in_v = false;
                    in_t = false;

                    if self_closing {
                        row_map.insert(cur_col_idx, String::new());
                        max_col = Some(max_col.map_or(cur_col_idx, |m| m.max(cur_col_idx)));
                    } else {
                        in_c = true;
                    }
                } else if in_c && name == "v" && !self_closing {
                    in_v = true;
                } else if in_c && name == "t" && !self_closing {
                    in_t = true;
                }
            }
            XmlToken::End { name } => {
                if name == "v" {
                    in_v = false;
                } else if name == "t" {
                    in_t = false;
                } else if name == "c" && in_c {
                    let val = if cur_c_type == "inlineStr" {
                        cur_t_buf.trim().to_string()
                    } else {
                        let trimmed = cur_v_buf.trim();
                        if cur_c_type == "s" {
                            if let Ok(ss_idx) = trimmed.parse::<usize>() {
                                shared_strings
                                    .get(ss_idx)
                                    .map(|s| s.trim().to_string())
                                    .unwrap_or_else(|| trimmed.to_string())
                            } else {
                                trimmed.to_string()
                            }
                        } else if !trimmed.is_empty() {
                            trimmed.to_string()
                        } else {
                            cur_t_buf.trim().to_string()
                        }
                    };
                    row_map.insert(cur_col_idx, val);
                    max_col = Some(max_col.map_or(cur_col_idx, |m| m.max(cur_col_idx)));
                    in_c = false;
                    in_v = false;
                    in_t = false;
                } else if name == "row" && in_row {
                    if let Some(mc) = max_col {
                        let row_vals: Vec<String> = (0..=mc)
                            .map(|i| row_map.remove(&i).unwrap_or_default())
                            .collect();
                        if row_vals.iter().any(|c| !c.is_empty()) {
                            rows.push(row_vals);
                        }
                    }
                    in_row = false;
                }
            }
            XmlToken::Text(raw) => {
                if in_c && in_v {
                    cur_v_buf.push_str(&unescape_xml(raw));
                } else if in_c && in_t {
                    cur_t_buf.push_str(&unescape_xml(raw));
                }
            }
        }
    }

    Ok(rows)
}

// ==================== 零外部依赖 RFC 4180 CSV 解析器 ====================

fn parse_csv_text(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cur_field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur_field.push(ch);
            }
        } else {
            match ch {
                '"' if cur_field.trim().is_empty() => {
                    cur_field.clear();
                    in_quotes = true;
                }
                ',' => {
                    cur_row.push(cur_field.trim().to_string());
                    cur_field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    cur_row.push(cur_field.trim().to_string());
                    cur_field.clear();
                    if cur_row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut cur_row));
                    } else {
                        cur_row.clear();
                    }
                }
                '\n' => {
                    cur_row.push(cur_field.trim().to_string());
                    cur_field.clear();
                    if cur_row.iter().any(|c| !c.is_empty()) {
                        rows.push(std::mem::take(&mut cur_row));
                    } else {
                        cur_row.clear();
                    }
                }
                _ => cur_field.push(ch),
            }
        }
    }

    if !cur_field.is_empty() || !cur_row.is_empty() {
        cur_row.push(cur_field.trim().to_string());
        if cur_row.iter().any(|c| !c.is_empty()) {
            rows.push(cur_row);
        }
    }

    rows
}

fn read_csv_rows(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let raw = fs::read(path).map_err(|e| format!("读取文件失败：{e}"))?;
    let text = decode_ansi_or_gbk(&raw);
    Ok(parse_csv_text(&text))
}

/// 解析 Excel (.xlsx) 或 CSV (.csv) DNS 列表文件，返回 `(导入行列表, 跳过无效行数)`
pub fn parse_dns_table_file(path: &Path) -> Result<(Vec<ImportedDnsRow>, usize), String> {
    let ext_raw = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_default();

    let rows = match ext_raw.as_str() {
        ".xlsx" => read_xlsx_rows(path)?,
        ".csv" => read_csv_rows(path)?,
        ".xls" => {
            return Err(
                "暂不支持旧版 .xls 二进制格式，请在 Excel 中另存为 .xlsx 或 .csv 后再导入。"
                    .to_string(),
            );
        }
        _ => {
            return Err(format!(
                "不支持的文件格式：{ext_raw}（请选择 .xlsx 或 .csv 文件）"
            ));
        }
    };

    if rows.is_empty() {
        return Err("表格内容为空，未找到可导入的 DNS 记录。".to_string());
    }

    let mut name_col = 0usize;
    let mut pri_col = 1usize;
    let mut sec_col = 2usize;
    let mut start_idx = 0usize;

    let first_row = &rows[0];
    let first_lower: Vec<String> = first_row.iter().map(|c| c.to_lowercase()).collect();

    let mut is_header = false;
    if first_row.len() >= 2 && !is_valid_ipv4(&first_row[1]) {
        let header_hints = ["名称", "name", "dns", "主", "备", "primary", "secondary", "ip"];
        if first_lower
            .iter()
            .any(|cell| header_hints.iter().any(|h| cell.contains(h)))
        {
            is_header = true;
        }
    }

    if is_header {
        start_idx = 1;
        let mut found_name: Option<usize> = None;
        let mut found_pri: Option<usize> = None;
        let mut found_sec: Option<usize> = None;

        for (i, h) in first_lower.iter().enumerate() {
            if found_name.is_none()
                && ["名称", "name", "备注", "标题", "服务"]
                    .iter()
                    .any(|k| h.contains(k))
            {
                found_name = Some(i);
            } else if found_pri.is_none()
                && ["主", "primary", "首选", "dns1"]
                    .iter()
                    .any(|k| h.contains(k))
            {
                found_pri = Some(i);
            } else if found_sec.is_none()
                && ["备", "secondary", "备用", "次选", "dns2"]
                    .iter()
                    .any(|k| h.contains(k))
            {
                found_sec = Some(i);
            }
        }
        if let Some(i) = found_name {
            name_col = i;
        }
        if let Some(i) = found_pri {
            pri_col = i;
        }
        if let Some(i) = found_sec {
            sec_col = i;
        }
    }

    let mut entries = Vec::new();
    let mut skipped = 0usize;

    for row in &rows[start_idx..] {
        let cell = |idx: usize| -> String {
            row.get(idx).map(|s| s.trim().to_string()).unwrap_or_default()
        };

        let mut name = cell(name_col);
        let primary = cell(pri_col);
        let mut secondary = cell(sec_col);

        if name.is_empty() && primary.is_empty() && secondary.is_empty() {
            continue;
        }
        if primary.is_empty() || !is_valid_ipv4(&primary) || dns_ipv4_problem(&primary).is_some() {
            skipped += 1;
            continue;
        }
        if !secondary.is_empty()
            && (!is_valid_ipv4(&secondary)
                || dns_ipv4_problem(&secondary).is_some()
                || secondary == primary)
        {
            secondary.clear();
        }
        if name.is_empty() {
            name = format!("DNS {primary}");
        }

        entries.push(ImportedDnsRow {
            name,
            primary,
            secondary,
        });
    }

    if entries.is_empty() {
        return Err(
            "未在表格中识别到有效的 IPv4 DNS 记录，请确认列格式为：名称 | 主 DNS (IPv4) | 备 DNS (IPv4)。"
                .to_string(),
        );
    }

    entries.sort_by(|a, b| {
        natural_sort_key(&a.name)
            .cmp(&natural_sort_key(&b.name))
            .then_with(|| a.primary.cmp(&b.primary))
    });

    Ok((entries, skipped))
}
