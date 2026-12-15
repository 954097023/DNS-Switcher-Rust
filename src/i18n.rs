//! 玖九 DNS 切换工具 —— 编译期 zlib 压缩 + 按需单语言加载四语种翻译引擎
//!
//! - 简体中文（`Lang::ZhCn`）零解压、零堆内存直返；
//! - 其他语种按需解压单列词典，精确匹配走 `HashMap` O(1) 查找，切换回简体中文或切换语种时释放旧缓存；
//! - 词典真源位于 `src/i18n_entries.rs`，由 `build.rs` 编译期压缩为 `i18n_dict.zz` 嵌入。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::win_sys::detect_system_locale;

static I18N_DICT_ZZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/i18n_dict.zz"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl Default for Lang {
    fn default() -> Self {
        Self::ZhCn
    }
}

pub const LANGUAGES: &[(Lang, &str)] = &[
    (Lang::ZhCn, "简体中文"),
    (Lang::ZhTw, "繁體中文"),
    (Lang::En, "English"),
    (Lang::Ja, "日本語"),
];

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::ZhTw => "zh-TW",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Lang::ZhCn => "简体中文",
            Lang::ZhTw => "繁體中文",
            Lang::En => "English",
            Lang::Ja => "日本語",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "zh-CN" => Lang::ZhCn,
            "zh-TW" => Lang::ZhTw,
            "en" => Lang::En,
            "ja" => Lang::Ja,
            _ => Lang::ZhCn,
        }
    }

    pub fn detect_system() -> Self {
        let name = detect_system_locale().to_lowercase();
        if name.starts_with("ja") {
            Lang::Ja
        } else if name.starts_with("en") {
            Lang::En
        } else if name.starts_with("zh")
            && (name.contains("tw")
                || name.contains("hk")
                || name.contains("mo")
                || name.contains("traditional")
                || name.contains("hant"))
        {
            Lang::ZhTw
        } else {
            Lang::ZhCn
        }
    }
}

struct LangDict {
    lang: Lang,
    exact: HashMap<String, String>,
    templates: Vec<(String, String)>,
}

static ACTIVE_DICT: OnceLock<Mutex<Option<LangDict>>> = OnceLock::new();

fn read_str_from_slice<'a>(buf: &'a [u8], pos: &mut usize) -> Option<&'a str> {
    if *pos + 2 > buf.len() {
        return None;
    }
    let len = u16::from_le_bytes([buf[*pos], buf[*pos + 1]]) as usize;
    *pos += 2;
    if *pos + len > buf.len() {
        return None;
    }
    let s = std::str::from_utf8(&buf[*pos..*pos + len]).ok()?;
    *pos += len;
    Some(s)
}

fn load_lang_dict(lang: Lang) -> LangDict {
    let mut exact = HashMap::new();
    let mut templates = Vec::new();
    let Ok(raw) = miniz_oxide::inflate::decompress_to_vec_zlib(I18N_DICT_ZZ) else {
        return LangDict {
            lang,
            exact,
            templates,
        };
    };
    if raw.len() < 2 {
        return LangDict {
            lang,
            exact,
            templates,
        };
    }
    let count = u16::from_le_bytes([raw[0], raw[1]]) as usize;
    exact.reserve(count);
    let mut pos = 2usize;
    for _ in 0..count {
        let (Some(k), Some(tw), Some(en), Some(ja)) = (
            read_str_from_slice(&raw, &mut pos),
            read_str_from_slice(&raw, &mut pos),
            read_str_from_slice(&raw, &mut pos),
            read_str_from_slice(&raw, &mut pos),
        ) else {
            break;
        };
        let val = match lang {
            Lang::ZhCn => k,
            Lang::ZhTw => tw,
            Lang::En => en,
            Lang::Ja => ja,
        };
        if k.contains('{') {
            templates.push((k.to_string(), val.to_string()));
        } else {
            exact.entry(k.to_string()).or_insert_with(|| val.to_string());
        }
    }
    exact.shrink_to_fit();
    templates.shrink_to_fit();
    LangDict {
        lang,
        exact,
        templates,
    }
}

fn with_lang_dict<R>(lang: Lang, f: impl FnOnce(&LangDict) -> R) -> R {
    let lock = ACTIVE_DICT.get_or_init(|| Mutex::new(None));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    let need_load = match guard.as_ref() {
        Some(d) => d.lang != lang,
        None => true,
    };
    if need_load {
        *guard = Some(load_lang_dict(lang));
    }
    f(guard.as_ref().expect("lang dict loaded"))
}

/// 零堆分配栈上解析 `{placeholder}` 模板（最多支持 8 个占位符）
fn split_template_key_stack<'a>(
    key: &'a str,
    lits: &mut [&'a str; 9],
    names: &mut [&'a str; 8],
) -> (usize, usize) {
    let mut n_count = 0usize;
    let mut literal_len = 0usize;
    let mut rest = key;

    while n_count < 8 {
        let Some(open_idx) = rest.find('{') else {
            break;
        };
        let Some(rel_close) = rest[open_idx + 1..].find('}') else {
            break;
        };
        let close_idx = open_idx + 1 + rel_close;
        let cand_name = &rest[open_idx + 1..close_idx];
        if !cand_name.is_empty()
            && cand_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            let lit = &rest[..open_idx];
            literal_len += lit.len();
            lits[n_count] = lit;
            names[n_count] = cand_name;
            n_count += 1;
            rest = &rest[close_idx + 1..];
        } else {
            break;
        }
    }

    literal_len += rest.len();
    lits[n_count] = rest;
    (n_count, literal_len)
}

fn match_mid_segments<'a>(
    rem: &'a str,
    mid_lits: &[&str],
    out: &mut [&'a str; 8],
    depth: usize,
) -> bool {
    if mid_lits.is_empty() {
        out[depth] = rem;
        return true;
    }
    let sep = mid_lits[0];
    if sep.is_empty() {
        for (pos, _) in rem
            .char_indices()
            .chain(std::iter::once((rem.len(), '\0')))
        {
            out[depth] = &rem[..pos];
            if match_mid_segments(&rem[pos..], &mid_lits[1..], out, depth + 1) {
                return true;
            }
        }
        false
    } else {
        let mut search_from = 0usize;
        while let Some(rel) = rem[search_from..].find(sep) {
            let pos = search_from + rel;
            out[depth] = &rem[..pos];
            if match_mid_segments(&rem[pos + sep.len()..], &mid_lits[1..], out, depth + 1) {
                return true;
            }
            let step = rem[pos..].chars().next().map_or(1, |c| c.len_utf8());
            search_from = pos + step;
        }
        false
    }
}

fn match_template_stack<'a>(
    text: &'a str,
    literals: &[&str],
    captures: &mut [&'a str; 8],
) -> bool {
    let Some(k) = literals.len().checked_sub(1) else {
        return false;
    };
    if k == 0 {
        return false;
    }
    let prefix = literals[0];
    let suffix = literals[k];
    if text.len() < prefix.len() + suffix.len()
        || !text.starts_with(prefix)
        || !text.ends_with(suffix)
    {
        return false;
    }
    let rem = &text[prefix.len()..text.len() - suffix.len()];
    match_mid_segments(rem, &literals[1..k], captures, 0)
}

fn format_template(tmpl: &str, args: &[(&str, &str)]) -> String {
    if !tmpl.contains('{') || args.is_empty() {
        return tmpl.to_string();
    }
    let mut out = String::with_capacity(tmpl.len() + 16);
    let mut rest = tmpl;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let key = &after_open[..close];
            if let Some(&(_, val)) = args.iter().find(|&&(k, _)| k == key) {
                out.push_str(val);
            } else {
                out.push('{');
                out.push_str(key);
                out.push('}');
            }
            rest = &after_open[close + 1..];
        } else {
            out.push('{');
            rest = after_open;
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn tr_args(key: &str, args: &[(&str, &str)], lang: Lang) -> String {
    if lang == Lang::ZhCn {
        return format_template(key, args);
    }
    let tmpl_opt: Option<String> = with_lang_dict(lang, |dict| {
        if let Some(v) = dict.exact.get(key) {
            return Some(v.clone());
        }
        dict.templates
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    });
    match tmpl_opt {
        Some(tmpl) => format_template(&tmpl, args),
        None => format_template(key, args),
    }
}

pub fn tr(text: &str, lang: Lang) -> String {
    if lang == Lang::ZhCn {
        if let Some(cell) = ACTIVE_DICT.get() {
            if let Ok(mut guard) = cell.try_lock() {
                if guard.is_some() {
                    *guard = None;
                }
            }
        }
        return text.to_string();
    }
    if text.is_empty() {
        return text.to_string();
    }

    // 锁内仅执行精确匹配与模板匹配，拿到所有权结果后立即释放锁，避免递归调用 tr() 时死锁
    enum MatchRes {
        Exact(String),
        Template(String, Vec<(String, String)>),
        None,
    }

    let matched = with_lang_dict(lang, |dict| {
        if let Some(v) = dict.exact.get(text) {
            return MatchRes::Exact(v.clone());
        }

        let mut best: Option<(usize, &str, Vec<(String, String)>)> = None;
        for (key, tmpl) in &dict.templates {
            let mut lits = [""; 9];
            let mut names = [""; 8];
            let (n_count, lit_len) = split_template_key_stack(key, &mut lits, &mut names);
            if n_count == 0 {
                continue;
            }
            if let Some((best_len, _, _)) = &best {
                if lit_len <= *best_len {
                    continue;
                }
            }
            let mut caps = [""; 8];
            if match_template_stack(text, &lits[..=n_count], &mut caps) {
                let mut pairs = Vec::with_capacity(n_count);
                for i in 0..n_count {
                    pairs.push((names[i].to_string(), caps[i].to_string()));
                }
                best = Some((lit_len, tmpl.as_str(), pairs));
            }
        }

        if let Some((_, tmpl, pairs)) = best {
            MatchRes::Template(tmpl.to_string(), pairs)
        } else {
            MatchRes::None
        }
    });

    match matched {
        MatchRes::Exact(s) => return s,
        MatchRes::Template(tmpl, pairs) => {
            let mut translated_vals: Vec<String> = Vec::with_capacity(pairs.len());
            for (_, raw_cap) in &pairs {
                translated_vals.push(tr(raw_cap, lang));
            }
            let mut arg_refs: Vec<(&str, &str)> = Vec::with_capacity(pairs.len());
            for (i, (name, _)) in pairs.iter().enumerate() {
                arg_refs.push((name.as_str(), translated_vals[i].as_str()));
            }
            return format_template(&tmpl, &arg_refs);
        }
        MatchRes::None => {}
    }

    if text.contains('\n') {
        return text
            .split('\n')
            .map(|line| tr(line, lang))
            .collect::<Vec<_>>()
            .join("\n");
    }

    if text.contains('；') {
        let sep = if lang == Lang::En { "; " } else { "；" };
        return text
            .split('；')
            .map(|p| tr(p, lang))
            .collect::<Vec<_>>()
            .join(sep);
    }

    if text.contains(" | ") {
        return text
            .split(" | ")
            .map(|p| tr(p, lang))
            .collect::<Vec<_>>()
            .join(" | ");
    }

    // 括号内残留中文递归翻译回退（支持全角（）与半角()）
    for (open_ch, close_ch) in [('（', '）'), ('(', ')')] {
        if let Some(open_idx) = text.find(open_ch) {
            if let Some(rel_close) = text[open_idx + open_ch.len_utf8()..].rfind(close_ch) {
                let inner_start = open_idx + open_ch.len_utf8();
                let inner_end = inner_start + rel_close;
                let before = &text[..open_idx];
                let inner = &text[inner_start..inner_end];
                let after = &text[inner_end + close_ch.len_utf8()..];
                if !inner.is_empty() {
                    let b_tr = if before.is_empty() {
                        String::new()
                    } else {
                        tr(before.trim_end(), lang)
                    };
                    let i_tr = tr(inner, lang);
                    let a_tr = if after.is_empty() {
                        String::new()
                    } else {
                        tr(after, lang)
                    };
                    if b_tr != before.trim_end() || i_tr != inner || a_tr != after {
                        let (o_out, c_out) = if lang == Lang::En {
                            if b_tr.is_empty() { ("(", ")") } else { (" (", ")") }
                        } else if open_ch == '(' {
                            if before.ends_with(' ') { (" (", ")") } else { ("(", ")") }
                        } else {
                            ("（", "）")
                        };
                        return format!("{b_tr}{o_out}{i_tr}{c_out}{a_tr}");
                    }
                }
            }
        }
    }

    text.to_string()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_cover_new_import_errors_and_templates() {
        assert_eq!(
            tr("文件体积过大（超过 32MB），已取消读取。", Lang::En),
            "File is too large (over 32 MB); import cancelled."
        );
        assert_eq!(
            tr("输入的 DNS 地址已存在于列表中，无需重复添加。", Lang::Ja),
            "入力された DNS アドレスは既にリストに存在します。"
        );
        assert_eq!(
            tr("备 DNS 地址无效：999.1.1.1", Lang::En),
            "Invalid secondary DNS address: 999.1.1.1"
        );
    }
}
