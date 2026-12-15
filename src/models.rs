use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::i18n::Lang;
use crate::network::{dns_ipv4_problem, is_valid_ipv4};
use crate::theme::ThemeMode;
use crate::win_sys::{generate_unique_hex, replace_file_atomic};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_FILE_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), ".0");
pub const APP_COPYRIGHT: &str = "Copyright 2026 JoJiu All rights reserved.";
pub const APP_COPYRIGHT_UI: &str = "Copyright © 2026 JoJiu All rights reserved.";
pub const APP_PROJECT_NAME: &str = "DNS-Switcher-Rust";
pub const APP_GITHUB_URL: &str = "https://github.com/954097023/DNS-Switcher-Rust";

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
    pub region: String,
    pub primary: String,
    pub secondary: String,
    pub ipv6_primary: String,
    pub ipv6_secondary: String,
    pub doh_template: String,
    pub imported: bool,
}

struct PresetSpec {
    id: &'static str,
    name: &'static str,
    region: &'static str,
    primary: &'static str,
    secondary: &'static str,
    ipv6_primary: &'static str,
    ipv6_secondary: &'static str,
    doh_template: &'static str,
}

const fn make_preset(
    id: &'static str,
    name: &'static str,
    region: &'static str,
    primary: &'static str,
    secondary: &'static str,
    ipv6_primary: &'static str,
    ipv6_secondary: &'static str,
    doh_template: &'static str,
) -> PresetSpec {
    PresetSpec {
        id,
        name,
        region,
        primary,
        secondary,
        ipv6_primary,
        ipv6_secondary,
        doh_template,
    }
}

const PRESETS_ZH_CN: &[PresetSpec] = &[
            make_preset(
                "cn_ali",
                "阿里 DNS (AliDNS)",
                "中国内地",
                "223.5.5.5",
                "223.6.6.6",
                "2400:3200::1",
                "2400:3200:baba::1",
                "https://dns.alidns.com/dns-query",
            ),
            make_preset(
                "cn_tencent",
                "腾讯 DNSPod",
                "中国内地",
                "119.29.29.29",
                "",
                "2402:4e00::",
                "2402:4e00:1::",
                "https://doh.pub/dns-query",
            ),
            make_preset(
                "cn_baidu",
                "百度 DNS",
                "中国内地",
                "180.76.76.76",
                "",
                "2400:da00::6666",
                "",
                "",
            ),
            make_preset(
                "cn_114",
                "114 DNS",
                "中国内地",
                "114.114.114.114",
                "114.114.115.115",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_114_sec",
                "114 DNS 安全版",
                "中国内地",
                "114.114.114.119",
                "114.114.115.119",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_114_fam",
                "114 DNS 家庭版",
                "中国内地",
                "114.114.114.110",
                "114.114.115.110",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_360_ct",
                "360 安全 DNS（电信/移动）",
                "中国内地",
                "101.226.4.6",
                "218.30.118.6",
                "",
                "",
                "https://doh.360.cn/dns-query",
            ),
            make_preset(
                "cn_360_cu",
                "360 安全 DNS（联通）",
                "中国内地",
                "123.125.81.6",
                "140.207.198.6",
                "",
                "",
                "https://doh.360.cn/dns-query",
            ),
            make_preset(
                "cn_cnnic",
                "CNNIC SDNS",
                "中国内地",
                "1.2.4.8",
                "210.2.4.8",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_onedns",
                "OneDNS（纯净版）",
                "中国内地",
                "117.50.10.10",
                "52.80.52.52",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_volc",
                "火山引擎 TrafficRoute DNS",
                "中国内地",
                "180.184.1.1",
                "180.184.2.2",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_ustc",
                "中国科大 LUG DNS",
                "中国内地",
                "202.141.162.123",
                "202.141.176.93",
                "",
                "",
                "",
            ),
            make_preset(
                "cn_tuna",
                "清华大学 TUNA DNS",
                "中国内地",
                "101.6.6.6",
                "",
                "2001:da8::666",
                "",
                "",
            ),
            make_preset(
                "cn_bupt",
                "北京邮电大学 DNS",
                "中国内地",
                "202.112.14.151",
                "202.112.14.21",
                "2001:da8:202:10::36",
                "2001:da8:202:10::37",
                "",
            ),
];

const PRESETS_ZH_TW: &[PresetSpec] = &[
            // 香港
            make_preset(
                "hk_hkbn",
                "香港寬頻 HKBN DNS",
                "香港",
                "203.80.96.10",
                "203.80.96.9",
                "",
                "",
                "",
            ),
            make_preset(
                "hk_netvigator",
                "網上行 Netvigator (PCCW)",
                "香港",
                "205.252.144.228",
                "205.252.144.128",
                "",
                "",
                "",
            ),
            make_preset(
                "hk_hgc",
                "和記環球電訊 HGC DNS",
                "香港",
                "202.45.84.58",
                "202.45.84.59",
                "",
                "",
                "",
            ),
            make_preset(
                "hk_icable",
                "香港有線寬頻 i-CABLE DNS",
                "香港",
                "210.0.255.250",
                "210.0.255.249",
                "",
                "",
                "",
            ),
            make_preset(
                "hk_smartone",
                "數碼通 SmarTone DNS",
                "香港",
                "202.140.96.51",
                "202.140.96.52",
                "",
                "",
                "",
            ),
            make_preset(
                "hk_cf",
                "Cloudflare（香港任播節點）",
                "香港",
                "1.1.1.1",
                "1.0.0.1",
                "2606:4700:4700::1111",
                "2606:4700:4700::1001",
                "https://cloudflare-dns.com/dns-query",
            ),
            // 澳門
            make_preset(
                "mo_ctm",
                "澳門電訊 CTM DNS",
                "澳門",
                "202.175.3.8",
                "202.175.3.3",
                "2001:f90:4000::8",
                "2001:f90:4000::3",
                "",
            ),
            make_preset(
                "mo_ctm_alt",
                "澳門電訊 CTM 備用 DNS",
                "澳門",
                "202.175.46.10",
                "202.175.46.11",
                "",
                "",
                "",
            ),
            make_preset(
                "mo_mtel",
                "MTel 澳門電信 DNS",
                "澳門",
                "202.86.178.2",
                "202.86.178.3",
                "",
                "",
                "",
            ),
            // 台灣
            make_preset(
                "tw_hinet",
                "中華電信 HiNet DNS",
                "台灣",
                "168.95.1.1",
                "168.95.192.1",
                "2001:b000:168::1",
                "2001:b000:168::2",
                "",
            ),
            make_preset(
                "tw_twnic",
                "TWNIC Quad 101",
                "台灣",
                "101.101.101.101",
                "101.102.103.104",
                "2001:de4::101",
                "2001:de4::102",
                "https://dns.twnic.tw/dns-query",
            ),
            make_preset(
                "tw_seednet",
                "遠傳 Seednet DNS",
                "台灣",
                "139.175.55.244",
                "139.175.252.16",
                "",
                "",
                "",
            ),
            make_preset(
                "tw_tfn",
                "台灣大哥大 TFN DNS",
                "台灣",
                "61.31.1.1",
                "61.31.233.1",
                "",
                "",
                "",
            ),
            make_preset(
                "tw_aptg",
                "亞太電信 APTG DNS",
                "台灣",
                "210.200.211.193",
                "210.200.211.225",
                "",
                "",
                "",
            ),
            make_preset(
                "tw_tanet",
                "台灣學術網路 TANet DNS",
                "台灣",
                "140.111.233.1",
                "140.111.233.2",
                "2001:288:0:1::1",
                "2001:288:0:1::2",
                "",
            ),
            make_preset(
                "tw_google",
                "Google Public DNS（台灣節點）",
                "台灣",
                "8.8.8.8",
                "8.8.4.4",
                "2001:4860:4860::8888",
                "2001:4860:4860::8844",
                "https://dns.google/dns-query",
            ),
];

const PRESETS_EN: &[PresetSpec] = &[
            make_preset(
                "us_google",
                "Google Public DNS",
                "United States",
                "8.8.8.8",
                "8.8.4.4",
                "2001:4860:4860::8888",
                "2001:4860:4860::8844",
                "https://dns.google/dns-query",
            ),
            make_preset(
                "us_cloudflare",
                "Cloudflare DNS",
                "United States",
                "1.1.1.1",
                "1.0.0.1",
                "2606:4700:4700::1111",
                "2606:4700:4700::1001",
                "https://cloudflare-dns.com/dns-query",
            ),
            make_preset(
                "us_cf_sec",
                "Cloudflare Malware Blocking",
                "United States",
                "1.1.1.2",
                "1.0.0.2",
                "2606:4700:4700::1112",
                "2606:4700:4700::1002",
                "https://security.cloudflare-dns.com/dns-query",
            ),
            make_preset(
                "us_cf_fam",
                "Cloudflare Family",
                "United States",
                "1.1.1.3",
                "1.0.0.3",
                "2606:4700:4700::1113",
                "2606:4700:4700::1003",
                "https://family.cloudflare-dns.com/dns-query",
            ),
            make_preset(
                "us_opendns",
                "OpenDNS Home (Cisco)",
                "United States",
                "208.67.222.222",
                "208.67.220.220",
                "2620:119:35::35",
                "2620:119:53::53",
                "https://doh.opendns.com/dns-query",
            ),
            make_preset(
                "us_opendns_fam",
                "OpenDNS FamilyShield",
                "United States",
                "208.67.222.123",
                "208.67.220.123",
                "2620:119:35::123",
                "2620:119:53::123",
                "https://doh.familyshield.opendns.com/dns-query",
            ),
            make_preset(
                "us_quad9",
                "Quad9 DNS",
                "United States",
                "9.9.9.9",
                "149.112.112.112",
                "2620:fe::fe",
                "2620:fe::9",
                "https://dns.quad9.net/dns-query",
            ),
            make_preset(
                "us_controld",
                "Control D (Unfiltered)",
                "United States",
                "76.76.2.0",
                "76.76.10.0",
                "2606:1a40::",
                "2606:1a40:1::",
                "https://freedns.controld.com/p0",
            ),
            make_preset(
                "us_cleanbrowsing",
                "CleanBrowsing Security",
                "United States",
                "185.228.168.9",
                "185.228.169.9",
                "2a0d:2a00:1::2",
                "2a0d:2a00:2::2",
                "https://doh.cleanbrowsing.org/doh/security-filter/",
            ),
            make_preset(
                "us_verisign",
                "Verisign Public DNS",
                "United States",
                "64.6.64.6",
                "64.6.65.6",
                "2620:74:1b::1:1",
                "2620:74:1c::2:2",
                "",
            ),
            make_preset(
                "us_nextdns",
                "NextDNS Public Anycast",
                "United States",
                "45.90.28.0",
                "45.90.30.0",
                "2a07:a8c0::",
                "2a07:a8c1::",
                "https://dns.nextdns.io",
            ),
            make_preset(
                "us_comodo",
                "Comodo Secure DNS",
                "United States",
                "8.26.56.26",
                "8.20.247.20",
                "",
                "",
                "",
            ),
            make_preset(
                "us_level3",
                "Level3 / Lumen Public DNS",
                "United States",
                "4.2.2.1",
                "4.2.2.2",
                "",
                "",
                "",
            ),
            make_preset(
                "us_he",
                "Hurricane Electric (HE.net)",
                "United States",
                "74.82.42.42",
                "",
                "2001:470:20::2",
                "",
                "",
            ),
            make_preset(
                "us_gcore",
                "Gcore Public DNS",
                "United States",
                "95.85.95.85",
                "2.56.220.2",
                "2a03:90c0:999d::1",
                "2a03:90c0:9992::1",
                "",
            ),
];

const PRESETS_JA: &[PresetSpec] = &[
            make_preset(
                "jp_iij",
                "IIJ Public DNS",
                "日本",
                "103.2.57.5",
                "103.2.57.6",
                "2404:f801:10:1::5",
                "2404:f801:10:1::6",
                "https://public.dns.iij.jp/dns-query",
            ),
            make_preset(
                "jp_ocn",
                "NTT コミュニケーションズ OCN",
                "日本",
                "202.234.232.6",
                "221.113.139.250",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_biglobe",
                "BIGLOBE DNS",
                "日本",
                "210.147.235.3",
                "133.205.66.51",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_sonet",
                "So-net DNS",
                "日本",
                "202.238.95.24",
                "202.238.95.26",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_nifty",
                "@nifty DNS",
                "日本",
                "202.248.37.74",
                "202.248.20.133",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_asahi",
                "ASAHI ネット DNS",
                "日本",
                "202.224.32.1",
                "202.224.32.2",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_softbank",
                "ソフトバンク BB (Yahoo! BB)",
                "日本",
                "218.176.253.65",
                "218.176.253.97",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_kddi",
                "KDDI au one net DNS",
                "日本",
                "210.196.3.183",
                "210.141.112.163",
                "",
                "",
                "",
            ),
            make_preset(
                "jp_sakura",
                "さくらのインターネット DNS",
                "日本",
                "210.188.224.10",
                "210.188.224.11",
                "2001:e40:100:100::10",
                "2001:e40:100:100::11",
                "",
            ),
            make_preset(
                "jp_wide",
                "WIDE Project DNS",
                "日本",
                "203.178.136.2",
                "",
                "2001:200:0:1::4",
                "",
                "",
            ),
            make_preset(
                "jp_google",
                "Google Public DNS（日本ノード）",
                "日本",
                "8.8.8.8",
                "8.8.4.4",
                "2001:4860:4860::8888",
                "2001:4860:4860::8844",
                "https://dns.google/dns-query",
            ),
            make_preset(
                "jp_cloudflare",
                "Cloudflare DNS（日本ノード）",
                "日本",
                "1.1.1.1",
                "1.0.0.1",
                "2606:4700:4700::1111",
                "2606:4700:4700::1001",
                "https://cloudflare-dns.com/dns-query",
            ),
            make_preset(
                "jp_quad9",
                "Quad9 DNS（日本ノード）",
                "日本",
                "9.9.9.9",
                "149.112.112.112",
                "2620:fe::fe",
                "2620:fe::9",
                "https://dns.quad9.net/dns-query",
            ),
];

/// 按界面语言返回对应国家/地区的免费公共 DNS 预设列表：
/// - 简体中文 -> 中国内地
/// - 繁体中文 -> 香港、澳门、台湾（统一展示并标注所属地区）
/// - 英文 -> 美国
/// - 日文 -> 日本
#[inline(never)]
pub fn preset_dns_list_for_lang(lang: Lang) -> Vec<DnsEntry> {
    let specs = match lang {
        Lang::ZhCn => PRESETS_ZH_CN,
        Lang::ZhTw => PRESETS_ZH_TW,
        Lang::En => PRESETS_EN,
        Lang::Ja => PRESETS_JA,
    };
    specs
        .iter()
        .map(|s| DnsEntry {
            id: s.id.to_string(),
            name: s.name.to_string(),
            region: s.region.to_string(),
            primary: s.primary.to_string(),
            secondary: s.secondary.to_string(),
            ipv6_primary: s.ipv6_primary.to_string(),
            ipv6_secondary: s.ipv6_secondary.to_string(),
            doh_template: s.doh_template.to_string(),
            imported: false,
        })
        .collect()
}

pub fn all_builtin_preset_ids() -> Vec<String> {
    let mut ids = Vec::with_capacity(
        PRESETS_ZH_CN.len() + PRESETS_ZH_TW.len() + PRESETS_EN.len() + PRESETS_JA.len(),
    );
    for table in [PRESETS_ZH_CN, PRESETS_ZH_TW, PRESETS_EN, PRESETS_JA] {
        for s in table {
            ids.push(s.id.to_string());
        }
    }
    ids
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
    pub is_default_route: bool,
    pub if_index: Option<u32>,
    pub ipv6_if_index: Option<u32>,
    pub interface_alias: String,
    pub media_type: String,
    pub adapter_display: String,
    pub dns_mode: String,
    pub primary_dns: String,
    pub secondary_dns: String,
    pub ipv6_dns_mode: String,
    pub ipv6_primary_dns: String,
    pub ipv6_secondary_dns: String,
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
    pub lang: Option<String>,
    pub theme: Option<String>,
    pub adapter_if_index: Option<u32>,
    pub sync_ipv6: Option<bool>,
    pub enable_win11_doh: Option<bool>,
    pub diag_domain: Option<String>,
    pub ping_timeout: Option<String>,
    pub auto_opt: Option<bool>,
    pub auto_opt_interval: Option<String>,
    pub config_dir: Option<String>,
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

const MAX_JSON_DEPTH: usize = 64;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        let trimmed = src.trim_start_matches('\u{feff}');
        Self {
            bytes: trimmed.as_bytes(),
            pos: 0,
            depth: 0,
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
                            let next_end = self.pos.checked_add(2);
                            if next_end
                                .and_then(|end| self.bytes.get(self.pos..end))
                                == Some(b"\\u")
                            {
                                let saved_pos = self.pos;
                                self.pos += 2;
                                if let Some(u2) = self.parse_hex4() {
                                    if (0xDC00..=0xDFFF).contains(&u2) {
                                        let cp = 0x10000
                                            + (((u1 as u32 - 0xD800) << 10)
                                                | (u2 as u32 - 0xDC00));
                                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                    } else {
                                        // 非合法低代理：回退位置，输出替换符避免整数下溢
                                        self.pos = saved_pos;
                                        out.push('\u{FFFD}');
                                    }
                                } else {
                                    return None;
                                }
                            } else {
                                out.push('\u{FFFD}');
                            }
                        } else if (0xDC00..=0xDFFF).contains(&u1) {
                            out.push('\u{FFFD}');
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
        if self.depth >= MAX_JSON_DEPTH {
            return None;
        }
        self.depth += 1;
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if *self.bytes.get(self.pos)? == b']' {
            self.pos += 1;
            self.depth -= 1;
            return Some(MiniJson::Arr(items));
        }
        loop {
            let val = match self.parse_value() {
                Some(v) => v,
                None => {
                    self.depth -= 1;
                    return None;
                }
            };
            items.push(val);
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws();
                }
                b']' => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Some(MiniJson::Arr(items));
                }
                _ => {
                    self.depth -= 1;
                    return None;
                }
            }
        }
    }

    fn parse_object(&mut self) -> Option<MiniJson> {
        if self.depth >= MAX_JSON_DEPTH {
            return None;
        }
        self.depth += 1;
        self.pos += 1; // '{'
        let mut pairs = Vec::new();
        self.skip_ws();
        if *self.bytes.get(self.pos)? == b'}' {
            self.pos += 1;
            self.depth -= 1;
            return Some(MiniJson::Obj(pairs));
        }
        loop {
            let key = match self.parse_string() {
                Some(k) => k,
                None => {
                    self.depth -= 1;
                    return None;
                }
            };
            self.skip_ws();
            if *self.bytes.get(self.pos)? != b':' {
                self.depth -= 1;
                return None;
            }
            self.pos += 1;
            let val = match self.parse_value() {
                Some(v) => v,
                None => {
                    self.depth -= 1;
                    return None;
                }
            };
            pairs.push((key, val));
            self.skip_ws();
            match *self.bytes.get(self.pos)? {
                b',' => {
                    self.pos += 1;
                    self.skip_ws();
                }
                b'}' => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Some(MiniJson::Obj(pairs));
                }
                _ => {
                    self.depth -= 1;
                    return None;
                }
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
        let mut out = String::with_capacity(192);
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
        if let Some(ref l) = self.lang {
            out.push_str(",\"lang\":");
            json_escape_str(l, &mut out);
        }
        if let Some(ref t) = self.theme {
            out.push_str(",\"theme\":");
            json_escape_str(t, &mut out);
        }
        if let Some(idx) = self.adapter_if_index {
            out.push_str(",\"adapter_if_index\":");
            json_escape_str(&idx.to_string(), &mut out);
        }
        if let Some(v6) = self.sync_ipv6 {
            out.push_str(",\"sync_ipv6\":");
            out.push_str(if v6 { "true" } else { "false" });
        }
        if let Some(doh) = self.enable_win11_doh {
            out.push_str(",\"enable_win11_doh\":");
            out.push_str(if doh { "true" } else { "false" });
        }
        if let Some(ref d) = self.diag_domain {
            out.push_str(",\"diag_domain\":");
            json_escape_str(d, &mut out);
        }
        if let Some(ref t) = self.ping_timeout {
            out.push_str(",\"ping_timeout\":");
            json_escape_str(t, &mut out);
        }
        if let Some(a) = self.auto_opt {
            out.push_str(",\"auto_opt\":");
            out.push_str(if a { "true" } else { "false" });
        }
        if let Some(ref iv) = self.auto_opt_interval {
            out.push_str(",\"auto_opt_interval\":");
            json_escape_str(iv, &mut out);
        }
        if let Some(ref cd) = self.config_dir {
            out.push_str(",\"config_dir\":");
            json_escape_str(cd, &mut out);
        }
        out.push('}');
        out
    }

    pub fn from_json_str(text: &str) -> Option<Self> {
        let root = parse_mini_json(text)?;
        let action = root.get_str("action")?.to_string();
        let choice = root.get_str("choice").map(|s| s.to_string());
        let custom_raw = root.get_str("custom_raw").map(|s| s.to_string());
        let lang = root.get_str("lang").map(|s| s.to_string());
        let theme = root.get_str("theme").map(|s| s.to_string());
        let adapter_if_index = root
            .get_str("adapter_if_index")
            .and_then(|s| s.parse::<u32>().ok());
        let sync_ipv6 = root.get_bool("sync_ipv6");
        let enable_win11_doh = root.get_bool("enable_win11_doh");
        let diag_domain = root.get_str("diag_domain").map(|s| s.to_string());
        let ping_timeout = root.get_str("ping_timeout").map(|s| s.to_string());
        let auto_opt = root.get_bool("auto_opt");
        let auto_opt_interval = root.get_str("auto_opt_interval").map(|s| s.to_string());
        let config_dir = root.get_str("config_dir").map(|s| s.to_string());
        Some(Self {
            action,
            choice,
            custom_raw,
            lang,
            theme,
            adapter_if_index,
            sync_ipv6,
            enable_win11_doh,
            diag_domain,
            ping_timeout,
            auto_opt,
            auto_opt_interval,
            config_dir,
        })
    }
}

static CONFIG_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_config_dir_override(dir: PathBuf) {
    let _ = CONFIG_DIR_OVERRIDE.set(dir);
}

pub fn app_config_dir() -> PathBuf {
    if let Some(dir) = CONFIG_DIR_OVERRIDE.get() {
        return dir.clone();
    }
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

fn atomic_write_text(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let tmp_name = format!("tmp_{}_{}", std::process::id(), generate_unique_hex(8));
    let tmp_path = path.with_extension(tmp_name);
    fs::write(&tmp_path, content).map_err(|e| format!("写入临时配置文件失败：{e}"))?;
    if let Err(e) = replace_file_atomic(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("替换配置文件失败：{e}"));
    }
    Ok(())
}

pub fn save_prefs(theme: ThemeMode, lang: Lang) {
    let mut out = String::with_capacity(64);
    out.push_str("{\"theme\":");
    json_escape_str(theme.code(), &mut out);
    out.push_str(",\"lang\":");
    json_escape_str(lang.code(), &mut out);
    out.push('}');
    let _ = atomic_write_text(&prefs_file_path(), &out);
}

pub fn new_import_id() -> String {
    format!("imp_{}", generate_unique_hex(10))
}

pub fn load_imported_dns() -> Vec<DnsEntry> {
    let path = imported_dns_file_path();
    let Ok(content) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Some(MiniJson::Arr(raw_list)) = parse_mini_json(&content) else {
        // 配置文件损坏时备份原文件，避免下次保存静默覆盖
        if !content.trim().is_empty() {
            let bak = path.with_extension(format!("json.corrupt.{}", generate_unique_hex(6)));
            let _ = fs::copy(&path, &bak);
        }
        return Vec::new();
    };

    let mut seen_ids: std::collections::HashSet<String> = all_builtin_preset_ids()
        .into_iter()
        .collect();
    let mut valid = Vec::with_capacity(raw_list.len());
    for item in raw_list {
        let pri = item.get_str("primary").unwrap_or("").trim().to_string();
        let mut sec = item.get_str("secondary").unwrap_or("").trim().to_string();
        let name_trimmed = item.get_str("name").unwrap_or("").trim().to_string();
        let region = item.get_str("region").unwrap_or("").trim().to_string();
        let ipv6_primary = item.get_str("ipv6_primary").unwrap_or("").trim().to_string();
        let ipv6_secondary = item.get_str("ipv6_secondary").unwrap_or("").trim().to_string();
        let doh_template = item.get_str("doh_template").unwrap_or("").trim().to_string();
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
        let id = if raw_id.is_empty() || seen_ids.contains(raw_id) {
            let mut gen = new_import_id();
            while seen_ids.contains(&gen) {
                gen = new_import_id();
            }
            gen
        } else {
            raw_id.to_string()
        };
        seen_ids.insert(id.clone());
        let name = if name_trimmed.is_empty() {
            format!("DNS {pri}")
        } else {
            name_trimmed
        };
        valid.push(DnsEntry {
            id,
            name,
            region,
            primary: pri,
            secondary: sec,
            ipv6_primary,
            ipv6_secondary,
            doh_template,
            imported: true,
        });
    }

    sort_dns_entries(&mut valid);
    valid.shrink_to_fit();
    valid
}

pub fn save_imported_dns(entries: &[DnsEntry]) -> Result<(), String> {
    let dir = app_config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
    let mut out = String::with_capacity(entries.len() * 128 + 4);
    out.push_str("[\n");
    for (idx, e) in entries.iter().enumerate() {
        if idx > 0 {
            out.push_str(",\n");
        }
        out.push_str("  {\"id\":");
        json_escape_str(&e.id, &mut out);
        out.push_str(",\"name\":");
        json_escape_str(&e.name, &mut out);
        if !e.region.is_empty() {
            out.push_str(",\"region\":");
            json_escape_str(&e.region, &mut out);
        }
        out.push_str(",\"primary\":");
        json_escape_str(&e.primary, &mut out);
        out.push_str(",\"secondary\":");
        json_escape_str(&e.secondary, &mut out);
        if !e.ipv6_primary.is_empty() {
            out.push_str(",\"ipv6_primary\":");
            json_escape_str(&e.ipv6_primary, &mut out);
        }
        if !e.ipv6_secondary.is_empty() {
            out.push_str(",\"ipv6_secondary\":");
            json_escape_str(&e.ipv6_secondary, &mut out);
        }
        if !e.doh_template.is_empty() {
            out.push_str(",\"doh_template\":");
            json_escape_str(&e.doh_template, &mut out);
        }
        out.push_str(",\"imported\":");
        out.push_str(if e.imported { "true" } else { "false" });
        out.push('}');
    }
    if !entries.is_empty() {
        out.push('\n');
    }
    out.push(']');
    atomic_write_text(&imported_dns_file_path(), &out)
}

pub fn sort_dns_entries(entries: &mut [DnsEntry]) {
    entries.sort_by(|a, b| {
        natural_sort_key(&a.name)
            .cmp(&natural_sort_key(&b.name))
            .then_with(|| a.primary.cmp(&b.primary))
    });
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_action_json_roundtrip_preserves_config_dir() {
        let orig = PendingAction {
            action: "switch".to_string(),
            choice: Some("cn_ali".to_string()),
            custom_raw: Some("1.1.1.1,1.0.0.1".to_string()),
            lang: Some("en".to_string()),
            theme: Some("dark".to_string()),
            adapter_if_index: Some(12),
            sync_ipv6: Some(true),
            enable_win11_doh: Some(true),
            diag_domain: Some("github.com".to_string()),
            ping_timeout: Some("1500".to_string()),
            auto_opt: Some(false),
            auto_opt_interval: Some("30".to_string()),
            config_dir: Some(r"C:\Users\Alice\AppData\Roaming\DnsSwitcher".to_string()),
        };
        let json = orig.to_json_string();
        let parsed = PendingAction::from_json_str(&json).expect("roundtrip failed");
        assert_eq!(parsed.action, orig.action);
        assert_eq!(parsed.choice, orig.choice);
        assert_eq!(parsed.adapter_if_index, Some(12));
        assert_eq!(parsed.sync_ipv6, Some(true));
        assert_eq!(parsed.config_dir, orig.config_dir);
    }

    #[test]
    fn natural_sort_orders_numbers_numerically() {
        let mut items = vec!["DNS 10", "DNS 2", "DNS 1"];
        items.sort_by_key(|s| natural_sort_key(s));
        assert_eq!(items, vec!["DNS 1", "DNS 2", "DNS 10"]);
    }
}
