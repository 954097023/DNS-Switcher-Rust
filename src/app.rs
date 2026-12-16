use egui::{
    pos2, vec2, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Id, Key, Layout, Margin,
    Order, Painter, Pos2, Rect, RichText, Rounding, ScrollArea, Sense, Shape, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::fonts::install_unified_ui_font;
use crate::i18n::{tr, tr_args, Lang, LANGUAGES};
use crate::models::{
    app_config_dir, load_imported_dns, load_saved_theme_and_lang, new_import_id,
    preset_dns_list_for_lang, save_imported_dns, save_prefs, sort_dns_entries, DnsEntry, LogRecord,
    LogTag, NetworkInfo, PendingAction, PingBadge, PingState, APP_COPYRIGHT, APP_COPYRIGHT_UI,
    APP_FILE_VERSION, APP_GITHUB_URL, APP_PROJECT_NAME, APP_VERSION, HANDOVER_TIMEOUT_SEC,
};
use crate::network::{
    apply_dns_dhcp, apply_dns_static, apply_ipv6_dns_dhcp, apply_ipv6_dns_static,
    apply_win11_doh_template, diagnose_multi_targets, dns_ipv4_problem,
    dns_udp53_probe_ipv4_with_domain, flush_dns_cache, format_ping_single, get_active_network_info,
    is_valid_ipv4, list_active_adapters, parse_custom_dns_input, preset_ipv6_and_doh,
    remove_win11_doh_template, reset_system_network, resolve_target_adapter_by_index,
    set_adapter_ipv6_enabled,
};
use crate::table_import::{parse_dns_table_file, ImportedDnsRow};
use crate::theme::{
    apply_theme_to_egui, liquid_glass_card_shape, liquid_glass_popup_shape,
    paint_liquid_glass_backdrop, paint_liquid_glass_surface, palette, GlassKind, Palette,
    ThemeMode, ALL_THEMES,
};
use crate::win_sys::{
    apply_window_backdrop, generate_unique_hex, is_admin, is_windows_11,
    now_timestamp_str, open_url_in_browser, pick_table_file_dialog, relaunch_as_admin,
    save_text_file_dialog, trim_process_memory,
};

const APP_ICON_64_ZLIB: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/app_icon_64.rgba.zz"));

pub fn decode_app_icon_64_rgba() -> Vec<u8> {
    miniz_oxide::inflate::decompress_to_vec_zlib(APP_ICON_64_ZLIB)
        .ok()
        .filter(|v| v.len() == 64 * 64 * 4)
        .unwrap_or_else(|| vec![0u8; 64 * 64 * 4])
}

fn spawn_worker<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    spawn_worker_with_stack(2 * 1024 * 1024, f);
}

/// 对话框 / xlsx 解析等重型任务使用更大的栈。
fn spawn_heavy_worker<F>(f: F)
where
    F: FnOnce() + Send + 'static,
{
    spawn_worker_with_stack(4 * 1024 * 1024, f);
}

fn spawn_worker_with_stack<F>(stack: usize, f: F)
where
    F: FnOnce() + Send + 'static,
{
    // 线程创建失败时 closure 会被消耗，因此用共享槽保存，失败后在当前线程内联执行，
    // 保证 worker 最终一定会发送完成事件，busy 标志得以复位。
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(f)));
    let slot_t = slot.clone();
    let spawned = thread::Builder::new().stack_size(stack).spawn(move || {
        let job = slot_t.lock().ok().and_then(|mut g| g.take());
        if let Some(job) = job {
            job();
        }
    });
    if spawned.is_err() {
        let job = slot.lock().ok().and_then(|mut g| g.take());
        if let Some(job) = job {
            job();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BtnKind {
    Primary,
    Secondary,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModalIcon {
    Ok,
    Warn,
    Err,
    Info,
}

#[derive(Debug, Clone)]
enum ConfirmAction {
    DeleteSingleDns { id: String, name: String },
    DeleteBatchDns { ids: Vec<String> },
    ClearImportedDns { count: usize },
    ElevateForPending(PendingAction),
    ElevateOnly,
    SystemNetworkReset,
}

#[derive(Debug, Clone)]
struct ModalDialog {
    title: String,
    message: String,
    icon: ModalIcon,
    confirm_action: Option<ConfirmAction>,
    link_url: Option<String>,
    just_opened: bool,
    pretranslated: bool,
}

struct ElevateHandover {
    token_file: PathBuf,
    started_at: Instant,
    window_hidden: bool,
}

#[derive(Debug, Clone)]
struct PingTarget {
    key: String,
    label: String,
    primary: String,
    secondary: String,
}

#[derive(Debug, Clone)]
struct PingGroupSummary {
    key: String,
    label: String,
    p_ip: String,
    s_ip: String,
    p_badge: String,
    s_badge: String,
    p_ok: bool,
    p_ms: Option<f64>,
}

enum AppEvent {
    Log(String, LogTag),
    NetworkRefreshed {
        seq: u64,
        silent: bool,
        adapters: Vec<NetworkInfo>,
        fallback: NetworkInfo,
    },
    FlushDnsFinished {
        ok: bool,
        msg: String,
    },
    SwitchStaticFinished {
        ok: bool,
        label: String,
        msg: String,
    },
    RestoreDhcpFinished {
        ok: bool,
        msg: String,
    },
    SystemResetFinished {
        ok: bool,
        msg: String,
    },
    AdapterIpv6Toggled {
        ok: bool,
        enable: bool,
        msg: String,
    },
    PingRowUpdated {
        gen: u64,
        key: String,
        badge: PingBadge,
    },
    PingAllFinished {
        gen: u64,
        log_msg: String,
        tag: LogTag,
        auto_switch: bool,
        fastest: Option<(String, String, f64)>,
    },
    DiagnoseFinished {
        results: Vec<(String, Result<(Vec<String>, f64, String), String>)>,
    },
    LogExported {
        ok: bool,
        msg: String,
    },
    ImportFilePicked {
        path: Option<PathBuf>,
        parsed: Option<Result<(Vec<ImportedDnsRow>, usize), String>>,
    },
}

pub struct DnsSwitcherApp {
    logo_texture: TextureHandle,

    theme_mode: ThemeMode,
    theme_menu_open: bool,
    theme_btn_rect: Option<Rect>,

    lang: Lang,
    lang_menu_open: bool,
    lang_btn_rect: Option<Rect>,

    is_admin_mode: bool,
    is_win11: bool,
    busy: bool,
    import_dialog_open: bool,

    // 多网卡与网络状态卡片字段
    adapters: Vec<NetworkInfo>,
    selected_adapter_if_index: Option<u32>,
    adapter_menu_open: bool,
    adapter_btn_rect: Option<Rect>,
    net_connected_flag: Option<bool>,
    net_connected: String,
    net_adapter: String,
    net_dns_mode: String,
    net_primary: String,
    net_secondary: String,
    net_ipv6_mode: String,
    net_ipv6_primary: String,
    net_ipv6_secondary: String,
    refresh_seq: u64,
    refresh_inflight: usize,

    // DNS 列表状态与 IPv6/DoH 开关
    presets: Vec<DnsEntry>,
    imported_dns: Vec<DnsEntry>,
    checked_dns_ids: HashSet<String>,
    selected_dns: String,
    custom_dns_input: String,
    sync_ipv6: bool,
    enable_win11_doh: bool,
    ping_badges: HashMap<String, PingBadge>,
    ping_gen: u64,

    // 轻量 DNS 诊断工具
    diag_domain_input: String,
    diag_inflight: bool,

    // 手工添加多组 DNS & 自定义测速超时与定时自动择优
    add_dns_name: String,
    add_dns_primary: String,
    add_dns_secondary: String,
    add_dns_batch: String,
    add_dns_batch_mode: bool,
    ping_timeout_input: String,
    auto_opt_enabled: bool,
    auto_opt_interval_input: String,
    next_auto_opt_at: Option<Instant>,
    auto_opt_ping_pending: bool,
    auto_opt_switch_pending: bool,
    auto_opt_success_count: u32,
    auto_opt_fail_count: u32,

    // 执行结果日志与独立弹窗
    log_records: Vec<LogRecord>,
    log_dirty_scroll: bool,
    log_modal_open: bool,
    export_dialog_open: bool,

    // 模态弹窗 & 提权交接
    modal: Option<ModalDialog>,
    modal_queue: VecDeque<ModalDialog>,
    modal_seq: u64,
    pending_startup_action: Option<(Instant, PendingAction)>,
    elevate_handover: Option<ElevateHandover>,

    // 原生 DWM 亚克力背景同步 & 低内存冷页回收调度
    backdrop_synced_theme: Option<ThemeMode>,
    backdrop_retry_left: u8,
    next_mem_trim_at: Option<Instant>,

    // 窗口首次定位：进程启动（含提权重启后的新进程）后自动居中一次
    window_centered: bool,
    was_minimized: bool,

    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
}

impl DnsSwitcherApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        pending_action: Option<PendingAction>,
        icon_rgba64: Vec<u8>,
    ) -> Self {
        let (mut theme_mode, mut lang) = load_saved_theme_and_lang();
        if let Some(ref pa) = pending_action {
            if let Some(ref t) = pa.theme {
                if !t.trim().is_empty() {
                    theme_mode = ThemeMode::from_code(t);
                }
            }
            if let Some(ref l) = pa.lang {
                if !l.trim().is_empty() {
                    lang = Lang::from_code(l);
                }
            }
        }
        // 液态玻璃仅在 Windows 11 上提供，其它系统启动时自动回退为默认深色主题。
        if !is_windows_11() && theme_mode == ThemeMode::LiquidGlass {
            theme_mode = ThemeMode::Dark;
        }
        if pending_action.is_some() {
            save_prefs(theme_mode, lang);
        }
        install_unified_ui_font(&cc.egui_ctx);

        let pal = palette(theme_mode);
        apply_theme_to_egui(&cc.egui_ctx, pal);
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Title(tr("玖九 DNS 切换工具", lang)));

        let color_img = egui::ColorImage::from_rgba_unmultiplied([64, 64], &icon_rgba64);
        drop(icon_rgba64);
        let logo_texture =
            cc.egui_ctx
                .load_texture("dns_switcher_brand_icon", color_img, TextureOptions::LINEAR);

        let (tx, rx) = mpsc::channel();

        let presets = preset_dns_list_for_lang(lang);
        let imported_dns = load_imported_dns();
        let mut ping_badges = HashMap::with_capacity(presets.len() + imported_dns.len() + 1);
        for item in presets.iter().chain(imported_dns.iter()) {
            ping_badges.insert(item.id.clone(), PingBadge::default());
        }
        ping_badges.insert("custom".to_string(), PingBadge::default());

        let is_admin_mode = is_admin();
        let is_win11 = is_windows_11();

        let restored_adapter = pending_action.as_ref().and_then(|p| p.adapter_if_index);
        let default_choice = presets
            .first()
            .map(|e| e.id.clone())
            .unwrap_or_else(|| "custom".to_string());
        let restored_choice = pending_action
            .as_ref()
            .and_then(|p| p.choice.clone())
            .filter(|c| c == "custom" || presets.iter().chain(imported_dns.iter()).any(|i| &i.id == c))
            .unwrap_or(default_choice);
        let restored_custom = pending_action
            .as_ref()
            .and_then(|p| p.custom_raw.clone())
            .unwrap_or_else(|| "1.1.1.1,1.0.0.1".to_string());
        let restored_sync_ipv6 = pending_action
            .as_ref()
            .and_then(|p| p.sync_ipv6)
            .unwrap_or(false);
        let restored_doh = pending_action
            .as_ref()
            .and_then(|p| p.enable_win11_doh)
            .unwrap_or(false)
            && is_win11;
        let restored_diag = pending_action
            .as_ref()
            .and_then(|p| p.diag_domain.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "google.com;github.com".to_string());
        let restored_ping_timeout = pending_action
            .as_ref()
            .and_then(|p| p.ping_timeout.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "1.2".to_string());
        let restored_auto_opt = pending_action
            .as_ref()
            .and_then(|p| p.auto_opt)
            .unwrap_or(false);
        let restored_auto_opt_interval = pending_action
            .as_ref()
            .and_then(|p| p.auto_opt_interval.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "30".to_string());

        let mut app = Self {
            logo_texture,
            theme_mode,
            theme_menu_open: false,
            theme_btn_rect: None,
            lang,
            lang_menu_open: false,
            lang_btn_rect: None,
            is_admin_mode,
            is_win11,
            busy: false,
            import_dialog_open: false,
            adapters: Vec::new(),
            selected_adapter_if_index: restored_adapter,
            adapter_menu_open: false,
            adapter_btn_rect: None,
            net_connected_flag: None,
            net_connected: "检测中...".to_string(),
            net_adapter: "-".to_string(),
            net_dns_mode: "-".to_string(),
            net_primary: "-".to_string(),
            net_secondary: "-".to_string(),
            net_ipv6_mode: "-".to_string(),
            net_ipv6_primary: "-".to_string(),
            net_ipv6_secondary: "-".to_string(),
            refresh_seq: 0,
            refresh_inflight: 0,
            presets,
            imported_dns,
            checked_dns_ids: HashSet::new(),
            selected_dns: restored_choice,
            custom_dns_input: restored_custom,
            sync_ipv6: restored_sync_ipv6,
            enable_win11_doh: restored_doh,
            ping_badges,
            ping_gen: 0,
            diag_domain_input: restored_diag,
            diag_inflight: false,
            add_dns_name: String::new(),
            add_dns_primary: String::new(),
            add_dns_secondary: String::new(),
            add_dns_batch: String::new(),
            add_dns_batch_mode: false,
            ping_timeout_input: restored_ping_timeout,
            auto_opt_enabled: restored_auto_opt,
            auto_opt_interval_input: restored_auto_opt_interval,
            next_auto_opt_at: None,
            auto_opt_ping_pending: false,
            auto_opt_switch_pending: false,
            auto_opt_success_count: 0,
            auto_opt_fail_count: 0,
            log_records: Vec::with_capacity(8),
            log_dirty_scroll: false,
            log_modal_open: false,
            export_dialog_open: false,
            modal: None,
            modal_queue: VecDeque::new(),
            modal_seq: 0,
            pending_startup_action: pending_action
                .map(|act| (Instant::now() + Duration::from_millis(400), act)),
            elevate_handover: None,
            backdrop_synced_theme: None,
            backdrop_retry_left: 12,
            next_mem_trim_at: Some(Instant::now() + Duration::from_millis(650)),
            window_centered: false,
            was_minimized: false,
            tx,
            rx,
        };

        app.append_log(
            format!(
                "玖九 DNS 切换工具已就绪（当前为【{}】，点击右上角主题按钮可切换外观）。",
                theme_mode.label_key()
            ),
            LogTag::Info,
        );
        if is_admin_mode {
            app.append_log(
                "当前处于管理员权限模式，可直接修改网卡 DNS 与刷新系统缓存。",
                LogTag::Ok,
            );
        } else {
            app.append_log(
                "当前为标准用户模式：Ping 测速与刷新缓存可直接执行；修改网卡 DNS 时按需请求一次管理员授权。",
                LogTag::Warn,
            );
        }

        app.refresh_network_status(&cc.egui_ctx, true);
        app
    }

    fn all_dns_items(&self) -> impl Iterator<Item = &DnsEntry> {
        self.presets.iter().chain(self.imported_dns.iter())
    }

    fn sync_ping_badge_keys(&mut self) {
        let mut valid_ids: HashSet<&str> =
            HashSet::with_capacity(self.presets.len() + self.imported_dns.len() + 1);
        valid_ids.insert("custom");
        for item in self.presets.iter().chain(self.imported_dns.iter()) {
            valid_ids.insert(item.id.as_str());
        }
        self.ping_badges.retain(|k, _| valid_ids.contains(k.as_str()));
        for item in self.presets.iter().chain(self.imported_dns.iter()) {
            if !self.ping_badges.contains_key(&item.id) {
                self.ping_badges.insert(item.id.clone(), PingBadge::default());
            }
        }
        self.ping_badges.shrink_to_fit();
    }

    fn append_log(&mut self, message: impl Into<String>, tag: LogTag) {
        let ts = now_timestamp_str();
        let raw = message.into();
        self.log_records.push(LogRecord {
            timestamp: ts,
            raw_message: raw,
            tag,
        });
        if self.log_records.len() > 200 {
            self.log_records.drain(0..50);
            self.log_records.shrink_to_fit();
        }
        self.log_dirty_scroll = true;
    }

    fn schedule_memory_trim(&mut self, delay_ms: u64) {
        self.next_mem_trim_at = Some(Instant::now() + Duration::from_millis(delay_ms));
    }

    fn push_modal(&mut self, dlg: ModalDialog) {
        if self.modal.is_none() {
            self.modal_seq = self.modal_seq.wrapping_add(1);
            self.modal = Some(dlg);
        } else {
            self.modal_queue.push_back(dlg);
        }
    }

    fn close_current_modal(&mut self) {
        self.modal = self.modal_queue.pop_front();
        if self.modal.is_some() {
            self.modal_seq = self.modal_seq.wrapping_add(1);
        }
    }

    fn default_preset_id(&self) -> String {
        self.presets
            .first()
            .map(|e| e.id.clone())
            .unwrap_or_else(|| "google".to_string())
    }

    fn persist_imported_dns(&mut self) {
        if let Err(err) = save_imported_dns(&self.imported_dns) {
            self.append_log(format!("保存自定义 DNS 配置失败：{err}"), LogTag::Err);
        }
    }

    fn show_about_modal(&mut self) {
        let body = tr_args(
            "产品名称：玖九 DNS 切换工具\n当前版本：v{v}（文件版本 {fv}）\n运行架构：Windows x64 原生轻量版\n版权信息：{c}\n项目名称：{p}",
            &[
                ("v", APP_VERSION),
                ("fv", APP_FILE_VERSION),
                ("c", APP_COPYRIGHT),
                ("p", APP_PROJECT_NAME),
            ],
            self.lang,
        );
        self.push_modal(ModalDialog {
            title: "关于软件".to_string(),
            message: body,
            icon: ModalIcon::Info,
            confirm_action: None,
            link_url: Some(APP_GITHUB_URL.to_string()),
            just_opened: true,
            pretranslated: true,
        });
    }

    fn clear_logs(&mut self) {
        self.log_records.clear();
        self.log_records.shrink_to_fit();
        self.append_log("已清空执行结果记录。", LogTag::Info);
    }

    fn show_info_modal(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        icon: ModalIcon,
    ) {
        self.push_modal(ModalDialog {
            title: title.into(),
            message: message.into(),
            icon,
            confirm_action: None,
            link_url: None,
            just_opened: true,
            pretranslated: false,
        });
    }

    fn show_confirm_modal(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        icon: ModalIcon,
        action: ConfirmAction,
    ) {
        self.push_modal(ModalDialog {
            title: title.into(),
            message: message.into(),
            icon,
            confirm_action: Some(action),
            link_url: None,
            just_opened: true,
            pretranslated: false,
        });
    }

    fn begin_task(&mut self) -> bool {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return false;
        }
        self.busy = true;
        self.adapter_menu_open = false;
        true
    }

    fn end_task(&mut self) {
        self.busy = false;
    }

    fn set_theme(&mut self, ctx: &egui::Context, new_mode: ThemeMode) {
        // 液态玻璃仅在 Windows 11 上支持，其它系统禁止切换。
        if !is_windows_11() && new_mode == ThemeMode::LiquidGlass {
            return;
        }
        if new_mode == self.theme_mode {
            return;
        }
        self.theme_mode = new_mode;
        self.backdrop_synced_theme = None;
        self.backdrop_retry_left = 8;
        let pal = palette(self.theme_mode);
        save_prefs(self.theme_mode, self.lang);
        apply_theme_to_egui(ctx, pal);
        if apply_window_backdrop(pal.is_glass, pal.is_dark) {
            self.backdrop_synced_theme = Some(self.theme_mode);
        }
        self.schedule_memory_trim(800);
        self.append_log(
            format!("已切换至【{}】。", new_mode.label_key()),
            LogTag::Info,
        );
    }

    fn set_language(&mut self, ctx: &egui::Context, new_lang: Lang) {
        if new_lang == self.lang {
            return;
        }
        self.lang = new_lang;
        // 递增测速代次，丢弃语言切换前仍在飞行的旧测速结果
        self.ping_gen = self.ping_gen.wrapping_add(1);
        // 按语言自动切换对应国家/地区的免费公共 DNS 预设列表
        self.presets = preset_dns_list_for_lang(new_lang);
        let sel_valid = self.selected_dns == "custom"
            || self
                .presets
                .iter()
                .chain(self.imported_dns.iter())
                .any(|e| e.id == self.selected_dns);
        if !sel_valid {
            self.selected_dns = self
                .presets
                .first()
                .map(|e| e.id.clone())
                .unwrap_or_else(|| "custom".to_string());
        }
        self.sync_ping_badge_keys();
        save_prefs(self.theme_mode, self.lang);
        self.schedule_memory_trim(400);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(tr("玖九 DNS 切换工具", self.lang)));
        self.append_log(
            format!("已切换语言：{}。", new_lang.display_name()),
            LogTag::Info,
        );
    }

    // ==================== 异步业务动作 ====================

    fn refresh_network_status(&mut self, ctx: &egui::Context, silent: bool) {
        self.refresh_seq += 1;
        let my_seq = self.refresh_seq;
        self.refresh_inflight += 1;

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        spawn_worker(move || {
            let adapters = list_active_adapters();
            let fallback = adapters
                .first()
                .cloned()
                .unwrap_or_else(get_active_network_info);
            let _ = tx.send(AppEvent::NetworkRefreshed {
                seq: my_seq,
                silent,
                adapters,
                fallback,
            });
            ctx_clone.request_repaint();
        });
    }

    fn apply_adapter_info_to_ui(&mut self, info: &NetworkInfo) {
        if !info.connected {
            self.net_connected_flag = Some(false);
            self.net_connected = "未连接".to_string();
            self.net_adapter = info.adapter_display.clone();
            self.net_dns_mode = info.dns_mode.clone();
            self.net_primary = "-".to_string();
            self.net_secondary = "-".to_string();
            self.net_ipv6_mode = "-".to_string();
            self.net_ipv6_primary = "-".to_string();
            self.net_ipv6_secondary = "-".to_string();
        } else {
            self.net_connected_flag = Some(true);
            self.net_connected = "已连接".to_string();
            self.net_adapter = info.adapter_display.clone();
            self.net_dns_mode = info.dns_mode.clone();
            self.net_primary = info.primary_dns.clone();
            self.net_secondary = info.secondary_dns.clone();
            self.net_ipv6_mode = info.ipv6_dns_mode.clone();
            self.net_ipv6_primary = info.ipv6_primary_dns.clone();
            self.net_ipv6_secondary = info.ipv6_secondary_dns.clone();
        }
    }

    fn get_target_dns_config(&self) -> Result<(String, String, String), String> {
        if self.selected_dns == "custom" {
            let (pri, sec) = match parse_custom_dns_input(&self.custom_dns_input) {
                Ok((p, s)) => (p, s.unwrap_or_default()),
                Err(e) => return Err(e),
            };
            return Ok(("自定义 DNS".to_string(), pri, sec));
        }

        for item in self.all_dns_items() {
            if item.id == self.selected_dns {
                return Ok((
                    item.name.clone(),
                    item.primary.clone(),
                    item.secondary.clone(),
                ));
            }
        }
        Err("未选择有效的 DNS 方案。".to_string())
    }

    fn make_pending_action(
        &self,
        action: &str,
        choice: Option<String>,
        custom_raw: Option<String>,
    ) -> PendingAction {
        PendingAction {
            action: action.to_string(),
            choice,
            custom_raw,
            lang: Some(self.lang.code().to_string()),
            theme: Some(self.theme_mode.code().to_string()),
            adapter_if_index: self.selected_adapter_if_index,
            sync_ipv6: Some(self.sync_ipv6),
            enable_win11_doh: Some(self.enable_win11_doh),
            diag_domain: Some(self.diag_domain_input.clone()),
            ping_timeout: Some(self.ping_timeout_input.clone()),
            auto_opt: Some(self.auto_opt_enabled),
            auto_opt_interval: Some(self.auto_opt_interval_input.clone()),
            config_dir: Some(app_config_dir().to_string_lossy().to_string()),
        }
    }

    fn launch_elevated(&mut self, mut payload: PendingAction, fail_msg: &str) {
        // 确保提权重启前完整携带并持久化当前语言、主题、网卡及开关状态
        save_prefs(self.theme_mode, self.lang);
        payload.lang = Some(self.lang.code().to_string());
        payload.theme = Some(self.theme_mode.code().to_string());
        payload.adapter_if_index = self.selected_adapter_if_index;
        payload.sync_ipv6 = Some(self.sync_ipv6);
        payload.enable_win11_doh = Some(self.enable_win11_doh);
        payload.diag_domain = Some(self.diag_domain_input.clone());
        payload.ping_timeout = Some(self.ping_timeout_input.clone());
        payload.auto_opt = Some(self.auto_opt_enabled);
        payload.auto_opt_interval = Some(self.auto_opt_interval_input.clone());
        payload.config_dir = Some(app_config_dir().to_string_lossy().to_string());

        let token_file = env::temp_dir().join(format!(
            "dns_switcher_pending_{}.json",
            generate_unique_hex(20)
        ));
        let json_str = payload.to_json_string();
        if let Err(e) = fs::write(&token_file, json_str) {
            let msg = format!("无法写入提权交接文件（{e}），本次操作未执行。");
            self.append_log(&msg, LogTag::Err);
            self.show_info_modal("提权失败", msg, ModalIcon::Err);
            return;
        }

        self.append_log(
            "正在请求一次 UAC 管理员授权，请在系统弹窗中点击「是」...",
            LogTag::Warn,
        );
        let token_arg = token_file.to_string_lossy().to_string();
        if relaunch_as_admin(&["--pending-action", &token_arg]) {
            self.elevate_handover = Some(ElevateHandover {
                token_file,
                started_at: Instant::now(),
                window_hidden: false,
            });
        } else {
            let _ = fs::remove_file(&token_file);
            self.append_log(fail_msg, LogTag::Err);
        }
    }

    fn execute_pending_action(&mut self, ctx: &egui::Context, payload: PendingAction) {
        match payload.action.as_str() {
            "switch_static" => {
                let mut choice = payload.choice.unwrap_or_else(|| "custom".to_string());
                let valid_exists =
                    choice == "custom" || self.all_dns_items().any(|item| item.id == choice);
                if !valid_exists {
                    choice = "google".to_string();
                }
                if let Some(raw) = payload.custom_raw {
                    self.custom_dns_input = raw;
                }
                self.selected_dns = choice;
                self.append_log(
                    "管理员授权已完成，正在继续执行「一键切换到所选」...",
                    LogTag::Ok,
                );
                self.perform_switch_static_now(ctx);
            }
            "restore_dhcp" => {
                self.append_log(
                    "管理员授权已完成，正在继续执行「恢复自动获取DNS」...",
                    LogTag::Ok,
                );
                self.perform_restore_dhcp_now(ctx);
            }
            "system_network_reset" => {
                self.append_log(
                    "管理员授权已完成，正在继续执行「系统网络重置」...",
                    LogTag::Ok,
                );
                self.perform_system_network_reset_now(ctx);
            }
            "toggle_adapter_ipv6" => {
                let enable = payload.choice.as_deref() == Some("enable");
                let act_txt = if enable { "开启网卡 IPv6" } else { "关闭网卡 IPv6" };
                self.append_log(
                    format!("管理员授权已完成，正在继续执行「{act_txt}」..."),
                    LogTag::Ok,
                );
                self.perform_toggle_adapter_ipv6_now(ctx, enable);
            }
            "elevate_only" => {
                self.append_log("已成功切换为管理员身份运行。", LogTag::Ok);
            }
            _ => {}
        }
    }

    fn on_elevate_once(&mut self) {
        if is_admin() {
            self.is_admin_mode = true;
            self.append_log("当前已经是以管理员身份运行，无需再次提权。", LogTag::Ok);
            return;
        }
        self.show_confirm_modal(
            "切换管理员身份",
            "切换管理员身份将会重启软件，是否确认继续？",
            ModalIcon::Warn,
            ConfirmAction::ElevateOnly,
        );
    }

    fn on_toggle_adapter_ipv6(&mut self, ctx: &egui::Context, enable: bool) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if !is_admin() {
            let act_txt = if enable { "开启网卡 IPv6" } else { "关闭网卡 IPv6" };
            let payload = self.make_pending_action(
                "toggle_adapter_ipv6",
                Some(if enable { "enable" } else { "disable" }.to_string()),
                None,
            );
            self.show_confirm_modal(
                "需要管理员权限",
                format!(
                    "执行「{act_txt}」需要管理员权限，程序将请求一次 UAC 授权并自动完成操作，是否继续？"
                ),
                ModalIcon::Warn,
                ConfirmAction::ElevateForPending(payload),
            );
            return;
        }
        self.is_admin_mode = true;
        self.perform_toggle_adapter_ipv6_now(ctx, enable);
    }

    fn perform_toggle_adapter_ipv6_now(&mut self, ctx: &egui::Context, enable: bool) {
        if !self.begin_task() {
            return;
        }
        let act_txt = if enable { "开启" } else { "关闭" };
        self.append_log(
            format!("正在{act_txt}当前网卡的 Internet 协议版本 6 (TCP/IPv6)..."),
            LogTag::Info,
        );

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let preferred_if = self.selected_adapter_if_index;
        spawn_worker(move || {
            let (ok, msg) = match resolve_target_adapter_by_index(preferred_if) {
                Err(adapter_err) => {
                    let _ = tx.send(AppEvent::Log(
                        format!("{act_txt}网卡 IPv6 失败：{adapter_err}"),
                        LogTag::Err,
                    ));
                    (false, adapter_err)
                }
                Ok(info) => {
                    let (ok, msg) = set_adapter_ipv6_enabled(&info.interface_alias, enable);
                    let _ = tx.send(AppEvent::Log(
                        msg.clone(),
                        if ok { LogTag::Ok } else { LogTag::Err },
                    ));
                    (ok, msg)
                }
            };
            let _ = tx.send(AppEvent::AdapterIpv6Toggled { ok, enable, msg });
            ctx_clone.request_repaint();
        });
    }

    fn on_flush_dns_only(&mut self, ctx: &egui::Context) {
        if !self.begin_task() {
            return;
        }
        self.append_log("正在刷新本机 DNS 缓存...", LogTag::Info);

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        spawn_worker(move || {
            let (ok, msg) = flush_dns_cache();
            let _ = tx.send(AppEvent::FlushDnsFinished { ok, msg });
            ctx_clone.request_repaint();
        });
    }

    fn on_switch_selected(&mut self, ctx: &egui::Context) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if let Err(err) = self.get_target_dns_config() {
            self.append_log(format!("参数校验未通过：{err}"), LogTag::Err);
            self.show_info_modal("DNS 参数提示", err, ModalIcon::Warn);
            return;
        }

        if !is_admin() {
            let payload = self.make_pending_action(
                "switch_static",
                Some(self.selected_dns.clone()),
                Some(self.custom_dns_input.clone()),
            );
            self.show_confirm_modal(
                "需要管理员权限",
                "修改网卡 DNS 需要管理员权限。\n切换管理员身份将会重启软件，是否继续？",
                ModalIcon::Warn,
                ConfirmAction::ElevateForPending(payload),
            );
            return;
        }

        self.perform_switch_static_now(ctx);
    }

    fn perform_switch_static_now(&mut self, ctx: &egui::Context) {
        let (label, primary, secondary) = match self.get_target_dns_config() {
            Ok(cfg) => cfg,
            Err(err) => {
                self.append_log(format!("切换中止：{err}"), LogTag::Err);
                self.show_info_modal("DNS 切换中止", err, ModalIcon::Err);
                return;
            }
        };

        if !self.begin_task() {
            return;
        }
        self.append_log(format!("正在切换到【{label}】..."), LogTag::Info);

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let preferred_if = self.selected_adapter_if_index;
        let sync_ipv6 = self.sync_ipv6;
        let enable_doh = self.enable_win11_doh && self.is_win11;
        let entry_meta = self
            .all_dns_items()
            .find(|e| e.id == self.selected_dns)
            .map(|e| {
                (
                    e.ipv6_primary.clone(),
                    e.ipv6_secondary.clone(),
                    e.doh_template.clone(),
                )
            });
        spawn_worker(move || {
            let (ok, msg) = match resolve_target_adapter_by_index(preferred_if) {
                Err(adapter_err) => {
                    let _ = tx.send(AppEvent::Log(
                        format!("切换失败：{adapter_err}"),
                        LogTag::Err,
                    ));
                    (false, adapter_err)
                }
                Ok(info) => {
                    let alias = &info.interface_alias;
                    let adapter = &info.adapter_display;
                    let (res_ok, mut res_msg) =
                        apply_dns_static(alias, &primary, &secondary, info.if_index);
                    if res_ok {
                        let (fallback_v6, fallback_doh) = preset_ipv6_and_doh(&primary);
                        let v6_pair_owned: Option<(String, String)> = entry_meta
                            .as_ref()
                            .filter(|(p6, _, _)| !p6.is_empty())
                            .map(|(p6, s6, _)| (p6.clone(), s6.clone()))
                            .or_else(|| {
                                fallback_v6.map(|(p6, s6)| (p6.to_string(), s6.to_string()))
                            });
                        let doh_tpl_owned: Option<String> = entry_meta
                            .as_ref()
                            .filter(|(_, _, d)| !d.is_empty())
                            .map(|(_, _, d)| d.clone())
                            .or_else(|| fallback_doh.map(|d| d.to_string()));
                        if sync_ipv6 {
                            if let Some((v6_p, v6_s)) = v6_pair_owned.as_ref() {
                                let (v6_ok, v6_msg) = apply_ipv6_dns_static(
                                    alias,
                                    v6_p,
                                    v6_s,
                                    info.ipv6_if_index.or(info.if_index),
                                );
                                let _ = tx.send(AppEvent::Log(
                                    v6_msg.clone(),
                                    if v6_ok { LogTag::Ok } else { LogTag::Warn },
                                ));
                                if v6_ok {
                                    res_msg.push_str(&format!("\n{v6_msg}"));
                                }
                            }
                        }
                        if enable_doh {
                            if let Some(tpl) = doh_tpl_owned.as_deref() {
                                let (doh_ok, doh_msg) = apply_win11_doh_template(&primary, tpl);
                                let _ = tx.send(AppEvent::Log(
                                    doh_msg.clone(),
                                    if doh_ok { LogTag::Ok } else { LogTag::Warn },
                                ));
                                if doh_ok {
                                    res_msg.push_str(&format!("\n{doh_msg}"));
                                }
                                if !secondary.is_empty() && is_valid_ipv4(&secondary) {
                                    let _ = apply_win11_doh_template(&secondary, tpl);
                                }
                            } else {
                                let _ = tx.send(AppEvent::Log(
                                    format!("提示：{primary} 暂无内置 DoH 模板，已跳过 Win11 DoH 加密规则。"),
                                    LogTag::Info,
                                ));
                            }
                        }
                        let _ = tx.send(AppEvent::Log(
                            format!("切换成功 [{adapter}] -> {label}：{res_msg}"),
                            LogTag::Ok,
                        ));
                    } else {
                        let _ = tx.send(AppEvent::Log(
                            format!("切换失败 [{adapter}]：{res_msg}"),
                            LogTag::Err,
                        ));
                    }
                    (res_ok, res_msg)
                }
            };
            let _ = tx.send(AppEvent::SwitchStaticFinished { ok, label, msg });
            ctx_clone.request_repaint();
        });
    }

    fn on_restore_dhcp(&mut self, ctx: &egui::Context) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if !is_admin() {
            let payload = self.make_pending_action("restore_dhcp", None, None);
            self.show_confirm_modal(
                "需要管理员权限",
                "修改网卡 DNS 需要管理员权限。\n切换管理员身份将会重启软件，是否继续？",
                ModalIcon::Warn,
                ConfirmAction::ElevateForPending(payload),
            );
            return;
        }
        self.perform_restore_dhcp_now(ctx);
    }

    fn perform_restore_dhcp_now(&mut self, ctx: &egui::Context) {
        if !self.begin_task() {
            return;
        }
        self.append_log("正在恢复自动获取 DNS（DHCP）...", LogTag::Info);

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let preferred_if = self.selected_adapter_if_index;
        let sync_ipv6 = self.sync_ipv6;
        spawn_worker(move || {
            let (ok, full_msg) = match resolve_target_adapter_by_index(preferred_if) {
                Err(adapter_err) => {
                    let _ = tx.send(AppEvent::Log(
                        format!("恢复失败：{adapter_err}"),
                        LogTag::Err,
                    ));
                    (false, adapter_err)
                }
                Ok(info) => {
                    let alias = &info.interface_alias;
                    let adapter = &info.adapter_display;
                    let (res_ok, res_msg) = apply_dns_dhcp(alias, info.if_index);
                    if res_ok {
                        let mut v6_note = String::new();
                        if sync_ipv6 {
                            let (v6_ok, v6_msg) = apply_ipv6_dns_dhcp(
                                alias,
                                info.ipv6_if_index.or(info.if_index),
                            );
                            if v6_ok {
                                v6_note = format!("，{v6_msg}");
                            }
                        }
                        if is_windows_11() {
                            for prev_ip in [
                                info.primary_dns.as_str(),
                                info.secondary_dns.as_str(),
                                info.ipv6_primary_dns.as_str(),
                                info.ipv6_secondary_dns.as_str(),
                            ] {
                                let _ = remove_win11_doh_template(prev_ip);
                            }
                        }
                        let (flush_ok, flush_msg) = flush_dns_cache();
                        let flush_txt = if flush_ok {
                            "并已自动刷新 DNS 缓存".to_string()
                        } else {
                            format!("（自动刷新 DNS 缓存提示：{flush_msg}）")
                        };
                        let msg = format!(
                            "已将【{adapter}】切换回自动获取 DNS（DHCP）{v6_note}，{flush_txt}。"
                        );
                        let _ = tx.send(AppEvent::Log(format!("恢复成功：{msg}"), LogTag::Ok));
                        (true, msg)
                    } else {
                        let _ = tx.send(AppEvent::Log(
                            format!("恢复失败 [{adapter}]：{res_msg}"),
                            LogTag::Err,
                        ));
                        (false, res_msg)
                    }
                }
            };
            let _ = tx.send(AppEvent::RestoreDhcpFinished { ok, msg: full_msg });
            ctx_clone.request_repaint();
        });
    }

    fn on_system_network_reset(&mut self) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if !is_admin() {
            let payload = self.make_pending_action("system_network_reset", None, None);
            self.show_confirm_modal(
                "系统网络重置提示",
                "该功能需以管理员身份运行才可使用。\n切换管理员身份将会重启软件，是否继续？",
                ModalIcon::Warn,
                ConfirmAction::ElevateForPending(payload),
            );
            return;
        }
        self.show_confirm_modal(
            "系统网络重置提示",
            "该功能需以管理员身份运行才可使用。\n确认立即执行系统网络重置（清空代理残留、修复网络底层、清空 DNS 缓存）吗？",
            ModalIcon::Warn,
            ConfirmAction::SystemNetworkReset,
        );
    }

    fn perform_system_network_reset_now(&mut self, ctx: &egui::Context) {
        if !self.begin_task() {
            return;
        }
        self.append_log(
            "正在执行系统网络重置（清空代理残留、修复网络底层、清空 DNS 缓存）...",
            LogTag::Warn,
        );
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        spawn_worker(move || {
            let (ok, msg) = reset_system_network();
            let _ = tx.send(AppEvent::SystemResetFinished { ok, msg });
            ctx_clone.request_repaint();
        });
    }

    fn on_diagnose_domain(&mut self, ctx: &egui::Context) {
        if self.diag_inflight {
            return;
        }
        let raw = self.diag_domain_input.trim().to_string();
        if raw.is_empty() {
            self.append_log("请输入要验证解析的域名（例如：google.com）。", LogTag::Warn);
            return;
        }
        let active_dns = if is_valid_ipv4(&self.net_primary) {
            Some(self.net_primary.clone())
        } else {
            None
        };
        let timeout_ms = self.effective_ping_timeout_ms().max(1200);
        self.diag_inflight = true;
        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let allow_cn_semi = matches!(self.lang, Lang::ZhCn | Lang::ZhTw);
        spawn_worker(move || {
            let results =
                diagnose_multi_targets(&raw, active_dns.as_deref(), timeout_ms, allow_cn_semi);
            let _ = tx.send(AppEvent::DiagnoseFinished { results });
            ctx_clone.request_repaint();
        });
    }

    fn on_ping_all_dns(&mut self, ctx: &egui::Context) {
        self.on_ping_all_dns_impl(ctx, false);
    }

    fn on_ping_and_switch_fastest(&mut self, ctx: &egui::Context) {
        self.on_ping_all_dns_impl(ctx, true);
    }

    fn on_ping_all_dns_impl(&mut self, ctx: &egui::Context, auto_switch: bool) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }

        if self.selected_dns == "custom" {
            self.selected_dns = self.default_preset_id();
        }
        let targets: Vec<PingTarget> = self
            .all_dns_items()
            .map(|item| PingTarget {
                key: item.id.clone(),
                label: item.name.clone(),
                primary: item.primary.clone(),
                secondary: item.secondary.clone(),
            })
            .collect();

        if !self.begin_task() {
            return;
        }
        self.ping_gen = self.ping_gen.wrapping_add(1);
        let cur_gen = self.ping_gen;

        for t in &targets {
            self.ping_badges.insert(
                t.key.clone(),
                PingBadge {
                    text: "测速中...".to_string(),
                    state: PingState::Testing,
                },
            );
        }

        if auto_switch {
            self.append_log("正在通过 UDP 53 测速并自动选择最快 DNS...", LogTag::Info);
        } else {
            self.append_log("正在通过 UDP 53 真实测速全部 DNS...", LogTag::Info);
        }

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        let timeout_ms = self.effective_ping_timeout_ms();
        let probe_domain: &'static str = match self.lang {
            Lang::ZhCn => "www.baidu.com",
            Lang::ZhTw | Lang::En | Lang::Ja => "www.cloudflare.com",
        };

        spawn_worker(move || {
            let t_start = Instant::now();
            let total = targets.len();
            // 配合原生 IcmpSendEcho 无子进程探测，6 个轻量工作线程（256KB 栈）即可满速并发且大幅降低栈内存峰值
            let worker_count = total.clamp(1, 6);

            let queue: Arc<Mutex<VecDeque<(usize, PingTarget)>>> =
                Arc::new(Mutex::new(targets.into_iter().enumerate().collect()));
            let summaries: Arc<Mutex<Vec<(usize, PingGroupSummary)>>> =
                Arc::new(Mutex::new(Vec::with_capacity(total)));

            thread::scope(|s| {
                for _ in 0..worker_count {
                    let q = Arc::clone(&queue);
                    let sum_out = Arc::clone(&summaries);
                    let tx_w = tx.clone();
                    let ctx_w = ctx_clone.clone();

                    let _ = thread::Builder::new()
                        .stack_size(192 * 1024)
                        .spawn_scoped(s, move || loop {
                            let next_item = {
                                let Ok(mut guard) = q.lock() else { break };
                                guard.pop_front()
                            };
                            let Some((idx, target)) = next_item else {
                                break;
                            };

                            let p_ip = target.primary.as_str();
                            let s_ip = target.secondary.as_str();
                            let ((p_ok, p_ms), s_res) = if !s_ip.is_empty() {
                                thread::scope(|inner| {
                                    let h_sec = thread::Builder::new()
                                        .stack_size(128 * 1024)
                                        .spawn_scoped(inner, move || {
                                            dns_udp53_probe_ipv4_with_domain(
                                                s_ip,
                                                probe_domain,
                                                timeout_ms,
                                            )
                                        })
                                        .ok();
                                    let pri_r = dns_udp53_probe_ipv4_with_domain(
                                        p_ip,
                                        probe_domain,
                                        timeout_ms,
                                    );
                                    let sec_r = match h_sec {
                                        Some(h) => Some(h.join().unwrap_or((false, None))),
                                        None => Some(dns_udp53_probe_ipv4_with_domain(
                                            s_ip,
                                            probe_domain,
                                            timeout_ms,
                                        )),
                                    };
                                    (pri_r, sec_r)
                                })
                            } else {
                                (
                                    dns_udp53_probe_ipv4_with_domain(
                                        p_ip,
                                        probe_domain,
                                        timeout_ms,
                                    ),
                                    None,
                                )
                            };

                        let p_badge = format_ping_single(p_ip, p_ok, p_ms);
                        let s_badge = match s_res {
                            Some((s_ok, s_ms)) => format_ping_single(s_ip, s_ok, s_ms),
                            None => "空".to_string(),
                        };

                        let badge_text = format!("主:{p_badge} / 备:{s_badge}");
                        let state = if !p_ok {
                            PingState::Fail
                        } else if let Some(ms) = p_ms {
                            if ms <= 60.0 {
                                PingState::Fast
                            } else if ms <= 150.0 {
                                PingState::Mid
                            } else {
                                PingState::Slow
                            }
                        } else {
                            PingState::Slow
                        };

                        let _ = tx_w.send(AppEvent::PingRowUpdated {
                            gen: cur_gen,
                            key: target.key.clone(),
                            badge: PingBadge {
                                text: badge_text,
                                state,
                            },
                        });
                        ctx_w.request_repaint();

                        if let Ok(mut guard) = sum_out.lock() {
                            guard.push((
                                idx,
                                PingGroupSummary {
                                    key: target.key,
                                    label: target.label,
                                    p_ip: target.primary,
                                    s_ip: target.secondary,
                                    p_badge,
                                    s_badge,
                                    p_ok,
                                    p_ms,
                                },
                            ));
                        }
                    });
                }
            });

            let elapsed = t_start.elapsed().as_secs_f64();
            let mut collected = summaries
                .lock()
                .map(|mut g| std::mem::take(&mut *g))
                .unwrap_or_default();
            collected.sort_by_key(|(idx, _)| *idx);

            let fastest = collected
                .iter()
                .filter_map(|(_, r)| {
                    if r.p_ok {
                        r.p_ms.map(|ms| (r.key.clone(), r.label.clone(), ms))
                    } else {
                        None
                    }
                })
                .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

            let parts: Vec<String> = collected
                .into_iter()
                .map(|(_, r)| {
                    let s_disp = if r.s_ip.is_empty() {
                        "空"
                    } else {
                        r.s_ip.as_str()
                    };
                    format!(
                        "{}[主{}→{}，备{}→{}]",
                        r.label, r.p_ip, r.p_badge, s_disp, r.s_badge
                    )
                })
                .collect();

            let log_msg = format!(
                "UDP 53 真实测速完成（耗时 {:.2}s） -> {}",
                elapsed,
                parts.join(" | ")
            );
            let _ = tx.send(AppEvent::PingAllFinished {
                gen: cur_gen,
                log_msg,
                tag: LogTag::Ok,
                auto_switch,
                fastest,
            });
            ctx_clone.request_repaint();
        });
    }

    fn effective_ping_timeout_ms(&self) -> u32 {
        let secs = self
            .ping_timeout_input
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.2);
        ((secs * 1000.0).round() as u32).clamp(100, 10000)
    }

    fn effective_auto_opt_interval_min(&self) -> u64 {
        self.auto_opt_interval_input
            .trim()
            .parse::<u64>()
            .unwrap_or(30)
            .clamp(1, 1440)
    }

    fn on_add_custom_dns_entry(&mut self) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }

        // 收集待添加条目：(名称, 主IP, 备IP)，严格按当前所选模式（单条 / 批量）执行，避免双填冲突
        let mut candidates: Vec<(String, String, String)> = Vec::new();
        let mut skipped = 0usize;

        if !self.add_dns_batch_mode {
            let single_pri = self.add_dns_primary.trim().to_string();
            let single_sec = self.add_dns_secondary.trim().to_string();
            if single_pri.is_empty() {
                let msg = "请输入有效的单条主 DNS（IPv4 地址）。".to_string();
                self.append_log(&msg, LogTag::Warn);
                self.show_info_modal("DNS 参数提示", msg, ModalIcon::Warn);
                return;
            }
            if !is_valid_ipv4(&single_pri) || dns_ipv4_problem(&single_pri).is_some() {
                let msg = format!("主 DNS 地址无效：{single_pri}（请输入合法的 IPv4 地址）");
                self.append_log(&msg, LogTag::Err);
                self.show_info_modal("DNS 参数提示", msg, ModalIcon::Warn);
                return;
            }
            let mut sec_clean = String::new();
            if !single_sec.is_empty() {
                if !is_valid_ipv4(&single_sec) || dns_ipv4_problem(&single_sec).is_some() {
                    let msg = format!("备 DNS 地址无效：{single_sec}（请输入合法的 IPv4 地址）");
                    self.append_log(&msg, LogTag::Err);
                    self.show_info_modal("DNS 参数提示", msg, ModalIcon::Warn);
                    return;
                }
                if single_sec != single_pri {
                    sec_clean = single_sec;
                }
            }
            let name = if self.add_dns_name.trim().is_empty() {
                format!("DNS {single_pri}")
            } else {
                self.add_dns_name.trim().to_string()
            };
            candidates.push((name, single_pri, sec_clean));
        } else {
            let batch_raw = self.add_dns_batch.trim().to_string();
            if batch_raw.is_empty() {
                let msg = "批量框中未解析到有效的 IPv4 地址（多个 IP 请用；分隔）。".to_string();
                self.append_log(&msg, LogTag::Warn);
                self.show_info_modal("DNS 参数提示", msg, ModalIcon::Warn);
                return;
            }
            let allow_cn_semi = matches!(self.lang, Lang::ZhCn | Lang::ZhTw);
            for group in batch_raw.split(|c: char| {
                c == ';' || c == ',' || (allow_cn_semi && (c == '；' || c == '，'))
            }) {
                let g = group.trim();
                if g.is_empty() {
                    continue;
                }
                let tokens: Vec<&str> = g.split_whitespace().collect();
                if tokens.is_empty() {
                    continue;
                }
                let p = tokens[0];
                if !is_valid_ipv4(p) || dns_ipv4_problem(p).is_some() {
                    skipped += 1;
                    continue;
                }
                let s = tokens
                    .get(1)
                    .copied()
                    .filter(|&x| is_valid_ipv4(x) && dns_ipv4_problem(x).is_none() && x != p)
                    .unwrap_or("");
                candidates.push((format!("DNS {p}"), p.to_string(), s.to_string()));
            }
        }

        let mut added_count = 0usize;
        let mut dup_count = 0usize;
        let mut last_added: Option<(String, String, String, String)> = None;
        for (name, pri, sec) in candidates {
            let dup = self
                .all_dns_items()
                .any(|item| item.primary == pri && item.secondary == sec);
            if dup {
                dup_count += 1;
                skipped += 1;
                continue;
            }
            let new_id = new_import_id();
            self.imported_dns.push(DnsEntry {
                id: new_id.clone(),
                name: name.clone(),
                region: String::new(),
                primary: pri.clone(),
                secondary: sec.clone(),
                ipv6_primary: String::new(),
                ipv6_secondary: String::new(),
                doh_template: String::new(),
                imported: true,
            });
            last_added = Some((new_id, name, pri, sec));
            added_count += 1;
        }

        if added_count == 0 {
            let msg = if dup_count > 0 {
                "输入的 DNS 地址已存在于列表中，无需重复添加。".to_string()
            } else if self.add_dns_batch_mode {
                "批量框中未解析到有效的 IPv4 地址（多个 IP 请用；分隔）。".to_string()
            } else {
                "请输入有效的单条主 DNS（IPv4 地址）。".to_string()
            };
            self.append_log(&msg, LogTag::Warn);
            self.show_info_modal("DNS 参数提示", msg, ModalIcon::Info);
            return;
        }

        sort_dns_entries(&mut self.imported_dns);
        self.persist_imported_dns();
        self.sync_ping_badge_keys();
        if let Some((id, name, pri, sec)) = last_added {
            self.selected_dns = id;
            if added_count == 1 && skipped == 0 {
                let sec_disp = if sec.is_empty() { "（空）" } else { sec.as_str() };
                self.append_log(
                    format!("已手工添加 DNS 项：【{name}】（主 {pri} / 备 {sec_disp}）。"),
                    LogTag::Ok,
                );
            } else {
                self.append_log(
                    format!("已批量手工添加 {added_count} 组 DNS（跳过重复或无效 {skipped} 组）。"),
                    LogTag::Ok,
                );
            }
        }
        if !self.add_dns_batch_mode {
            self.add_dns_name.clear();
            self.add_dns_primary.clear();
            self.add_dns_secondary.clear();
        } else {
            self.add_dns_batch.clear();
        }
    }

    fn on_export_logs(&mut self, ctx: &egui::Context) {
        if self.export_dialog_open {
            return;
        }
        self.export_dialog_open = true;
        let lang = self.lang;
        let title = tr("导出执行结果日志", lang);
        let f_txt = tr("文本文件 (*.txt)", lang);
        let f_all = tr("所有文件 (*.*)", lang);
        let mut content = String::new();
        for rec in &self.log_records {
            let translated = tr(&rec.raw_message, lang);
            let clean = translated
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            content.push_str(&format!("【{}】 {}\r\n", rec.timestamp, clean));
        }

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        spawn_heavy_worker(move || {
            let res = save_text_file_dialog(&title, "dns_switcher_log.txt", &f_txt, &f_all);
            match res {
                Some(path) => match fs::write(&path, content.as_bytes()) {
                    Ok(()) => {
                        let p_str = path.to_string_lossy().to_string();
                        let _ = tx.send(AppEvent::LogExported {
                            ok: true,
                            msg: format!("已导出执行结果日志到：{p_str}"),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(AppEvent::LogExported {
                            ok: false,
                            msg: format!("导出执行结果日志失败：{e}"),
                        });
                    }
                },
                None => {
                    let _ = tx.send(AppEvent::LogExported {
                        ok: true,
                        msg: String::new(),
                    });
                }
            }
            ctx_clone.request_repaint();
        });
    }

    // ==================== Excel / CSV 导入与删除管理 ====================

    fn on_import_dns_excel(&mut self, ctx: &egui::Context) {
        if self.busy || self.import_dialog_open {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        self.import_dialog_open = true;
        let lang = self.lang;
        let title = tr("选择 DNS 列表表格文件（Excel / CSV）", lang);
        let f_both = tr("Excel / CSV 表格", lang);
        let f_xlsx = tr("Excel 工作簿 (*.xlsx)", lang);
        let f_csv = tr("CSV 文件 (*.csv)", lang);
        let f_all = tr("所有文件", lang);

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();
        spawn_heavy_worker(move || {
            let picked = pick_table_file_dialog(&title, &f_both, &f_xlsx, &f_csv, &f_all);

            let parsed = picked.as_ref().map(|p| parse_dns_table_file(p));
            let _ = tx.send(AppEvent::ImportFilePicked {
                path: picked,
                parsed,
            });
            ctx_clone.request_repaint();
        });
    }

    fn apply_imported_rows(
        &mut self,
        filepath: PathBuf,
        entries: Vec<ImportedDnsRow>,
        skipped: usize,
    ) {
        let mut added = 0usize;
        let mut updated = 0usize;

        for e in entries {
            if let Some(existing) = self
                .imported_dns
                .iter_mut()
                .find(|item| item.primary == e.primary && item.secondary == e.secondary)
            {
                existing.name = e.name;
                if !e.ipv6_primary.is_empty() {
                    existing.ipv6_primary = e.ipv6_primary;
                }
                if !e.ipv6_secondary.is_empty() {
                    existing.ipv6_secondary = e.ipv6_secondary;
                }
                if !e.doh_template.is_empty() {
                    existing.doh_template = e.doh_template;
                }
                updated += 1;
            } else {
                self.imported_dns.push(DnsEntry {
                    id: new_import_id(),
                    name: e.name,
                    region: String::new(),
                    primary: e.primary,
                    secondary: e.secondary,
                    ipv6_primary: e.ipv6_primary,
                    ipv6_secondary: e.ipv6_secondary,
                    doh_template: e.doh_template,
                    imported: true,
                });
                added += 1;
            }
        }

        sort_dns_entries(&mut self.imported_dns);
        self.imported_dns.shrink_to_fit();
        self.persist_imported_dns();
        self.sync_ping_badge_keys();

        let fname = filepath
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("DNS.xlsx");
        let upd_txt = if updated > 0 {
            format!("，更新重复项 {updated} 条")
        } else {
            String::new()
        };
        let skip_txt = if skipped > 0 {
            format!("，跳过无效行 {skipped} 条")
        } else {
            String::new()
        };
        let msg =
            format!("已从【{fname}】导入 {added} 条 DNS 记录{upd_txt}{skip_txt}，并已自动排序。");
        self.append_log(&msg, LogTag::Ok);
        self.show_info_modal("导入 DNS 列表完成", msg, ModalIcon::Ok);
    }

    fn request_delete_single_dns(&mut self, dns_id: &str) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        let Some(target) = self.imported_dns.iter().find(|x| x.id == dns_id) else {
            return;
        };
        let name = target.name.clone();
        let pri = target.primary.clone();
        self.show_confirm_modal(
            "删除 DNS 项",
            format!("确认删除导入的 DNS 项【{name}】（{pri}）吗？"),
            ModalIcon::Warn,
            ConfirmAction::DeleteSingleDns {
                id: dns_id.to_string(),
                name,
            },
        );
    }

    fn request_delete_selected_dns(&mut self) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if self.imported_dns.is_empty() {
            return;
        }
        let mut to_delete: Vec<String> = self.checked_dns_ids.iter().cloned().collect();
        if to_delete.is_empty()
            && self
                .imported_dns
                .iter()
                .any(|x| x.id == self.selected_dns)
        {
            to_delete.push(self.selected_dns.clone());
        }
        if to_delete.is_empty() {
            self.show_info_modal(
                "未选择要删除的项",
                "请先勾选导入项左侧的复选框（支持多选），或点击单个导入项右侧的 × 删除。",
                ModalIcon::Info,
            );
            return;
        }
        let n = to_delete.len();
        self.show_confirm_modal(
            "批量删除 DNS 项",
            format!("确认删除选中的 {n} 条导入 DNS 记录吗？"),
            ModalIcon::Warn,
            ConfirmAction::DeleteBatchDns { ids: to_delete },
        );
    }

    fn request_clear_imported_dns(&mut self) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }
        if self.imported_dns.is_empty() {
            return;
        }
        let count = self.imported_dns.len();
        self.show_confirm_modal(
            "清空导入列表",
            format!("确认清空全部 {count} 条导入的 DNS 记录吗？（内置预设不会被删除）"),
            ModalIcon::Warn,
            ConfirmAction::ClearImportedDns { count },
        );
    }

    fn handle_modal_confirm(&mut self, ctx: &egui::Context, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteSingleDns { id, name } => {
                self.imported_dns.retain(|x| x.id != id);
                self.imported_dns.shrink_to_fit();
                self.checked_dns_ids.remove(&id);
                if self.selected_dns == id {
                    self.selected_dns = self.default_preset_id();
                }
                self.persist_imported_dns();
                self.sync_ping_badge_keys();
                self.append_log(format!("已删除 DNS 项：【{name}】。"), LogTag::Info);
            }
            ConfirmAction::DeleteBatchDns { ids } => {
                let del_set: HashSet<String> = ids.into_iter().collect();
                let count = del_set.len();
                self.imported_dns.retain(|x| !del_set.contains(&x.id));
                self.imported_dns.shrink_to_fit();
                for id in &del_set {
                    self.checked_dns_ids.remove(id);
                }
                if del_set.contains(&self.selected_dns) {
                    self.selected_dns = self.default_preset_id();
                }
                self.persist_imported_dns();
                self.sync_ping_badge_keys();
                self.append_log(format!("已批量删除 {count} 条导入的 DNS 记录。"), LogTag::Info);
            }
            ConfirmAction::ClearImportedDns { count } => {
                let imp_ids: HashSet<String> =
                    self.imported_dns.iter().map(|x| x.id.clone()).collect();
                self.imported_dns.clear();
                self.imported_dns.shrink_to_fit();
                self.checked_dns_ids.clear();
                self.checked_dns_ids.shrink_to_fit();
                if imp_ids.contains(&self.selected_dns) {
                    self.selected_dns = self.default_preset_id();
                }
                self.persist_imported_dns();
                self.sync_ping_badge_keys();
                self.append_log(format!("已清空全部 {count} 条导入的 DNS 列表。"), LogTag::Info);
            }
            ConfirmAction::ElevateForPending(payload) => {
                self.launch_elevated(
                    payload,
                    "管理员权限请求已取消或未能启动，本次操作未执行。",
                );
            }
            ConfirmAction::ElevateOnly => {
                let payload = self.make_pending_action(
                    "elevate_only",
                    Some(self.selected_dns.clone()),
                    Some(self.custom_dns_input.clone()),
                );
                self.launch_elevated(payload, "未能提升为管理员身份（可能已取消 UAC 提示）。");
            }
            ConfirmAction::SystemNetworkReset => {
                self.perform_system_network_reset_now(ctx);
            }
        }
    }

    fn handle_modal_cancel(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::ElevateForPending(_) => {
                self.append_log("已取消管理员权限切换，本次操作未执行。", LogTag::Info);
            }
            ConfirmAction::ElevateOnly => {
                self.append_log("已取消切换管理员身份。", LogTag::Info);
            }
            _ => {}
        }
    }

    // ==================== 事件轮询与生命周期 ====================

    fn drain_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::Log(msg, tag) => {
                    self.append_log(msg, tag);
                }
                AppEvent::NetworkRefreshed {
                    seq,
                    silent,
                    adapters,
                    fallback,
                } => {
                    self.refresh_inflight = self.refresh_inflight.saturating_sub(1);
                    if seq != self.refresh_seq {
                        continue;
                    }
                    self.adapters = adapters;
                    let chosen = if let Some(sel_idx) = self.selected_adapter_if_index {
                        self.adapters
                            .iter()
                            .find(|a| a.if_index == Some(sel_idx))
                            .cloned()
                    } else {
                        None
                    }
                    .or_else(|| self.adapters.first().cloned())
                    .unwrap_or(fallback);

                    self.selected_adapter_if_index = chosen.if_index;
                    self.apply_adapter_info_to_ui(&chosen);

                    if !chosen.connected {
                        if !silent {
                            let detail = chosen
                                .error
                                .as_deref()
                                .filter(|s| !s.is_empty())
                                .map(|e| format!("（{e}）"))
                                .unwrap_or_default();
                            self.append_log(
                                format!("当前未检测到活跃的网络连接（以太网或 WLAN）{detail}。"),
                                LogTag::Warn,
                            );
                        }
                    } else if chosen.degraded && !silent {
                        let note = chosen.note.unwrap_or_default();
                        self.append_log(
                            format!("未能完整读取网卡详情，当前显示为降级信息：{note}"),
                            LogTag::Warn,
                        );
                    } else if !silent {
                        self.append_log(
                            format!(
                                "网络状态已刷新：适配器【{}】，DNS 模式【{}】，主 DNS：{} / 备 DNS：{}。",
                                chosen.adapter_display,
                                chosen.dns_mode,
                                chosen.primary_dns,
                                chosen.secondary_dns
                            ),
                            LogTag::Ok,
                        );
                    }
                }
                AppEvent::FlushDnsFinished { ok, msg } => {
                    self.end_task();
                    self.schedule_memory_trim(900);
                    self.append_log(&msg, if ok { LogTag::Ok } else { LogTag::Err });
                    self.show_info_modal(
                        if ok {
                            "刷新 DNS 缓存完成"
                        } else {
                            "刷新 DNS 缓存失败"
                        },
                        msg,
                        if ok { ModalIcon::Ok } else { ModalIcon::Err },
                    );
                }
                AppEvent::SwitchStaticFinished { ok, label, msg } => {
                    self.end_task();
                    let is_scheduled = std::mem::take(&mut self.auto_opt_switch_pending);
                    if is_scheduled {
                        if ok {
                            self.auto_opt_success_count = self.auto_opt_success_count.saturating_add(1);
                        } else {
                            self.auto_opt_fail_count = self.auto_opt_fail_count.saturating_add(1);
                        }
                        if self.auto_opt_enabled {
                            let iv = Duration::from_secs(self.effective_auto_opt_interval_min() * 60);
                            self.next_auto_opt_at = Some(Instant::now() + iv);
                            ctx.request_repaint();
                        }
                    }
                    self.refresh_network_status(ctx, true);
                    self.schedule_memory_trim(900);
                    if !is_scheduled {
                        self.show_info_modal(
                            if ok {
                                "DNS 切换完成"
                            } else {
                                "DNS 切换失败"
                            },
                            format!("目标方案：{label}\n{msg}"),
                            if ok { ModalIcon::Ok } else { ModalIcon::Err },
                        );
                    }
                }
                AppEvent::RestoreDhcpFinished { ok, msg } => {
                    self.end_task();
                    self.refresh_network_status(ctx, true);
                    self.schedule_memory_trim(900);
                    self.show_info_modal(
                        if ok {
                            "恢复自动获取 DNS 完成"
                        } else {
                            "恢复自动获取 DNS 失败"
                        },
                        msg,
                        if ok { ModalIcon::Ok } else { ModalIcon::Err },
                    );
                }
                AppEvent::SystemResetFinished { ok, msg } => {
                    self.end_task();
                    self.refresh_network_status(ctx, true);
                    self.schedule_memory_trim(900);
                    self.append_log(&msg, if ok { LogTag::Ok } else { LogTag::Err });
                    if ok {
                        self.show_info_modal(
                            "系统网络重置完成",
                            "网络重置已执行，请重启系统",
                            ModalIcon::Ok,
                        );
                    } else {
                        self.show_info_modal("系统网络重置失败", &msg, ModalIcon::Err);
                    }
                }
                AppEvent::AdapterIpv6Toggled { ok, enable, msg } => {
                    self.end_task();
                    self.refresh_network_status(ctx, true);
                    self.schedule_memory_trim(900);
                    let title = if ok {
                        if enable { "已开启网卡 IPv6" } else { "已关闭网卡 IPv6" }
                    } else if enable {
                        "开启网卡 IPv6 失败"
                    } else {
                        "关闭网卡 IPv6 失败"
                    };
                    self.show_info_modal(
                        title,
                        msg,
                        if ok { ModalIcon::Ok } else { ModalIcon::Err },
                    );
                }
                AppEvent::PingRowUpdated { gen, key, badge } => {
                    if gen == self.ping_gen {
                        self.ping_badges.insert(key, badge);
                    }
                }
                AppEvent::PingAllFinished {
                    gen,
                    log_msg,
                    tag,
                    auto_switch,
                    fastest,
                } => {
                    self.end_task();
                    if gen != self.ping_gen {
                        continue;
                    }
                    self.append_log(log_msg, tag);
                    self.schedule_memory_trim(800);
                    if auto_switch {
                        let is_scheduled = std::mem::take(&mut self.auto_opt_ping_pending);
                        if let Some((best_key, best_label, best_ms)) = fastest {
                            if self.all_dns_items().any(|e| e.id == best_key) {
                                self.selected_dns = best_key;
                                self.append_log(
                                    format!("已自动选中最快 DNS：【{best_label}】({best_ms:.0}ms)，正在应用..."),
                                    LogTag::Ok,
                                );
                                self.auto_opt_switch_pending = is_scheduled;
                                self.on_switch_selected(ctx);
                            } else if is_scheduled {
                                self.auto_opt_fail_count = self.auto_opt_fail_count.saturating_add(1);
                            }
                        } else {
                            self.append_log("未检测到可用的 DNS 服务器，无法自动切换。", LogTag::Warn);
                            if is_scheduled {
                                self.auto_opt_fail_count = self.auto_opt_fail_count.saturating_add(1);
                                if self.auto_opt_enabled {
                                    let iv = Duration::from_secs(self.effective_auto_opt_interval_min() * 60);
                                    self.next_auto_opt_at = Some(Instant::now() + iv);
                                    ctx.request_repaint();
                                }
                            } else {
                                self.show_info_modal(
                                    "一键切换最快 DNS",
                                    "未检测到可用的 DNS 服务器，无法自动切换。",
                                    ModalIcon::Warn,
                                );
                            }
                        }
                    }
                }
                AppEvent::DiagnoseFinished { results } => {
                    self.diag_inflight = false;
                    let mut summary: Vec<String> = Vec::new();
                    let mut any_err = false;
                    let mut any_ok = false;
                    for (domain, result) in results {
                        match result {
                            Ok((ips, ms, server)) => {
                                let ip_str = if ips.is_empty() {
                                    "（无 A 记录）".to_string()
                                } else {
                                    ips.join(", ")
                                };
                                self.append_log(
                                    format!(
                                        "域名解析验证 [{domain}]（DNS: {server}，耗时 {ms:.1}ms）-> {ip_str}"
                                    ),
                                    LogTag::Ok,
                                );
                                any_ok = true;
                                summary.push(format!(
                                    "√ {domain}\n    DNS: {server}  耗时 {ms:.1}ms\n    {ip_str}"
                                ));
                            }
                            Err(err) => {
                                self.append_log(
                                    format!("域名解析验证 [{domain}] 失败：{err}"),
                                    LogTag::Err,
                                );
                                any_err = true;
                                summary.push(format!("× {domain}\n    失败：{err}"));
                            }
                        }
                    }
                    if !summary.is_empty() {
                        let icon = if !any_err {
                            ModalIcon::Ok
                        } else if any_ok {
                            ModalIcon::Warn
                        } else {
                            ModalIcon::Err
                        };
                        self.show_info_modal("DNS 解析结果", summary.join("\n\n"), icon);
                    }
                }
                AppEvent::LogExported { ok, msg } => {
                    self.export_dialog_open = false;
                    if !msg.is_empty() {
                        self.append_log(&msg, if ok { LogTag::Ok } else { LogTag::Err });
                        self.show_info_modal(
                            if ok { "导出" } else { "导出执行结果日志" },
                            msg,
                            if ok { ModalIcon::Ok } else { ModalIcon::Err },
                        );
                    }
                }
                AppEvent::ImportFilePicked { path, parsed } => {
                    self.import_dialog_open = false;
                    if let (Some(filepath), Some(result)) = (path, parsed) {
                        match result {
                            Ok((rows, skipped)) => {
                                self.apply_imported_rows(filepath, rows, skipped);
                            }
                            Err(err) => {
                                self.append_log(format!("导入失败：{err}"), LogTag::Err);
                                self.show_info_modal("导入 DNS 列表失败", err, ModalIcon::Err);
                            }
                        }
                    }
                    self.schedule_memory_trim(800);
                }
            }
        }
    }

    fn poll_timers(&mut self, ctx: &egui::Context) {
        if self.backdrop_synced_theme != Some(self.theme_mode) && self.backdrop_retry_left > 0 {
            self.backdrop_retry_left -= 1;
            let pal = palette(self.theme_mode);
            if apply_window_backdrop(pal.is_glass, pal.is_dark) {
                self.backdrop_synced_theme = Some(self.theme_mode);
            } else if self.backdrop_retry_left > 0 {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }

        if let Some(trim_when) = self.next_mem_trim_at {
            let now = Instant::now();
            if now >= trim_when {
                if !self.busy && self.refresh_inflight == 0 {
                    self.next_mem_trim_at = None;
                    trim_process_memory();
                } else {
                    self.next_mem_trim_at = Some(now + Duration::from_millis(600));
                }
            } else {
                ctx.request_repaint_after(trim_when - now);
            }
        }

        if self.auto_opt_enabled {
            let now = Instant::now();
            let interval = Duration::from_secs(self.effective_auto_opt_interval_min() * 60);
            match self.next_auto_opt_at {
                None => {
                    self.next_auto_opt_at = Some(now + interval);
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                Some(when) if now >= when => {
                    if !self.busy && self.modal.is_none() {
                        self.next_auto_opt_at = Some(now + interval);
                        self.auto_opt_ping_pending = true;
                        self.append_log(
                            "定时自动优选已触发：正在通过 UDP 53 测速并自动选择最快 DNS...",
                            LogTag::Info,
                        );
                        self.on_ping_and_switch_fastest(ctx);
                    } else {
                        self.next_auto_opt_at = Some(now + Duration::from_secs(10));
                    }
                    ctx.request_repaint_after(Duration::from_millis(200));
                }
                Some(when) => {
                    let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
                    if is_minimized {
                        let rem = when.saturating_duration_since(now).max(Duration::from_secs(1));
                        ctx.request_repaint_after(rem);
                    } else {
                        // 对齐到下一个整秒边界并限制最大休眠 250ms，彻底消除倒计时刷新延迟或跳秒
                        let rem_ms = when.saturating_duration_since(now).as_millis() as u64;
                        let next_tick_ms = ((rem_ms.saturating_sub(1)) % 1000) + 1;
                        ctx.request_repaint_after(Duration::from_millis(next_tick_ms.min(250)));
                    }
                }
            }
        } else {
            self.next_auto_opt_at = None;
        }

        if let Some((when, _)) = &self.pending_startup_action {
            let now = Instant::now();
            if now >= *when {
                if let Some((_, payload)) = self.pending_startup_action.take() {
                    self.execute_pending_action(ctx, payload);
                }
            } else {
                ctx.request_repaint_after(*when - now);
            }
        }

        if let Some(ref mut ho) = self.elevate_handover {
            let elapsed = ho.started_at.elapsed();
            if !ho.window_hidden && elapsed >= Duration::from_millis(450) {
                ho.window_hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            if !ho.token_file.exists() {
                self.elevate_handover = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if elapsed.as_secs_f64() >= HANDOVER_TIMEOUT_SEC {
                let _ = fs::remove_file(&ho.token_file);
                self.elevate_handover = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                self.append_log(
                    "管理员进程启动超时，已恢复当前标准用户窗口，本次操作未执行。",
                    LogTag::Warn,
                );
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    // ==================== 界面渲染 ====================

    fn render_header(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();
        let mut open_about = false;

        ui.horizontal(|ui| {
            ui.set_height(42.0);

            let (logo_rect, logo_resp) =
                ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
            if !modal_open && logo_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.painter().image(
                self.logo_texture.id(),
                logo_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            if !modal_open && logo_resp.on_hover_text(tr("点击查看版本与版权信息", lang)).clicked()
            {
                open_about = true;
            }

            ui.add_space(9.0);

            // 右侧控制区先行反向排布，剩余宽度自适应分配给左侧标题、版本徽标与单行截断副标题
            let header_total_w = ui.available_width();
            let compact_header =
                header_total_w < 680.0 || (matches!(lang, Lang::En | Lang::Ja) && header_total_w < 730.0);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                let theme_label = tr(self.theme_mode.label_key(), lang);
                let (theme_clicked, theme_rect) = draw_dropdown_pill_button(
                    ui,
                    &theme_label,
                    Some(self.theme_mode.swatch()),
                    p,
                    !modal_open,
                    self.theme_menu_open,
                );
                self.theme_btn_rect = Some(theme_rect);
                if theme_clicked {
                    self.theme_menu_open = !self.theme_menu_open;
                    if self.theme_menu_open {
                        self.lang_menu_open = false;
                        self.adapter_menu_open = false;
                    }
                }

                let (lang_clicked, lang_rect) = draw_dropdown_pill_button(
                    ui,
                    lang.display_name(),
                    None,
                    p,
                    !modal_open,
                    self.lang_menu_open,
                );
                self.lang_btn_rect = Some(lang_rect);
                if lang_clicked {
                    self.lang_menu_open = !self.lang_menu_open;
                    if self.lang_menu_open {
                        self.theme_menu_open = false;
                        self.adapter_menu_open = false;
                    }
                }

                let badge_full = if self.is_admin_mode {
                    tr("管理员模式（已授权）", lang)
                } else {
                    tr("标准用户模式（按需提权）", lang)
                };
                let badge_text = if compact_header {
                    if self.is_admin_mode {
                        tr("管理员", lang)
                    } else {
                        tr("标准用户", lang)
                    }
                } else {
                    badge_full.clone()
                };
                draw_admin_badge(ui, &badge_text, self.is_admin_mode, p);

                // 已处于管理员模式时隐藏提权按钮，释放顶栏空间
                if !self.is_admin_mode {
                    if draw_pill_button(
                        ui,
                        &tr("提升为管理员", lang),
                        BtnKind::Secondary,
                        p,
                        !modal_open,
                        if compact_header { 11.5 } else { 12.0 },
                        if compact_header {
                            vec2(8.5, 4.5)
                        } else {
                            vec2(10.5, 4.5)
                        },
                        9.0,
                    ) {
                        self.on_elevate_once();
                    }
                }

                let avail_w = (ui.available_width() - 4.0).max(0.0);
                if avail_w > 36.0 {
                    let (hdr_rect, hdr_resp) = ui.allocate_exact_size(
                        vec2(avail_w, 40.0),
                        if modal_open { Sense::hover() } else { Sense::click() },
                    );
                    if !modal_open && hdr_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let title_full = tr("DNS 切换工具", lang);
                    let title_font = FontId::new(18.0, FontFamily::Proportional);
                    let (title_shown, title_trunc) =
                        truncate_text_to_width(ui, &title_full, &title_font, avail_w);

                    let tip_text = if avail_w >= 96.0 {
                        let title_y = hdr_rect.min.y + 11.5;
                        ui.painter().text(
                            pos2(hdr_rect.min.x, title_y),
                            Align2::LEFT_CENTER,
                            &title_shown,
                            title_font,
                            p.text_main,
                        );

                        let sub_full =
                            tr("自动识别网卡 · 并发延迟探测 · 按需单次授权", lang);
                        let sub_font = FontId::new(11.5, FontFamily::Proportional);
                        let (sub_shown, sub_trunc) =
                            truncate_text_to_width(ui, &sub_full, &sub_font, avail_w);
                        ui.painter().text(
                            pos2(hdr_rect.min.x, hdr_rect.min.y + 30.5),
                            Align2::LEFT_CENTER,
                            &sub_shown,
                            sub_font,
                            p.text_sub,
                        );
                        if title_trunc || sub_trunc {
                            format!(
                                "{title_full}\n{sub_full}\n{}",
                                tr("点击查看版本与版权信息", lang)
                            )
                        } else {
                            tr("点击查看版本与版权信息", lang)
                        }
                    } else {
                        ui.painter().text(
                            pos2(hdr_rect.min.x, hdr_rect.center().y),
                            Align2::LEFT_CENTER,
                            &title_shown,
                            title_font,
                            p.text_main,
                        );
                        if title_trunc {
                            format!("{title_full}\n{}", tr("点击查看版本与版权信息", lang))
                        } else {
                            tr("点击查看版本与版权信息", lang)
                        }
                    };

                    if !modal_open && hdr_resp.clicked() {
                        open_about = true;
                    }
                    hdr_resp.on_hover_text(tip_text);
                }
            });
        });

        if open_about {
            self.show_about_modal();
        }
    }

    fn render_network_card(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();

        draw_card_frame(ui, p, |ui| {
            ui.horizontal(|ui| {
                draw_section_title(ui, p, &tr("当前网络状态", lang));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let can_refresh = self.refresh_inflight == 0 && !modal_open;
                    if draw_pill_button(
                        ui,
                        &tr("刷新", lang),
                        BtnKind::Secondary,
                        p,
                        can_refresh,
                        12.0,
                        vec2(13.0, 4.5),
                        9.0,
                    ) {
                        let ctx = ui.ctx().clone();
                        self.refresh_network_status(&ctx, false);
                    }

                    // 多网卡下拉选择器（列出所有已启用的物理/虚拟网卡并标记默认路由网卡）
                    if !self.adapters.is_empty() {
                        ui.add_space(6.0);
                        let cur_adapter = self
                            .adapters
                            .iter()
                            .find(|a| a.if_index == self.selected_adapter_if_index)
                            .or_else(|| self.adapters.first());
                        let mut sel_label = cur_adapter
                            .map(|a| {
                                let base = translate_adapter_display(&a.adapter_display, lang);
                                if a.is_default_route {
                                    format!("[{}] {}", tr("默认", lang), base)
                                } else {
                                    base
                                }
                            })
                            .unwrap_or_else(|| tr("选择网卡", lang));
                        let sel_font = FontId::new(11.5, FontFamily::Proportional);
                        let max_sel_w = 210.0_f32;
                        let (shown_sel, _) =
                            truncate_text_to_width(ui, &sel_label, &sel_font, max_sel_w - 28.0);
                        sel_label = shown_sel;
                        let text_w = ui
                            .painter()
                            .layout_no_wrap(sel_label.clone(), sel_font.clone(), p.text_main)
                            .size()
                            .x;
                        let btn_w = (text_w + 30.0).clamp(112.0, max_sel_w);
                        let btn_h = 25.0;
                        let can_switch_adapter = !modal_open && !self.busy;
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(btn_w, btn_h),
                            if can_switch_adapter {
                                Sense::click()
                            } else {
                                Sense::hover()
                            },
                        );
                        self.adapter_btn_rect = Some(rect);
                        let hovered = resp.hovered() && can_switch_adapter;
                        if hovered {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if p.is_glass {
                            let gk = if self.adapter_menu_open {
                                GlassKind::BtnSecondaryActive
                            } else if hovered {
                                GlassKind::BtnSecondaryHover
                            } else {
                                GlassKind::BtnSecondary
                            };
                            paint_liquid_glass_surface(ui.painter(), rect, 8.0, gk, None);
                        } else {
                            let bg = if hovered || self.adapter_menu_open {
                                p.btn_sec_hover
                            } else {
                                p.btn_sec_bg
                            };
                            paint_bordered_rect(
                                ui.painter(),
                                rect,
                                8.0,
                                bg,
                                Some(p.btn_sec_border),
                            );
                        }
                        ui.painter().text(
                            pos2(rect.min.x + 10.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            &sel_label,
                            sel_font,
                            p.text_main,
                        );
                        paint_vector_chevron(
                            ui.painter(),
                            pos2(rect.max.x - 11.0, rect.center().y),
                            self.adapter_menu_open,
                            p.text_sub,
                        );
                        if resp.clicked() && can_switch_adapter {
                            self.adapter_menu_open = !self.adapter_menu_open;
                            self.theme_menu_open = false;
                            self.lang_menu_open = false;
                        }
                    } else {
                        self.adapter_menu_open = false;
                        self.adapter_btn_rect = None;
                    }

                    // 网卡 IPv6 协议开关按钮（紧贴网卡选择按钮左侧对齐）
                    ui.add_space(6.0);
                    let cur_adapter_ipv6_on = self
                        .adapters
                        .iter()
                        .find(|a| match (a.if_index, self.selected_adapter_if_index) {
                            (Some(x), Some(y)) => x == y,
                            _ => a.adapter_display == self.net_adapter,
                        })
                        .or_else(|| self.adapters.first())
                        .map(|a| a.ipv6_if_index.is_some())
                        .unwrap_or(false);
                    let v6_toggle_lbl = if cur_adapter_ipv6_on {
                        tr("网卡 IPv6：开启", lang)
                    } else {
                        tr("网卡 IPv6：关闭", lang)
                    };
                    if draw_pill_button(
                        ui,
                        &v6_toggle_lbl,
                        if cur_adapter_ipv6_on {
                            BtnKind::Primary
                        } else {
                            BtnKind::Secondary
                        },
                        p,
                        !modal_open && !self.busy && !self.adapters.is_empty(),
                        11.5,
                        vec2(10.0, 4.5),
                        8.0,
                    ) {
                        let ctx = ui.ctx().clone();
                        self.on_toggle_adapter_ipv6(&ctx, !cur_adapter_ipv6_on);
                    }
                });
            });

            ui.add_space(8.0);

            let conn_disp = tr(&self.net_connected, lang);
            let conn_color = match self.net_connected_flag {
                Some(true) => p.val_ok,
                Some(false) => p.warning,
                None => p.text_sub,
            };

            let adapter_disp = translate_adapter_display(&self.net_adapter, lang);
            let mode_disp = tr(&self.net_dns_mode, lang);
            let pri_disp = tr(&self.net_primary, lang);
            let sec_disp = tr(&self.net_secondary, lang);
            let cur_adapter_ipv6_on = self
                .adapters
                .iter()
                .find(|a| match (a.if_index, self.selected_adapter_if_index) {
                    (Some(x), Some(y)) => x == y,
                    _ => a.adapter_display == self.net_adapter,
                })
                .or_else(|| self.adapters.first())
                .map(|a| a.ipv6_if_index.is_some())
                .unwrap_or(true);
            let adapter_ipv6_off = !self.adapters.is_empty() && !cur_adapter_ipv6_on;

            let pri_v6_raw = if adapter_ipv6_off {
                tr("未启用（开启后可用）", lang)
            } else {
                tr(&self.net_ipv6_primary, lang)
            };
            let sec_v6_raw = if adapter_ipv6_off {
                tr("未启用", lang)
            } else {
                tr(&self.net_ipv6_secondary, lang)
            };
            let is_v6_empty = |s: &str| {
                s.is_empty() || matches!(s, "-" | "无" | "未设置" | "（空）")
            };
            let pri_v6_has = !adapter_ipv6_off && !is_v6_empty(&self.net_ipv6_primary);
            let sec_v6_has = !adapter_ipv6_off && !is_v6_empty(&self.net_ipv6_secondary);

            // 收紧左侧三格（尤其是「网络适配器」冗余留白），把空间让给「主 DNS」和「备 DNS」以同时展示 IPv4 + IPv6
            let tiles: [(&str, String, Option<(String, bool)>, Color32, bool, f32); 5] = [
                (
                    "连接状态",
                    conn_disp,
                    None,
                    conn_color,
                    self.net_connected_flag == Some(true),
                    0.66,
                ),
                ("网络适配器", adapter_disp, None, p.val_media, false, 0.76),
                ("DNS 模式", mode_disp, None, p.val_mode, false, 0.80),
                (
                    "主 DNS",
                    format!("IPv4：{pri_disp}"),
                    Some((format!("IPv6：{pri_v6_raw}"), pri_v6_has)),
                    p.val_pri,
                    false,
                    1.39,
                ),
                (
                    "备 DNS",
                    format!("IPv4：{sec_disp}"),
                    Some((format!("IPv6：{sec_v6_raw}"), sec_v6_has)),
                    p.val_sec,
                    false,
                    1.39,
                ),
            ];

            let gap = 7.0;
            let total_w = (ui.available_width() - gap * 4.0).max(310.0);
            let tile_h = 56.0;
            let val_font_sz = if total_w < 610.0 { 11.5 } else { 12.2 };

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (k_zh, val_str, sub_v6, val_col, show_dot, weight) in tiles {
                    let tile_w = (total_w * (weight / 5.0)).max(58.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::hover());
                    if p.is_glass {
                        paint_liquid_glass_surface(
                            ui.painter(),
                            rect,
                            9.0,
                            GlassKind::Tile,
                            None,
                        );
                    } else {
                        paint_bordered_rect(
                            ui.painter(),
                            rect,
                            9.0,
                            p.tile_bg,
                            Some(p.tile_border),
                        );
                    }

                    let pad_x = 9.0;
                    let k_label = tr(k_zh, lang);
                    let is_dual_line = sub_v6.is_some();
                    let k_font = FontId::new(if is_dual_line { 11.0 } else { 11.5 }, FontFamily::Proportional);
                    let k_y = if is_dual_line { rect.min.y + 12.0 } else { rect.min.y + 16.0 };
                    let (k_shown, _) =
                        truncate_text_to_width(ui, &k_label, &k_font, (tile_w - pad_x * 2.0).max(16.0));
                    ui.painter().text(
                        pos2(rect.min.x + pad_x, k_y),
                        Align2::LEFT_CENTER,
                        &k_shown,
                        k_font,
                        p.text_muted,
                    );

                    let val_font = FontId::new(
                        if is_dual_line { 11.5 } else { val_font_sz },
                        FontFamily::Proportional,
                    );
                    let val_y = if is_dual_line { rect.min.y + 28.5 } else { rect.min.y + 38.0 };
                    let dot_offset = if show_dot {
                        let dot_col =
                            if matches!(p.mode, ThemeMode::MinimalBlack | ThemeMode::MinimalWhite) {
                                p.success
                            } else {
                                val_col
                            };
                        ui.painter().circle_filled(
                            pos2(rect.min.x + pad_x + 4.0, val_y),
                            3.4,
                            dot_col,
                        );
                        11.5
                    } else {
                        0.0
                    };

                    let max_val_w = (tile_w - pad_x * 2.0 - dot_offset).max(16.0);
                    let (shown_val, truncated) =
                        truncate_text_to_width(ui, &val_str, &val_font, max_val_w);
                    ui.painter().text(
                        pos2(rect.min.x + pad_x + dot_offset, val_y),
                        Align2::LEFT_CENTER,
                        &shown_val,
                        val_font,
                        val_col,
                    );

                    let mut v6_truncated = false;
                    if let Some((v6_text, has_v6)) = sub_v6 {
                        let v6_font = FontId::new(11.5, FontFamily::Proportional);
                        let (v6_shown, v6_trunc) =
                            truncate_text_to_width(ui, &v6_text, &v6_font, (tile_w - pad_x * 2.0).max(16.0));
                        v6_truncated = v6_trunc;
                        ui.painter().text(
                            pos2(rect.min.x + pad_x, rect.min.y + 44.5),
                            Align2::LEFT_CENTER,
                            &v6_shown,
                            v6_font,
                            if has_v6 { val_col } else { p.text_muted },
                        );
                    }

                    let tip: Option<String> = if k_zh == "主 DNS" && self.net_ipv6_primary != "-" {
                        Some(format!(
                            "{val_str}\nIPv6 ({}): {}",
                            tr(&self.net_ipv6_mode, lang),
                            tr(&self.net_ipv6_primary, lang)
                        ))
                    } else if k_zh == "备 DNS" && self.net_ipv6_secondary != "-" {
                        Some(format!(
                            "{val_str}\nIPv6 ({}): {}",
                            tr(&self.net_ipv6_mode, lang),
                            tr(&self.net_ipv6_secondary, lang)
                        ))
                    } else if truncated || v6_truncated {
                        Some(val_str)
                    } else {
                        None
                    };
                    if let Some(t) = tip {
                        resp.on_hover_text(t);
                    }
                }
            });
        });
    }

    fn log_card_target_height(&self) -> f32 {
        let has_auto_opt_stats = self.auto_opt_enabled
            && (self.auto_opt_success_count > 0 || self.auto_opt_fail_count > 0);
        if has_auto_opt_stats { 146.0 } else { 130.0 }
    }

    fn render_dns_card(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();
        let imp_count = self.imported_dns.len();
        let chk_count = self.checked_dns_ids.len();

        let rem_before_dns = ui.available_height();
        let fixed_dns_parts_h = 108.0;
        let log_card_h = self.log_card_target_height();
        // 预留：DNS 卡片与底部卡片间距(9) + 底部卡片高度 + 底部卡片与底栏间距(4) + 底栏高度(24) + 余量(2)
        let reserved_log_and_footer_h = 9.0 + log_card_h + 4.0 + 24.0 + 2.0;
        let dynamic_max_list_h = (rem_before_dns
            - fixed_dns_parts_h
            - reserved_log_and_footer_h)
            .max(82.0);

        draw_card_frame(ui, p, |ui| {
            // 1. 卡片标题 + Excel 导入/删除工具栏（右侧按钮先行布局，左侧标题按剩余宽度自适应截断并悬停提示，彻底杜绝日文/英文长标题重叠）
            ui.horizontal(|ui| {
                let title_str = if imp_count > 0 {
                    let p_str = self.presets.len().to_string();
                    let n_str = imp_count.to_string();
                    tr_args(
                        "DNS 服务列表（预设 {p} + 导入 {n}）",
                        &[("p", &p_str), ("n", &n_str)],
                        lang,
                    )
                } else {
                    tr("DNS 服务列表", lang)
                };

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let btn_font_sz = if matches!(lang, Lang::Ja | Lang::En) {
                        11.0
                    } else {
                        12.0
                    };
                    let btn_pad = if matches!(lang, Lang::Ja | Lang::En) {
                        vec2(9.0, 4.5)
                    } else {
                        vec2(12.0, 4.5)
                    };

                    if draw_pill_button(
                        ui,
                        &tr("清空导入", lang),
                        BtnKind::Secondary,
                        p,
                        imp_count > 0 && !self.busy && !modal_open,
                        btn_font_sz,
                        btn_pad,
                        9.0,
                    ) {
                        self.request_clear_imported_dns();
                    }

                    ui.add_space(5.0);

                    let del_label = if imp_count > 0 && chk_count > 0 {
                        let c_str = chk_count.to_string();
                        tr_args("删除选中 ({n})", &[("n", &c_str)], lang)
                    } else {
                        tr("删除选中", lang)
                    };
                    if draw_pill_button(
                        ui,
                        &del_label,
                        BtnKind::Danger,
                        p,
                        imp_count > 0 && !self.busy && !modal_open,
                        btn_font_sz,
                        btn_pad,
                        9.0,
                    ) {
                        self.request_delete_selected_dns();
                    }

                    ui.add_space(5.0);

                    if draw_pill_button(
                        ui,
                        &tr("导入列表", lang),
                        BtnKind::Secondary,
                        p,
                        !self.busy && !self.import_dialog_open && !modal_open,
                        btn_font_sz,
                        btn_pad,
                        9.0,
                    ) {
                        let ctx = ui.ctx().clone();
                        self.on_import_dns_excel(&ctx);
                    }

                    // 同时设置 IPv6 DNS + Win11 DoH 加密（紧贴「导入列表」按钮左侧对齐）
                    ui.add_space(10.0);
                    if self.is_win11 {
                        let doh_resp = ui.add_enabled(
                            !modal_open && !self.busy,
                            egui::Checkbox::new(
                                &mut self.enable_win11_doh,
                                RichText::new(tr("Win11 DoH 加密", lang))
                                    .size(11.5)
                                    .color(p.text_sub),
                            ),
                        );
                        doh_resp.on_hover_text(tr(
                            "Windows 11 原生系统级加密 DNS 仅支持 DoH 模板（系统底层暂不支持原生 DoT）",
                            lang,
                        ));
                        ui.add_space(8.0);
                    }

                    let v6_resp = ui.add_enabled(
                        !modal_open && !self.busy,
                        egui::Checkbox::new(
                            &mut self.sync_ipv6,
                            RichText::new(tr("同时设置 IPv6 DNS", lang))
                                .size(11.5)
                                .color(p.text_sub),
                        ),
                    );
                    v6_resp.on_hover_text(tr(
                        "切换 DNS 时一并写入该服务商的 IPv6 DNS（不开关网卡 IPv6 协议，仅防 IPv6 仍走运营商默认 DNS）",
                        lang,
                    ));

                    ui.add_space(8.0);

                    // 剩余空间给左侧标题，超长时自动省略号截断并悬浮完整文本
                    let title_avail_w = ui.available_width();
                    if title_avail_w > 18.0 {
                        let (title_rect, title_resp) =
                            ui.allocate_exact_size(vec2(title_avail_w, 22.0), Sense::hover());
                        let bar_rect = Rect::from_min_size(
                            pos2(title_rect.min.x, title_rect.center().y - 7.5),
                            vec2(3.5, 15.0),
                        );
                        ui.painter()
                            .rect_filled(bar_rect, Rounding::same(1.75), p.accent);
                        let t_font = FontId::new(14.5, FontFamily::Proportional);
                        let max_txt_w = (title_avail_w - 12.0).max(10.0);
                        let (shown_t, trunc_t) =
                            truncate_text_to_width(ui, &title_str, &t_font, max_txt_w);
                        ui.painter().text(
                            pos2(title_rect.min.x + 11.0, title_rect.center().y),
                            Align2::LEFT_CENTER,
                            &shown_t,
                            t_font,
                            p.text_main,
                        );
                        if trunc_t {
                            title_resp.on_hover_text(title_str);
                        }
                    }
                });
            });

            ui.add_space(8.0);

            // 2. DNS 预设 + 导入项虚拟化滚动列表（仅渲染可见行，且每帧只测一次共享胶囊/复制按钮宽度）
            let has_imp = imp_count > 0;
            let presets_len = self.presets.len();
            let total_rows = presets_len + imp_count;
            let row_gap = 6.0;
            let unified_row_h = 50.0;
            let view_h = dynamic_max_list_h;

            let mut clicked_select: Option<String> = None;
            let mut toggled_check: Option<String> = None;
            let mut clicked_delete: Option<String> = None;

            let shared_pill_w = measure_ping_pill_width(ui, lang);
            let list_interactive = !modal_open
                && !self.lang_menu_open
                && !self.theme_menu_open
                && !self.adapter_menu_open;
            let default_badge = PingBadge::default();

            ui.push_id("dns_server_scroll_list", |ui| {
                ui.spacing_mut().item_spacing.y = row_gap;
                ScrollArea::vertical()
                    .min_scrolled_height(view_h)
                    .max_height(view_h)
                    .auto_shrink([false, false])
                    .show_rows(ui, unified_row_h, total_rows, |ui, row_range| {
                        let row_w = ui.available_width();
                        for idx in row_range {
                            let item = if idx < presets_len {
                                &self.presets[idx]
                            } else {
                                &self.imported_dns[idx - presets_len]
                            };
                            let selected = self.selected_dns == item.id;
                            let checked = has_imp
                                && item.imported
                                && self.checked_dns_ids.contains(&item.id);
                            let badge = self.ping_badges.get(&item.id).unwrap_or(&default_badge);

                            let outcome = draw_dns_row(
                                ui,
                                row_w,
                                unified_row_h,
                                item,
                                has_imp,
                                selected,
                                checked,
                                badge,
                                p,
                                lang,
                                list_interactive,
                                shared_pill_w,
                            );

                            if outcome.toggle_check {
                                toggled_check = Some(item.id.clone());
                            } else if outcome.delete_clicked {
                                clicked_delete = Some(item.id.clone());
                            } else if outcome.select_clicked {
                                clicked_select = Some(item.id.clone());
                            }
                        }
                    });
            });

            if let Some(id) = toggled_check {
                if !self.checked_dns_ids.remove(&id) {
                    self.checked_dns_ids.insert(id);
                }
            }
            if let Some(id) = clicked_delete {
                self.request_delete_single_dns(&id);
            }
            if let Some(id) = clicked_select {
                self.selected_dns = id;
            }

            ui.add_space(9.0);

            let div_w = ui.available_width();
            let (div_rect, _) = ui.allocate_exact_size(vec2(div_w, 1.0), Sense::hover());
            ui.painter().rect_filled(div_rect, 0.0, p.divider);

            ui.add_space(9.0);

            // 4. 底部主操作按钮区（自动测量各语言文案宽度并动态缩放字号/内边距/间距，彻底杜绝日文/英文溢出与重叠）
            let actions_enabled = !self.busy && !modal_open;
            let lbl_switch = tr("一键切换到所选", lang);
            let lbl_dhcp = tr("恢复自动获取 DNS", lang);
            let lbl_speed = tr("测速", lang);
            let lbl_best = tr("一键优选", lang);
            let lbl_flush = tr("刷新 DNS 缓存", lang);
            let lbl_reset = tr("系统网络重置", lang);

            let avail_btn_w = ui.available_width().max(320.0);
            let all_labels = [
                lbl_switch.as_str(),
                lbl_dhcp.as_str(),
                lbl_speed.as_str(),
                lbl_best.as_str(),
                lbl_flush.as_str(),
                lbl_reset.as_str(),
            ];
            let mut btn_font_sz = 12.0_f32;
            let mut btn_pad_x = 10.5_f32;
            let mut btn_gap = 6.0_f32;

            let mut fits_single_row = false;
            for &(cand_font, cand_pad, cand_gap) in &[
                (12.5_f32, 10.0_f32, 6.0_f32),
                (11.5_f32, 8.0_f32, 4.5_f32),
                (10.5_f32, 5.5_f32, 3.5_f32),
                (10.5_f32, 4.0_f32, 3.0_f32),
            ] {
                let f = FontId::new(cand_font, FontFamily::Proportional);
                let total_need: f32 = all_labels
                    .iter()
                    .map(|s| {
                        (ui.painter()
                            .layout_no_wrap((*s).to_string(), f.clone(), p.text_main)
                            .size()
                            .x
                            + cand_pad * 2.0)
                            .ceil()
                    })
                    .sum::<f32>()
                    + cand_gap * 5.0
                    + 12.0;
                btn_font_sz = cand_font;
                btn_pad_x = cand_pad;
                btn_gap = cand_gap;
                if total_need <= avail_btn_w {
                    fits_single_row = true;
                    break;
                }
            }

            let render_action_buttons = |ui: &mut Ui| {
                ui.spacing_mut().item_spacing.x = btn_gap;
                ui.spacing_mut().item_spacing.y = 6.0;

                if draw_pill_button(
                    ui,
                    &lbl_switch,
                    BtnKind::Primary,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_switch_selected(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &lbl_dhcp,
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_restore_dhcp(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &lbl_speed,
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_ping_all_dns(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &lbl_best,
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_ping_and_switch_fastest(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &lbl_flush,
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_flush_dns_only(&ctx);
                }

                if fits_single_row {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if draw_pill_button(
                            ui,
                            &lbl_reset,
                            BtnKind::Danger,
                            p,
                            actions_enabled,
                            btn_font_sz,
                            vec2(btn_pad_x, 5.0),
                            9.0,
                        ) {
                            self.on_system_network_reset();
                        }
                    });
                } else if draw_pill_button(
                    ui,
                    &lbl_reset,
                    BtnKind::Danger,
                    p,
                    actions_enabled,
                    btn_font_sz,
                    vec2(btn_pad_x, 5.0),
                    9.0,
                ) {
                    self.on_system_network_reset();
                }
            };

            if fits_single_row {
                ui.horizontal(render_action_buttons);
            } else {
                ui.horizontal_wrapped(render_action_buttons);
            }
        });
    }

    fn render_log_card(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some() || self.log_modal_open;
        // 底部卡片按内容紧凑锁高，多余垂直空间全部让给上方 DNS 服务列表；同时预留 30px 给底栏
        let target_h = self.log_card_target_height();
        let exact_rem_h = (ui.available_height() - 30.0).clamp(128.0, target_h);

        draw_card_frame_exact_height(ui, p, exact_rem_h, |ui| {
            let total_w = ui.available_width().max(260.0);
            let total_h = ui.available_height().max(104.0);
            let divider_gap = 10.0;
            let usable_w = (total_w - divider_gap * 2.0 - 1.0).max(200.0);
            // 左版块占 58%（添加 DNS 4 框 + 测速超时与定时择优），右版块占 42%（DNS 解析诊断）
            let left_w = (usable_w * 0.58).floor();
            let right_w = (usable_w - left_w).max(100.0);

            let mut trigger_add = false;
            let mut trigger_diag = false;
            let mut warn_auto_opt_need_admin = false;

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // ==================== 左侧版块：添加 DNS + 超时与定时择优 ====================
                ui.allocate_ui_with_layout(
                    vec2(left_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(left_w);
                        ui.spacing_mut().item_spacing.y = 0.0;

                        // 标题行：添加 DNS + 右侧 [单条 | 批量] 分段切换
                        ui.allocate_ui_with_layout(
                            vec2(left_w, 20.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                draw_section_title(ui, p, &tr("添加 DNS", lang));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    draw_segmented_toggle(
                                        ui,
                                        p,
                                        &tr("单条", lang),
                                        &tr("批量", lang),
                                        &mut self.add_dns_batch_mode,
                                        !modal_open && !self.busy,
                                    );
                                });
                            },
                        );

                        ui.add_space(5.0);

                        // 输入行：根据单条/批量模式仅展示对应表单 + 次级样式「添加 DNS」按钮
                        ui.allocate_ui_with_layout(
                            vec2(left_w, 23.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let btn_label = tr("添加 DNS", lang);
                                let btn_font = FontId::new(11.5, FontFamily::Proportional);
                                let btn_est_w = ui
                                    .painter()
                                    .layout_no_wrap(btn_label.clone(), btn_font, p.text_main)
                                    .size()
                                    .x
                                    + 20.0;
                                let inputs_total_w = (left_w - btn_est_w - 6.0).max(160.0);

                                if !self.add_dns_batch_mode {
                                    let w1 = ((inputs_total_w - 10.0) * 0.32).floor().max(64.0);
                                    let w2 = ((inputs_total_w - 10.0) * 0.35).floor().max(72.0);
                                    let w3 = (inputs_total_w - 10.0 - w1 - w2).max(64.0);

                                    let r_name = ui.add_sized(
                                        vec2(w1, 23.0),
                                        egui::TextEdit::singleline(&mut self.add_dns_name)
                                            .hint_text(tr("名称（可选）", lang))
                                            .font(FontId::new(11.5, FontFamily::Proportional))
                                            .interactive(!modal_open && !self.busy),
                                    );
                                    let r_pri = ui.add_sized(
                                        vec2(w2, 23.0),
                                        egui::TextEdit::singleline(&mut self.add_dns_primary)
                                            .hint_text(tr("主 DNS（必填）", lang))
                                            .font(FontId::new(11.5, FontFamily::Proportional))
                                            .interactive(!modal_open && !self.busy),
                                    );
                                    let r_sec = ui.add_sized(
                                        vec2(w3, 23.0),
                                        egui::TextEdit::singleline(&mut self.add_dns_secondary)
                                            .hint_text(tr("备 DNS（可选）", lang))
                                            .font(FontId::new(11.5, FontFamily::Proportional))
                                            .interactive(!modal_open && !self.busy),
                                    );
                                    if (r_name.lost_focus()
                                        || r_pri.lost_focus()
                                        || r_sec.lost_focus())
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                        && !modal_open
                                        && !self.busy
                                    {
                                        trigger_add = true;
                                    }
                                } else {
                                    let r_batch = ui.add_sized(
                                        vec2(inputs_total_w, 23.0),
                                        egui::TextEdit::singleline(&mut self.add_dns_batch)
                                            .hint_text(tr("批量添加（用；分隔多个 IP）", lang))
                                            .font(FontId::new(11.5, FontFamily::Proportional))
                                            .interactive(!modal_open && !self.busy),
                                    );
                                    if r_batch.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                        && !modal_open
                                        && !self.busy
                                    {
                                        trigger_add = true;
                                    }
                                }

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if draw_pill_button(
                                        ui,
                                        &btn_label,
                                        BtnKind::Secondary,
                                        p,
                                        !modal_open && !self.busy,
                                        11.5,
                                        vec2(10.0, 3.5),
                                        8.0,
                                    ) {
                                        trigger_add = true;
                                    }
                                });
                            },
                        );

                        // 视觉分割线：将「添加 DNS」表单与「测速与自动择优」策略明确拆开
                        ui.add_space(5.0);
                        let (hdiv_rect, _) =
                            ui.allocate_exact_size(vec2(left_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(hdiv_rect, 0.0, p.divider);
                        ui.add_space(4.0);

                        // 测速与自动择优独立标题行（与「添加 DNS」保持一致的色条、字号与字体颜色）
                        ui.allocate_ui_with_layout(
                            vec2(left_w, 20.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                draw_section_title(ui, p, &tr("定时自动测速选择优选", lang));
                            },
                        );

                        ui.add_space(4.0);

                        // 第三行：超时设置 + 每 [] 分 + 定时择优 + 右侧对齐「下次测速 mm:ss」
                        ui.allocate_ui_with_layout(
                            vec2(left_w, 22.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;

                                ui.label(
                                    RichText::new(tr("超时设置", lang))
                                        .size(11.5)
                                        .color(p.text_sub),
                                );
                                let to_resp = ui.add_sized(
                                    vec2(44.0, 21.0),
                                    egui::TextEdit::singleline(&mut self.ping_timeout_input)
                                        .font(FontId::new(11.5, FontFamily::Proportional))
                                        .interactive(!modal_open && !self.busy),
                                );
                                if to_resp.changed() {
                                    let mut seen_dot = false;
                                    self.ping_timeout_input.retain(|c| {
                                        if c.is_ascii_digit() {
                                            true
                                        } else if c == '.' && !seen_dot {
                                            seen_dot = true;
                                            true
                                        } else {
                                            false
                                        }
                                    });
                                    if self.ping_timeout_input.len() > 5 {
                                        self.ping_timeout_input.truncate(5);
                                    }
                                }
                                ui.label(
                                    RichText::new(tr("秒", lang))
                                        .size(11.0)
                                        .color(p.text_muted),
                                );

                                ui.add_space(6.0);

                                ui.label(
                                    RichText::new(tr("每", lang))
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                                let iv_resp = ui.add_sized(
                                    vec2(34.0, 21.0),
                                    egui::TextEdit::singleline(&mut self.auto_opt_interval_input)
                                        .font(FontId::new(11.5, FontFamily::Proportional))
                                        .interactive(!modal_open),
                                );
                                if iv_resp.changed() {
                                    self.auto_opt_interval_input
                                        .retain(|c| c.is_ascii_digit());
                                }
                                if iv_resp.lost_focus() && self.auto_opt_enabled {
                                    let iv = Duration::from_secs(
                                        self.effective_auto_opt_interval_min() * 60,
                                    );
                                    self.next_auto_opt_at = Some(Instant::now() + iv);
                                    ui.ctx().request_repaint();
                                }
                                ui.label(
                                    RichText::new(tr("分", lang))
                                        .size(11.5)
                                        .color(p.text_muted),
                                );

                                ui.add_space(6.0);

                                let prev_auto = self.auto_opt_enabled;
                                ui.add_enabled(
                                    !modal_open,
                                    egui::Checkbox::new(
                                        &mut self.auto_opt_enabled,
                                        RichText::new(tr("定时优选", lang))
                                            .size(11.5)
                                            .color(p.text_sub),
                                    ),
                                );
                                if self.auto_opt_enabled != prev_auto {
                                    if self.auto_opt_enabled {
                                        if !self.is_admin_mode {
                                            // 非管理员禁止启用定时优选：立即取消勾选并弹窗提示提权
                                            self.auto_opt_enabled = false;
                                            self.next_auto_opt_at = None;
                                            warn_auto_opt_need_admin = true;
                                        } else {
                                            let iv = Duration::from_secs(
                                                self.effective_auto_opt_interval_min() * 60,
                                            );
                                            self.next_auto_opt_at = Some(Instant::now() + iv);
                                            self.auto_opt_success_count = 0;
                                            self.auto_opt_fail_count = 0;
                                            self.auto_opt_ping_pending = false;
                                            self.auto_opt_switch_pending = false;
                                            ui.ctx().request_repaint();
                                        }
                                    } else {
                                        self.next_auto_opt_at = None;
                                        self.auto_opt_ping_pending = false;
                                        self.auto_opt_switch_pending = false;
                                    }
                                }

                                if self.auto_opt_enabled {
                                    if let Some(when) = self.next_auto_opt_at {
                                        let rem_ms = when
                                            .saturating_duration_since(Instant::now())
                                            .as_millis() as u64;
                                        let rem = (rem_ms + 999) / 1000;
                                        let mm = rem / 60;
                                        let ss = rem % 60;
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{}：{:02}:{:02}",
                                                        tr("下次测速", lang),
                                                        mm,
                                                        ss
                                                    ))
                                                    .size(10.5)
                                                    .color(p.accent),
                                                );
                                            },
                                        );
                                    }
                                }
                            },
                        );

                        // 勾选定时优选且至少完成一次倒计时后，在倒计时下方展示成功/失败次数统计
                        if self.auto_opt_enabled
                            && (self.auto_opt_success_count > 0 || self.auto_opt_fail_count > 0)
                        {
                            ui.add_space(2.0);
                            ui.allocate_ui_with_layout(
                                vec2(left_w, 15.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.label(
                                        RichText::new(format!(
                                            "{}：{}",
                                            tr("失败", lang),
                                            self.auto_opt_fail_count
                                        ))
                                        .size(10.5)
                                        .color(p.danger),
                                    );
                                    ui.label(
                                        RichText::new("；")
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}：{}",
                                            tr("成功", lang),
                                            self.auto_opt_success_count
                                        ))
                                        .size(10.5)
                                        .color(p.success),
                                    );
                                },
                            );
                        }
                    },
                );

                // ==================== 中间 1px 竖向分割线 ====================
                ui.add_space(divider_gap);
                let (vdiv_rect, _) = ui.allocate_exact_size(vec2(1.0, total_h), Sense::hover());
                ui.painter().rect_filled(vdiv_rect, 0.0, p.divider);
                ui.add_space(divider_gap);

                // ==================== 右侧版块：DNS 解析诊断 ====================
                ui.allocate_ui_with_layout(
                    vec2(right_w, total_h),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.set_width(right_w);
                        ui.spacing_mut().item_spacing.y = 0.0;

                        // 标题行：严格锁高 20px，与左侧标题齐平
                        ui.allocate_ui_with_layout(
                            vec2(right_w, 20.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                draw_section_title(ui, p, &tr("DNS 解析诊断", lang));
                            },
                        );

                        ui.add_space(12.0);

                        // 轻量 DNS 诊断工具（向左居中排布，支持多域名/IP 英文逗号隔开）
                        let can_diag = !self.diag_inflight && !modal_open;
                        ui.allocate_ui_with_layout(
                            vec2(right_w, 24.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let btn_lbl = tr("验证解析", lang);
                                let btn_est_w = ui
                                    .painter()
                                    .layout_no_wrap(
                                        btn_lbl.clone(),
                                        FontId::new(11.5, FontFamily::Proportional),
                                        p.text_main,
                                    )
                                    .size()
                                    .x
                                    + 20.0;
                                let diag_in_w =
                                    (right_w - btn_est_w - 14.0).clamp(110.0, 210.0);
                                let left_pad = ((right_w - diag_in_w - btn_est_w - 6.0) * 0.30)
                                    .clamp(0.0, 18.0);
                                if left_pad > 0.5 {
                                    ui.add_space(left_pad);
                                }

                                let input_resp = ui.add_sized(
                                    vec2(diag_in_w, 24.0),
                                    egui::TextEdit::singleline(&mut self.diag_domain_input)
                                        .hint_text(tr("多个域名或IP用逗号隔开", lang))
                                        .font(FontId::new(11.5, FontFamily::Proportional))
                                        .interactive(!modal_open),
                                );
                                if input_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter))
                                    && can_diag
                                {
                                    trigger_diag = true;
                                }
                                if draw_pill_button(
                                    ui,
                                    &btn_lbl,
                                    BtnKind::Secondary,
                                    p,
                                    can_diag,
                                    11.5,
                                    vec2(10.0, 4.0),
                                    8.0,
                                ) {
                                    trigger_diag = true;
                                }
                            },
                        );

                        ui.add_space(8.0);
                        ui.allocate_ui_with_layout(
                            vec2(right_w, 18.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(tr("域名查 A 记录，IP 测 53 端口连通性", lang))
                                        .size(10.5)
                                        .color(p.text_muted),
                                );
                            },
                        );
                    },
                );
            });

            if trigger_add {
                self.on_add_custom_dns_entry();
            }
            if trigger_diag {
                let ctx = ui.ctx().clone();
                self.on_diagnose_domain(&ctx);
            }
            if warn_auto_opt_need_admin {
                let msg = "定时择优需要管理员权限才能自动修改网卡 DNS，请先点击右上角「提升为管理员」后再启用。";
                self.append_log(msg, LogTag::Warn);
                self.show_info_modal("需要管理员权限", msg.to_string(), ModalIcon::Warn);
            }
        });
    }

    fn render_footer(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let overlay_open = self.modal.is_some()
            || self.log_modal_open
            || self.theme_menu_open
            || self.lang_menu_open
            || self.adapter_menu_open;
        let w = ui.available_width();
        let footer_h = 24.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, footer_h), Sense::hover());

        // 先计算正中居中「操作日志」按钮宽度，再据此划分左右热区避免重叠
        let log_btn_text = tr("操作日志", lang);
        let btn_font = FontId::new(11.5, FontFamily::Proportional);
        let btn_txt_w = ui
            .painter()
            .layout_no_wrap(log_btn_text.clone(), btn_font.clone(), p.text_main)
            .size()
            .x;
        let btn_w = (btn_txt_w + 26.0).clamp(76.0, 140.0);
        let btn_rect = Rect::from_center_size(rect.center(), vec2(btn_w, 22.0));
        let half_center_guard = btn_w * 0.5 + 8.0;

        let font = FontId::new(11.5, FontFamily::Proportional);
        let left_info = format!("{} v{APP_VERSION}", tr("玖九 DNS 切换工具", lang));
        let left_max_w = (rect.center().x - half_center_guard - rect.min.x - 4.0).max(20.0);
        let (left_shown, _) = truncate_text_to_width(ui, &left_info, &font, left_max_w);
        let left_w = ui
            .painter()
            .layout_no_wrap(left_shown.clone(), font.clone(), p.text_muted)
            .size()
            .x
            + 8.0;

        let right_max_w = (rect.max.x - (rect.center().x + half_center_guard) - 4.0).max(20.0);
        let (right_shown, _) = truncate_text_to_width(ui, APP_COPYRIGHT_UI, &font, right_max_w);
        let right_w = ui
            .painter()
            .layout_no_wrap(right_shown.clone(), font.clone(), p.text_muted)
            .size()
            .x
            + 8.0;

        let click_sense = if !overlay_open {
            Sense::click()
        } else {
            Sense::hover()
        };

        // 左侧版本信息（点击打开关于软件）
        let left_rect = Rect::from_min_max(
            pos2(rect.min.x, rect.min.y),
            pos2(
                (rect.min.x + left_w).min(rect.center().x - half_center_guard),
                rect.max.y,
            ),
        );
        let left_resp = ui.interact(left_rect, Id::new("footer_about_left"), click_sense);
        if !overlay_open && left_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().text(
            pos2(rect.min.x + 4.0, rect.center().y),
            Align2::LEFT_CENTER,
            left_shown,
            font.clone(),
            if !overlay_open && left_resp.hovered() {
                p.text_sub
            } else {
                p.text_muted
            },
        );
        if !overlay_open
            && left_resp
                .on_hover_text(tr("点击查看版本与版权信息", lang))
                .clicked()
        {
            self.show_about_modal();
        }

        // 正中居中「执行结果」按钮
        let btn_resp = ui.interact(btn_rect, Id::new("footer_open_log_modal_btn"), click_sense);
        let btn_hov = !overlay_open && btn_resp.hovered();
        if btn_hov {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if p.is_glass {
            paint_liquid_glass_surface(
                ui.painter(),
                btn_rect,
                8.0,
                if btn_hov {
                    GlassKind::RowHover
                } else {
                    GlassKind::Tile
                },
                None,
            );
        } else {
            paint_bordered_rect(
                ui.painter(),
                btn_rect,
                8.0,
                if btn_hov { p.btn_sec_hover } else { p.btn_sec_bg },
                Some(p.btn_sec_border),
            );
        }
        ui.painter().text(
            btn_rect.center(),
            Align2::CENTER_CENTER,
            log_btn_text,
            btn_font,
            p.text_main,
        );
        if !overlay_open && btn_resp.clicked() {
            self.log_modal_open = true;
            self.log_dirty_scroll = true;
            self.theme_menu_open = false;
            self.lang_menu_open = false;
            self.adapter_menu_open = false;
        }

        // 右侧版权信息（点击打开关于软件）
        let right_rect = Rect::from_min_max(
            pos2(
                (rect.max.x - right_w).max(rect.center().x + half_center_guard),
                rect.min.y,
            ),
            pos2(rect.max.x, rect.max.y),
        );
        let right_resp = ui.interact(right_rect, Id::new("footer_about_right"), click_sense);
        if !overlay_open && right_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        ui.painter().text(
            pos2(rect.max.x - 4.0, rect.center().y),
            Align2::RIGHT_CENTER,
            right_shown,
            font,
            if !overlay_open && right_resp.hovered() {
                p.text_sub
            } else {
                p.text_muted
            },
        );
        if !overlay_open
            && right_resp
                .on_hover_text(tr("点击查看版本与版权信息", lang))
                .clicked()
        {
            self.show_about_modal();
        }
    }

    fn render_log_modal(&mut self, ctx: &egui::Context, p: &'static Palette) {
        if !self.log_modal_open {
            return;
        }
        let lang = self.lang;
        let top_modal_open = self.modal.is_some();

        let screen_rect = ctx.screen_rect();
        egui::Area::new(Id::new("log_modal_backdrop_shield"))
            .order(Order::Middle)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                let alpha = if p.is_dark { 155 } else { 95 };
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(alpha));
            });

        let mut close_requested = false;
        if !top_modal_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            close_requested = true;
        }

        let modal_w = (screen_rect.width() - 48.0).clamp(480.0, 820.0);
        let modal_h = (screen_rect.height() - 104.0).clamp(360.0, 620.0);

        egui::Area::new(Id::new("exec_log_modal_card"))
            .order(Order::Foreground)
            .interactable(!top_modal_open)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                let shadow_idx = ui.painter().add(Shape::Noop);
                let frame = if p.is_glass {
                    egui::Frame::none().inner_margin(Margin::symmetric(18.0, 14.0))
                } else {
                    egui::Frame::none()
                        .fill(p.popup_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(Margin::symmetric(18.0, 14.0))
                };

                let resp = frame.show(ui, |ui| {
                    let inner_w = (modal_w - 36.0).max(320.0);
                    let inner_h = (modal_h - 28.0).max(260.0);
                    ui.set_width(inner_w);
                    ui.set_height(inner_h);

                    // 标题
                    ui.label(
                        RichText::new(tr("操作日志", lang))
                            .size(15.0)
                            .strong()
                            .color(p.text_main),
                    );
                    ui.add_space(8.0);
                    let (div_rect, _) =
                        ui.allocate_exact_size(vec2(inner_w, 1.0), Sense::hover());
                    ui.painter().rect_filled(div_rect, 0.0, p.divider);
                    ui.add_space(10.0);

                    // 中间滚动日志控制台区（扣除 well 上下 16px 内边距与标题/按钮高度）
                    let scroll_h = (inner_h - 114.0).max(140.0);
                    let well_bg_slot = ui.painter().add(Shape::Noop);
                    let well_resp = egui::Frame::none()
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.set_width(inner_w - 24.0);
                            ui.set_height(scroll_h);

                            ui.push_id("exec_log_modal_scroll_area", |ui| {
                                ScrollArea::vertical()
                                    .max_height(scroll_h)
                                    .auto_shrink([false, false])
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        ui.set_width((ui.available_width() - 12.0).max(100.0));
                                        ui.spacing_mut().item_spacing.y = 5.0;

                                        let total_recs = self.log_records.len();
                                        for (idx, rec) in self.log_records.iter().enumerate() {
                                            let translated = tr(&rec.raw_message, lang);
                                            let clean_msg = translated
                                                .lines()
                                                .map(|l| l.trim())
                                                .filter(|l| !l.is_empty())
                                                .collect::<Vec<_>>()
                                                .join(" ");

                                            let msg_col = match rec.tag {
                                                LogTag::Ok => p.success,
                                                LogTag::Warn => p.warning,
                                                LogTag::Err => p.danger,
                                                LogTag::Info => p.console_fg,
                                            };

                                            let ts_text = if lang == Lang::En {
                                                format!("[{}]", rec.timestamp)
                                            } else {
                                                format!("【{}】", rec.timestamp)
                                            };
                                            let mut job = egui::text::LayoutJob::default();
                                            job.append(
                                                &ts_text,
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: FontId::new(
                                                        12.5,
                                                        FontFamily::Proportional,
                                                    ),
                                                    color: p.text_muted,
                                                    ..Default::default()
                                                },
                                            );
                                            job.append(
                                                &clean_msg,
                                                4.0,
                                                egui::TextFormat {
                                                    font_id: FontId::new(
                                                        12.5,
                                                        FontFamily::Proportional,
                                                    ),
                                                    color: msg_col,
                                                    ..Default::default()
                                                },
                                            );

                                            let lbl_resp = ui
                                                .add(egui::Label::new(job).selectable(true).wrap());
                                            if self.log_dirty_scroll && idx + 1 == total_recs {
                                                lbl_resp.scroll_to_me(Some(Align::BOTTOM));
                                            }
                                        }
                                        self.log_dirty_scroll = false;
                                    });
                            });
                        });

                    let wrect = well_resp.response.rect;
                    if p.is_glass {
                        let mut shapes = Vec::with_capacity(2);
                        shapes.push(Shape::rect_filled(
                            wrect,
                            Rounding::same(9.0),
                            p.console_bg,
                        ));
                        shapes.push(Shape::rect_stroke(
                            wrect,
                            Rounding::same(9.0),
                            Stroke::new(1.0_f32, p.console_border),
                        ));
                        ui.painter().set(well_bg_slot, Shape::Vec(shapes));
                    } else {
                        ui.painter().set(
                            well_bg_slot,
                            Shape::Rect(egui::epaint::RectShape::new(
                                wrect,
                                Rounding::same(9.0),
                                p.console_bg,
                                Stroke::new(1.0_f32, p.console_border),
                            )),
                        );
                    }

                    ui.add_space(12.0);

                    // 底部三按钮栏：左侧「导出」「清空」，右侧「关闭」（参考图样式）
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if draw_pill_button(
                            ui,
                            &tr("导出", lang),
                            BtnKind::Primary,
                            p,
                            !top_modal_open && !self.export_dialog_open,
                            12.5,
                            vec2(16.0, 5.5),
                            9.0,
                        ) {
                            let ctx = ui.ctx().clone();
                            self.on_export_logs(&ctx);
                        }

                        if draw_pill_button(
                            ui,
                            &tr("清空", lang),
                            BtnKind::Secondary,
                            p,
                            !top_modal_open,
                            12.5,
                            vec2(16.0, 5.5),
                            9.0,
                        ) {
                            self.clear_logs();
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if draw_pill_button(
                                ui,
                                &tr("关闭", lang),
                                BtnKind::Secondary,
                                p,
                                !top_modal_open,
                                12.5,
                                vec2(18.0, 5.5),
                                9.0,
                            ) {
                                close_requested = true;
                            }
                        });
                    });
                });

                if p.is_glass {
                    ui.painter()
                        .set(shadow_idx, liquid_glass_popup_shape(resp.response.rect, 14.0));
                } else if p.card_shadow != Color32::TRANSPARENT {
                    ui.painter().set(
                        shadow_idx,
                        Shape::rect_filled(
                            resp.response.rect.translate(vec2(0.0, 2.5)),
                            Rounding::same(14.0),
                            p.card_shadow,
                        ),
                    );
                }
            });

        if close_requested {
            self.log_modal_open = false;
        }
    }

    fn render_theme_popup(&mut self, ctx: &egui::Context, p: &'static Palette) {
        if !self.theme_menu_open || self.modal.is_some() || self.log_modal_open {
            return;
        }
        let Some(anchor_rect) = self.theme_btn_rect else {
            return;
        };
        let lang = self.lang;

        let mut picked_theme: Option<ThemeMode> = None;
        let mut close_menu = ctx.input(|i| i.key_pressed(Key::Escape));

        // 按当前语言实际主题名宽度动态撑开菜单，防止英文/日文与右侧对勾重叠
        let theme_font = FontId::new(12.5, FontFamily::Proportional);
        let max_label_w = ctx.fonts(|fonts| {
            ALL_THEMES
                .iter()
                .filter(|&&t| is_windows_11() || t != ThemeMode::LiquidGlass)
                .map(|t| {
                    fonts
                        .layout_no_wrap(tr(t.label_key(), lang), theme_font.clone(), Color32::WHITE)
                        .size()
                        .x
                })
                .fold(0.0_f32, f32::max)
        });
        let menu_w = (max_label_w + 64.0).ceil().clamp(160.0, 230.0);
        let screen_max_x = ctx.screen_rect().max.x - 12.0;
        let popup_x = anchor_rect.max.x - menu_w;
        let popup_pos = pos2(
            popup_x.clamp(12.0, (screen_max_x - menu_w).max(12.0)),
            anchor_rect.max.y + 4.0,
        );

        let area_resp = egui::Area::new(Id::new("theme_dropdown_popup"))
            .order(Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ctx, |ui| {
                let bg_slot = ui.painter().add(Shape::Noop);
                let frame = if p.is_glass {
                    egui::Frame::none().inner_margin(Margin::symmetric(6.0, 6.0))
                } else {
                    egui::Frame::none()
                        .fill(p.popup_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(6.0, 6.0))
                };
                let f_resp = frame.show(ui, |ui| {
                    ui.set_width(menu_w - 12.0);
                    ui.spacing_mut().item_spacing.y = 2.0;

                    for &t_mode in ALL_THEMES {
                        // 仅 Windows 11 显示液态玻璃选项，其它系统隐藏。
                        if !is_windows_11() && t_mode == ThemeMode::LiquidGlass {
                            continue;
                        }
                        let active = t_mode == self.theme_mode;
                        let item_w = menu_w - 12.0;
                        let (item_rect, resp) =
                            ui.allocate_exact_size(vec2(item_w, 28.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter()
                                .rect_filled(item_rect, Rounding::same(6.0), p.row_hover);
                        } else if active {
                            ui.painter()
                                .rect_filled(item_rect, Rounding::same(6.0), p.accent_soft);
                        }

                        let (sw_fill, sw_ring) = t_mode.swatch();
                        let sw_c = pos2(item_rect.min.x + 14.0, item_rect.center().y);
                        ui.painter().circle_filled(sw_c, 5.2, sw_fill);
                        ui.painter()
                            .circle_stroke(sw_c, 5.2, Stroke::new(1.3_f32, sw_ring));

                        let fg = if active { p.accent } else { p.text_main };
                        let label = tr(t_mode.label_key(), lang);
                        let (shown_lbl, _) = truncate_text_to_width(
                            ui,
                            &label,
                            &theme_font,
                            (item_rect.width() - 50.0).max(40.0),
                        );
                        ui.painter().text(
                            pos2(item_rect.min.x + 28.0, item_rect.center().y),
                            Align2::LEFT_CENTER,
                            shown_lbl,
                            theme_font.clone(),
                            fg,
                        );

                        if active {
                            paint_vector_check(
                                ui.painter(),
                                pos2(item_rect.max.x - 13.0, item_rect.center().y),
                                4.2,
                                1.6,
                                p.accent,
                            );
                        }

                        if resp.clicked() {
                            picked_theme = Some(t_mode);
                            close_menu = true;
                        }
                    }
                });
                if p.is_glass {
                    ui.painter()
                        .set(bg_slot, liquid_glass_popup_shape(f_resp.response.rect, 10.0));
                }
            });

        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) && !anchor_rect.contains(pos) {
                    close_menu = true;
                }
            }
        }

        if let Some(tm) = picked_theme {
            self.set_theme(ctx, tm);
        }
        if close_menu {
            self.theme_menu_open = false;
        }
    }

    fn render_lang_popup(&mut self, ctx: &egui::Context, p: &'static Palette) {
        if !self.lang_menu_open || self.modal.is_some() || self.log_modal_open {
            return;
        }
        let Some(anchor_rect) = self.lang_btn_rect else {
            return;
        };

        let mut picked_lang: Option<Lang> = None;
        let mut close_menu = ctx.input(|i| i.key_pressed(Key::Escape));

        let menu_w = 128.0;
        let screen_max_x = ctx.screen_rect().max.x - 12.0;
        let popup_x = anchor_rect
            .min
            .x
            .clamp(12.0, (screen_max_x - menu_w).max(12.0));
        let popup_pos = pos2(popup_x, anchor_rect.max.y + 4.0);
        let area_resp = egui::Area::new(Id::new("lang_dropdown_popup"))
            .order(Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ctx, |ui| {
                let bg_slot = ui.painter().add(Shape::Noop);
                let frame = if p.is_glass {
                    egui::Frame::none().inner_margin(Margin::symmetric(6.0, 6.0))
                } else {
                    egui::Frame::none()
                        .fill(p.popup_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::symmetric(6.0, 6.0))
                };
                let f_resp = frame.show(ui, |ui| {
                    ui.set_width(menu_w - 12.0);
                    ui.spacing_mut().item_spacing.y = 2.0;

                    for &(code, display) in LANGUAGES {
                        let active = code == self.lang;
                        let item_w = menu_w - 12.0;
                        let (item_rect, resp) =
                            ui.allocate_exact_size(vec2(item_w, 28.0), Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            ui.painter()
                                .rect_filled(item_rect, Rounding::same(6.0), p.row_hover);
                        } else if active {
                            ui.painter()
                                .rect_filled(item_rect, Rounding::same(6.0), p.accent_soft);
                        }

                        if active {
                            ui.painter().circle_filled(
                                pos2(item_rect.min.x + 12.0, item_rect.center().y),
                                3.0,
                                p.accent,
                            );
                        }

                        let fg = if active { p.accent } else { p.text_main };
                        ui.painter().text(
                            pos2(item_rect.min.x + 23.0, item_rect.center().y),
                            Align2::LEFT_CENTER,
                            display,
                            FontId::new(12.5, FontFamily::Proportional),
                            fg,
                        );

                        if resp.clicked() {
                            picked_lang = Some(code);
                            close_menu = true;
                        }
                    }
                });
                if p.is_glass {
                    ui.painter()
                        .set(bg_slot, liquid_glass_popup_shape(f_resp.response.rect, 10.0));
                }
            });

        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) && !anchor_rect.contains(pos) {
                    close_menu = true;
                }
            }
        }

        if let Some(l) = picked_lang {
            self.set_language(ctx, l);
        }
        if close_menu {
            self.lang_menu_open = false;
        }
    }

    fn render_modal_overlay(&mut self, ctx: &egui::Context, p: &'static Palette) {
        let Some(dialog) = self.modal.clone() else {
            return;
        };
        if dialog.just_opened {
            if let Some(m) = self.modal.as_mut() {
                m.just_opened = false;
            }
        }
        let lang = self.lang;
        let is_confirm = dialog.confirm_action.is_some();

        // 若日志弹窗同时打开，将遮罩与顶层模态框提升到更高层级，避免被日志弹窗遮挡
        let shield_order = if self.log_modal_open {
            Order::Foreground
        } else {
            Order::Middle
        };
        let card_order = if self.log_modal_open {
            Order::Tooltip
        } else {
            Order::Foreground
        };

        let screen_rect = ctx.screen_rect();
        egui::Area::new(Id::new("modal_backdrop_shield"))
            .order(shield_order)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                let alpha = if p.is_dark { 150 } else { 90 };
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(alpha));
            });

        let mut confirmed = false;
        let mut cancelled = false;

        // 弹窗打开当帧忽略快捷键；高危确认弹窗禁用 Enter/Space 防误触
        let is_destructive = matches!(
            dialog.confirm_action,
            Some(
                ConfirmAction::SystemNetworkReset
                    | ConfirmAction::ClearImportedDns { .. }
                    | ConfirmAction::DeleteBatchDns { .. }
                    | ConfirmAction::DeleteSingleDns { .. }
            )
        );
        if !dialog.just_opened {
            let enter_pressed = ctx.input(|i| i.key_pressed(Key::Enter));
            let space_pressed = ctx.input(|i| i.key_pressed(Key::Space));
            if (!is_destructive && enter_pressed) || (!is_confirm && space_pressed) {
                confirmed = true;
            } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                cancelled = true;
            }
        }

        let title_tr = tr(&dialog.title, lang);
        let msg_tr = if dialog.pretranslated {
            dialog.message.clone()
        } else {
            tr(&dialog.message, lang)
        };

        egui::Area::new(Id::new(("styled_modal_card", self.modal_seq)))
            .order(card_order)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                // 根据标题与正文实际宽度自适应收窄弹窗横向宽度（范围 260..=324，消除右侧大片空白）
                let title_w = ui
                    .painter()
                    .layout_no_wrap(
                        title_tr.clone(),
                        FontId::new(14.5, FontFamily::Proportional),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                let msg_max_line_w = msg_tr
                    .lines()
                    .map(|line| {
                        ui.painter()
                            .layout_no_wrap(
                                line.to_string(),
                                FontId::new(12.5, FontFamily::Proportional),
                                Color32::WHITE,
                            )
                            .size()
                            .x
                    })
                    .fold(0.0_f32, f32::max);
                let link_w = dialog
                    .link_url
                    .as_deref()
                    .map(|url| {
                        ui.painter()
                            .layout_no_wrap(
                                url.to_string(),
                                FontId::new(12.5, FontFamily::Proportional),
                                Color32::WHITE,
                            )
                            .size()
                            .x
                    })
                    .unwrap_or(0.0);
                let max_text_w = (screen_rect.width() - 156.0).clamp(240.0, 440.0);
                let text_col_w = title_w
                    .max(msg_max_line_w)
                    .max(link_w)
                    .ceil()
                    .clamp(220.0, max_text_w);
                let modal_inner_w = (36.0 + 12.0 + text_col_w).min(screen_rect.width() - 60.0);

                let shadow_idx = ui.painter().add(Shape::Noop);
                let frame = if p.is_glass {
                    egui::Frame::none().inner_margin(Margin::symmetric(18.0, 16.0))
                } else {
                    egui::Frame::none()
                        .fill(p.popup_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(Margin::symmetric(18.0, 16.0))
                };

                let resp = frame.show(ui, |ui| {
                    ui.set_width(modal_inner_w);

                    ui.horizontal_top(|ui| {
                        let (glyph_fg, glyph_bg) = match dialog.icon {
                            ModalIcon::Ok => (p.success, p.accent_soft),
                            ModalIcon::Warn => (p.warning, p.admin_std_bg),
                            ModalIcon::Err => (p.danger, p.modal_err_bg),
                            ModalIcon::Info => (p.accent, p.accent_soft),
                        };

                        let (icon_rect, _) =
                            ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
                        let icon_border = if matches!(
                            p.mode,
                            ThemeMode::MinimalBlack | ThemeMode::MinimalWhite
                        ) {
                            Some(p.card_border)
                        } else {
                            None
                        };
                        paint_bordered_rect(ui.painter(), icon_rect, 10.0, glyph_bg, icon_border);

                        let ic = icon_rect.center();
                        match dialog.icon {
                            ModalIcon::Ok => {
                                paint_vector_check(ui.painter(), ic, 6.8, 2.0, glyph_fg);
                            }
                            ModalIcon::Err => {
                                paint_vector_cross(ui.painter(), ic, 5.4, 2.0, glyph_fg);
                            }
                            ModalIcon::Warn => {
                                ui.painter().text(
                                    ic,
                                    Align2::CENTER_CENTER,
                                    "!",
                                    FontId::new(18.0, FontFamily::Proportional),
                                    glyph_fg,
                                );
                            }
                            ModalIcon::Info => {
                                ui.painter().text(
                                    ic,
                                    Align2::CENTER_CENTER,
                                    "i",
                                    FontId::new(18.0, FontFamily::Proportional),
                                    glyph_fg,
                                );
                            }
                        }

                        ui.add_space(12.0);

                        ui.vertical(|ui| {
                            ui.set_width(text_col_w);
                            ui.set_max_width(text_col_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title_tr)
                                        .size(15.0)
                                        .strong()
                                        .color(p.text_main),
                                )
                                .wrap(),
                            );
                            ui.add_space(5.0);
                            let max_msg_h = (screen_rect.height() - 200.0).max(120.0);
                            ScrollArea::vertical()
                                .id_salt("modal_msg_scroll")
                                .max_height(max_msg_h)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&msg_tr)
                                                .size(12.5)
                                                .color(p.text_sub),
                                        )
                                        .wrap(),
                                    );
                                });
                            if let Some(url) = dialog.link_url.as_deref() {
                                ui.add_space(4.0);
                                let link_col = if p.is_dark || p.is_glass {
                                    Color32::from_rgb(0x22, 0xC8, 0xE8)
                                } else {
                                    p.accent
                                };
                                let link_resp = ui.add(
                                    egui::Label::new(
                                        RichText::new(url).size(12.5).color(link_col),
                                    )
                                    .sense(Sense::click()),
                                );
                                if link_resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    let r = link_resp.rect;
                                    ui.painter().line_segment(
                                        [pos2(r.min.x, r.max.y), pos2(r.max.x, r.max.y)],
                                        Stroke::new(1.0_f32, link_col),
                                    );
                                }
                                if link_resp.clicked() {
                                    let _ = open_url_in_browser(url);
                                }
                            }
                        });
                    });

                    ui.add_space(14.0);
                    let (div_rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().rect_filled(div_rect, 0.0, p.divider);
                    ui.add_space(12.0);

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let ok_label = if is_confirm {
                            tr("确认", lang)
                        } else {
                            tr("确定", lang)
                        };
                        if draw_pill_button(
                            ui,
                            &ok_label,
                            BtnKind::Primary,
                            p,
                            true,
                            12.5,
                            vec2(20.0, 5.5),
                            9.0,
                        ) {
                            confirmed = true;
                        }

                        if is_confirm {
                            ui.add_space(8.0);
                            if draw_pill_button(
                                ui,
                                &tr("取消", lang),
                                BtnKind::Secondary,
                                p,
                                true,
                                12.5,
                                vec2(18.0, 5.5),
                                9.0,
                            ) {
                                cancelled = true;
                            }
                        }
                    });
                });

                if p.is_glass {
                    ui.painter()
                        .set(shadow_idx, liquid_glass_popup_shape(resp.response.rect, 14.0));
                } else if p.card_shadow != Color32::TRANSPARENT {
                    ui.painter().set(
                        shadow_idx,
                        Shape::rect_filled(
                            resp.response.rect.translate(vec2(0.0, 2.5)),
                            Rounding::same(14.0),
                            p.card_shadow,
                        ),
                    );
                }
            });

        if confirmed {
            self.close_current_modal();
            if let Some(act) = dialog.confirm_action {
                self.handle_modal_confirm(ctx, act);
            }
        } else if cancelled {
            self.close_current_modal();
            if let Some(act) = dialog.confirm_action {
                self.handle_modal_cancel(act);
            }
        }
    }

    fn render_adapter_popup(&mut self, ctx: &egui::Context, p: &'static Palette) {
        if !self.adapter_menu_open || self.busy || self.modal.is_some() || self.log_modal_open {
            return;
        }
        let Some(anchor) = self.adapter_btn_rect else {
            self.adapter_menu_open = false;
            return;
        };
        if self.adapters.is_empty() {
            self.adapter_menu_open = false;
            return;
        }

        let lang = self.lang;
        let menu_w = 270.0_f32;
        let screen_rect = ctx.screen_rect();
        let pos_x = (anchor.max.x - menu_w)
            .clamp(10.0, (screen_rect.max.x - menu_w - 10.0).max(10.0));
        let pos_y = anchor.max.y + 4.0;
        let max_list_h = (screen_rect.max.y - pos_y - 24.0).clamp(112.0, 320.0);
        let mut selected_adapter: Option<NetworkInfo> = None;

        let area_resp = egui::Area::new(Id::new("adapter_selector_popup"))
            .order(Order::Foreground)
            .fixed_pos(pos2(pos_x, pos_y))
            .show(ctx, |ui| {
                let shadow_idx = ui.painter().add(Shape::Noop);
                let frame = if p.is_glass {
                    egui::Frame::none().inner_margin(Margin::same(6.0))
                } else {
                    egui::Frame::none()
                        .fill(p.popup_bg)
                        .stroke(Stroke::new(1.0_f32, p.card_border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(Margin::same(6.0))
                };

                let resp = frame.show(ui, |ui| {
                    ui.set_width(menu_w - 12.0);
                    ScrollArea::vertical()
                        .id_salt("adapter_popup_scroll")
                        .max_height(max_list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            let item_w = ui.available_width();

                            for adapter in &self.adapters {
                                let is_sel = match (adapter.if_index, self.selected_adapter_if_index) {
                                    (Some(a), Some(b)) => a == b,
                                    _ => adapter.adapter_display == self.net_adapter,
                                };
                                let base =
                                    translate_adapter_display(&adapter.adapter_display, lang);
                                let label = if adapter.is_default_route {
                                    format!("[{}] {}  ({})", tr("默认", lang), base, adapter.ipv4)
                                } else {
                                    format!("{}  ({})", base, adapter.ipv4)
                                };

                                let (row_rect, row_resp) =
                                    ui.allocate_exact_size(vec2(item_w, 28.0), Sense::click());
                                let hovered = row_resp.hovered();
                                if hovered {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if is_sel || hovered {
                                    let bg = if is_sel {
                                        p.accent_soft
                                    } else {
                                        p.btn_sec_hover
                                    };
                                    ui.painter().rect_filled(row_rect, Rounding::same(7.0), bg);
                                }
                                let font = FontId::new(12.5, FontFamily::Proportional);
                                let (shown, truncated) = truncate_text_to_width(
                                    ui,
                                    &label,
                                    &font,
                                    (row_rect.width() - 26.0).max(40.0),
                                );
                                ui.painter().text(
                                    pos2(row_rect.min.x + 10.0, row_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    &shown,
                                    font,
                                    if is_sel { p.accent } else { p.text_main },
                                );
                                if is_sel {
                                    paint_vector_check(
                                        ui.painter(),
                                        pos2(row_rect.max.x - 12.0, row_rect.center().y),
                                        4.5,
                                        1.6,
                                        p.accent,
                                    );
                                }
                                if row_resp.clicked() {
                                    selected_adapter = Some(adapter.clone());
                                }
                                if truncated {
                                    row_resp.on_hover_text(label);
                                }
                            }
                        });
                });

                if p.is_glass {
                    ui.painter()
                        .set(shadow_idx, liquid_glass_popup_shape(resp.response.rect, 10.0));
                } else if p.card_shadow != Color32::TRANSPARENT {
                    ui.painter().set(
                        shadow_idx,
                        Shape::rect_filled(
                            resp.response.rect.translate(vec2(0.0, 2.0)),
                            Rounding::same(10.0),
                            p.card_shadow,
                        ),
                    );
                }
            });

        if let Some(info) = selected_adapter {
            self.selected_adapter_if_index = info.if_index;
            self.apply_adapter_info_to_ui(&info);
            self.adapter_menu_open = false;
            self.append_log(
                format!(
                    "已切换目标网卡：【{}】（IPv4: {}，主 DNS: {}）",
                    info.adapter_display, info.ipv4, info.primary_dns
                ),
                LogTag::Info,
            );
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.adapter_menu_open = false;
            return;
        }

        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) && !anchor.contains(pos) {
                    self.adapter_menu_open = false;
                }
            }
        }
    }
}

impl eframe::App for DnsSwitcherApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        let p = palette(self.theme_mode);
        if p.is_glass {
            [0.0, 0.0, 0.0, 0.0]
        } else {
            egui::Rgba::from(p.bg).to_array()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 首次启动与提权重启后的新进程共用此入口：窗口创建后自动居中一次
        if !self.window_centered {
            if let Some(cmd) = egui::ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(cmd);
                self.window_centered = true;
            }
        }

        self.drain_events(ctx);
        self.poll_timers(ctx);

        // 窗口最小化时主动释放冷工作集页回系统，后台挂机内存占用降至最低
        let is_min = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if is_min && !self.was_minimized {
            trim_process_memory();
        }
        self.was_minimized = is_min;

        let p = palette(self.theme_mode);
        let screen = ctx.screen_rect();

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(if p.is_glass { Color32::TRANSPARENT } else { p.bg })
                    .inner_margin(Margin::symmetric(14.0, 11.0)),
            )
            .show(ctx, |ui| {
                if p.is_glass {
                    paint_liquid_glass_backdrop(ui.painter(), screen);
                }

                self.render_header(ui, p);
                ui.add_space(9.0);
                self.render_network_card(ui, p);
                ui.add_space(9.0);
                self.render_dns_card(ui, p);
                ui.add_space(9.0);
                self.render_log_card(ui, p);
                ui.add_space(4.0);
                self.render_footer(ui, p);
            });

        self.render_theme_popup(ctx, p);
        self.render_lang_popup(ctx, p);
        self.render_adapter_popup(ctx, p);
        self.render_log_modal(ctx, p);
        self.render_modal_overlay(ctx, p);
    }
}

// ==================== 纯矢量自绘 UI 图元工具集（统一 1px 线条风格） ====================

fn translate_adapter_display(raw: &str, lang: Lang) -> String {
    if lang == Lang::ZhCn {
        return raw.to_string();
    }
    if let Some((prefix, rest)) = raw.split_once(" (") {
        if let Some(inner) = rest.strip_suffix(')') {
            return format!("{} ({})", tr(prefix, lang), tr(inner, lang));
        }
        format!("{} ({}", tr(prefix, lang), tr(rest, lang))
    } else {
        tr(raw, lang)
    }
}

fn paint_vector_check(painter: &Painter, center: Pos2, radius: f32, width: f32, color: Color32) {
    let p1 = pos2(center.x - radius * 0.65, center.y + radius * 0.05);
    let p2 = pos2(center.x - radius * 0.15, center.y + radius * 0.55);
    let p3 = pos2(center.x + radius * 0.72, center.y - radius * 0.48);
    let stroke = Stroke::new(width, color);
    painter.line_segment([p1, p2], stroke);
    painter.line_segment([p2, p3], stroke);
}

fn paint_vector_cross(painter: &Painter, center: Pos2, half: f32, width: f32, color: Color32) {
    let stroke = Stroke::new(width, color);
    painter.line_segment(
        [
            pos2(center.x - half, center.y - half),
            pos2(center.x + half, center.y + half),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(center.x + half, center.y - half),
            pos2(center.x - half, center.y + half),
        ],
        stroke,
    );
}

fn paint_vector_chevron(painter: &Painter, center: Pos2, open: bool, color: Color32) {
    let w = 3.5;
    let h = 2.0;
    let stroke = Stroke::new(1.4_f32, color);
    if open {
        let top = pos2(center.x, center.y - h * 0.6);
        painter.line_segment([pos2(center.x - w, center.y + h * 0.8), top], stroke);
        painter.line_segment([top, pos2(center.x + w, center.y + h * 0.8)], stroke);
    } else {
        let bot = pos2(center.x, center.y + h * 0.8);
        painter.line_segment([pos2(center.x - w, center.y - h * 0.6), bot], stroke);
        painter.line_segment([bot, pos2(center.x + w, center.y - h * 0.6)], stroke);
    }
}

fn paint_bordered_rect(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    border: Option<Color32>,
) {
    let stroke = match border {
        Some(bcol) if bcol != Color32::TRANSPARENT => Stroke::new(1.0_f32, bcol),
        _ => Stroke::NONE,
    };
    painter.rect(rect, Rounding::same(radius), fill, stroke);
}

fn draw_card_frame<R>(ui: &mut Ui, p: &Palette, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let bg_slot = ui.painter().add(Shape::Noop);
    let frame = if p.is_glass {
        egui::Frame::none().inner_margin(Margin::symmetric(14.0, 11.0))
    } else {
        egui::Frame::none()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.card_border))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::symmetric(14.0, 11.0))
    };
    let resp = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_contents(ui)
    });

    if p.is_glass {
        ui.painter()
            .set(bg_slot, liquid_glass_card_shape(resp.response.rect, 14.0));
    } else if p.card_shadow != Color32::TRANSPARENT {
        ui.painter().set(
            bg_slot,
            Shape::rect_filled(
                resp.response.rect.translate(vec2(0.0, 1.5)),
                Rounding::same(14.0),
                p.card_shadow,
            ),
        );
    }
    resp.inner
}

fn draw_card_frame_exact_height<R>(
    ui: &mut Ui,
    p: &Palette,
    outer_h: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let bg_slot = ui.painter().add(Shape::Noop);
    let inner_target_h = (outer_h - 24.0).max(50.0);
    let frame = if p.is_glass {
        egui::Frame::none().inner_margin(Margin::symmetric(14.0, 11.0))
    } else {
        egui::Frame::none()
            .fill(p.card_bg)
            .stroke(Stroke::new(1.0_f32, p.card_border))
            .rounding(Rounding::same(14.0))
            .inner_margin(Margin::symmetric(14.0, 11.0))
    };
    let resp = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(inner_target_h);
        add_contents(ui)
    });

    if p.is_glass {
        ui.painter()
            .set(bg_slot, liquid_glass_card_shape(resp.response.rect, 14.0));
    } else if p.card_shadow != Color32::TRANSPARENT {
        ui.painter().set(
            bg_slot,
            Shape::rect_filled(
                resp.response.rect.translate(vec2(0.0, 1.5)),
                Rounding::same(14.0),
                p.card_shadow,
            ),
        );
    }
    resp.inner
}

fn draw_section_title(ui: &mut Ui, p: &Palette, title: &str) {
    let (bar_rect, _) = ui.allocate_exact_size(vec2(3.5, 15.0), Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, Rounding::same(1.8), p.accent);
    ui.add_space(6.0);
    ui.label(
        RichText::new(title)
            .size(14.5)
            .strong()
            .color(p.text_main),
    );
}

fn draw_segmented_toggle(
    ui: &mut Ui,
    p: &Palette,
    left_label: &str,
    right_label: &str,
    is_right: &mut bool,
    enabled: bool,
) {
    let font_id = FontId::new(10.5, FontFamily::Proportional);
    let lw = ui
        .painter()
        .layout_no_wrap(left_label.to_string(), font_id.clone(), p.text_main)
        .size()
        .x
        + 16.0;
    let rw = ui
        .painter()
        .layout_no_wrap(right_label.to_string(), font_id.clone(), p.text_main)
        .size()
        .x
        + 16.0;
    let seg_w = lw.max(rw).max(40.0);
    let total_w = seg_w * 2.0 + 4.0;
    let total_h = 20.0;

    let (outer_rect, _) = ui.allocate_exact_size(vec2(total_w, total_h), Sense::hover());
    paint_bordered_rect(
        ui.painter(),
        outer_rect,
        6.0,
        p.btn_sec_bg,
        Some(p.btn_sec_border),
    );

    let left_rect = Rect::from_min_max(
        pos2(outer_rect.min.x + 2.0, outer_rect.min.y + 2.0),
        pos2(outer_rect.min.x + 2.0 + seg_w, outer_rect.max.y - 2.0),
    );
    let right_rect = Rect::from_min_max(
        pos2(outer_rect.min.x + 2.0 + seg_w, outer_rect.min.y + 2.0),
        pos2(outer_rect.max.x - 2.0, outer_rect.max.y - 2.0),
    );

    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let left_resp = ui.interact(left_rect, ui.id().with("seg_left"), sense);
    let right_resp = ui.interact(right_rect, ui.id().with("seg_right"), sense);

    if enabled && (left_resp.hovered() || right_resp.hovered()) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if enabled && left_resp.clicked() {
        *is_right = false;
    }
    if enabled && right_resp.clicked() {
        *is_right = true;
    }

    let active_bg = Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 36);
    for (rect, label, active, hovered) in [
        (left_rect, left_label, !*is_right, enabled && left_resp.hovered()),
        (right_rect, right_label, *is_right, enabled && right_resp.hovered()),
    ] {
        if active {
            paint_bordered_rect(ui.painter(), rect, 4.5, active_bg, Some(p.accent));
        } else if hovered {
            ui.painter()
                .rect_filled(rect, Rounding::same(4.5), p.btn_sec_hover);
        }
        let fg = if !enabled {
            p.disabled_fg
        } else if active {
            p.accent
        } else if hovered {
            p.text_main
        } else {
            p.text_muted
        };
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, label, font_id.clone(), fg);
    }
}

fn draw_dropdown_pill_button(
    ui: &mut Ui,
    text: &str,
    swatch: Option<(Color32, Color32)>,
    p: &Palette,
    enabled: bool,
    is_open: bool,
) -> (bool, Rect) {
    let font_id = FontId::new(12.5, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE);

    let swatch_space = if swatch.is_some() { 17.0 } else { 0.0 };
    let chevron_space = 14.0;
    let pad_x = 11.0;
    let desired = vec2(
        (pad_x * 2.0 + swatch_space + galley.size().x + chevron_space).ceil(),
        (galley.size().y + 10.0).ceil().max(27.0),
    );

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let pressed = enabled && resp.is_pointer_button_down_on();
    let hovered = enabled && resp.hovered();

    let (bg, fg, border_col) = if !enabled {
        (p.disabled_bg, p.disabled_fg, p.disabled_border)
    } else if pressed || is_open {
        (p.btn_sec_active, p.btn_sec_fg, p.accent)
    } else if hovered {
        (p.btn_sec_hover, p.btn_sec_fg, p.btn_sec_border)
    } else {
        (p.btn_sec_bg, p.btn_sec_fg, p.btn_sec_border)
    };

    if p.is_glass && enabled {
        let gkind = if pressed || is_open {
            GlassKind::BtnSecondaryActive
        } else if hovered {
            GlassKind::BtnSecondaryHover
        } else {
            GlassKind::BtnSecondary
        };
        paint_liquid_glass_surface(ui.painter(), rect, 9.0, gkind, None);
    } else {
        paint_bordered_rect(ui.painter(), rect, 9.0, bg, Some(border_col));
    }

    let cy = rect.center().y;
    let mut x = rect.min.x + pad_x;
    if let Some((sw_fill, sw_ring)) = swatch {
        let sc = pos2(x + 4.8, cy);
        ui.painter().circle_filled(sc, 4.8, sw_fill);
        ui.painter()
            .circle_stroke(sc, 4.8, Stroke::new(1.2_f32, sw_ring));
        x += swatch_space;
    }

    ui.painter()
        .text(pos2(x, cy), Align2::LEFT_CENTER, text, font_id, fg);

    paint_vector_chevron(
        ui.painter(),
        pos2(rect.max.x - pad_x - 3.0, cy),
        is_open,
        fg,
    );

    (enabled && resp.clicked(), rect)
}

#[allow(clippy::too_many_arguments)]
fn draw_pill_button(
    ui: &mut Ui,
    text: &str,
    kind: BtnKind,
    p: &Palette,
    enabled: bool,
    font_size: f32,
    pad: Vec2,
    radius: f32,
) -> bool {
    // 量化按钮字号至标准 3 档（10.5 / 11.5 / 12.5），大幅削减 GPU Font Atlas 字形纹理内存占用
    let q_font = if font_size <= 11.0 {
        10.5
    } else if font_size <= 12.0 {
        11.5
    } else {
        12.5
    };
    let font_id = FontId::new(q_font, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE);
    let desired = vec2(
        (galley.size().x + pad.x * 2.0).ceil(),
        (galley.size().y + pad.y * 2.0).ceil().max(22.0),
    );

    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let pressed = enabled && resp.is_pointer_button_down_on();
    let hovered = enabled && resp.hovered();

    let (bg, fg, border_opt) = if !enabled {
        (p.disabled_bg, p.disabled_fg, Some(p.disabled_border))
    } else {
        match kind {
            BtnKind::Primary => {
                let fill = if pressed {
                    p.accent_active
                } else if hovered {
                    p.accent_hover
                } else {
                    p.accent
                };
                (fill, p.on_accent, None)
            }
            BtnKind::Secondary => {
                let fill = if pressed {
                    p.btn_sec_active
                } else if hovered {
                    p.btn_sec_hover
                } else {
                    p.btn_sec_bg
                };
                (fill, p.btn_sec_fg, Some(p.btn_sec_border))
            }
            BtnKind::Danger => {
                let fill = if pressed {
                    p.btn_danger_active
                } else if hovered {
                    p.btn_danger_hover
                } else {
                    p.btn_danger_bg
                };
                (fill, p.btn_danger_fg, Some(p.btn_danger_border))
            }
        }
    };

    let draw_rect = if pressed {
        rect.translate(vec2(0.0, 0.5))
    } else {
        rect
    };
    if p.is_glass && enabled {
        let gkind = match kind {
            BtnKind::Primary => {
                if pressed {
                    GlassKind::BtnPrimaryActive
                } else if hovered {
                    GlassKind::BtnPrimaryHover
                } else {
                    GlassKind::BtnPrimary
                }
            }
            BtnKind::Secondary => {
                if pressed {
                    GlassKind::BtnSecondaryActive
                } else if hovered {
                    GlassKind::BtnSecondaryHover
                } else {
                    GlassKind::BtnSecondary
                }
            }
            BtnKind::Danger => {
                if pressed {
                    GlassKind::BtnDangerActive
                } else if hovered {
                    GlassKind::BtnDangerHover
                } else {
                    GlassKind::BtnDanger
                }
            }
        };
        paint_liquid_glass_surface(ui.painter(), draw_rect, radius, gkind, None);
    } else {
        paint_bordered_rect(ui.painter(), draw_rect, radius, bg, border_opt);
    }
    ui.painter().text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        text,
        font_id,
        fg,
    );

    enabled && resp.clicked()
}

fn draw_admin_badge(ui: &mut Ui, text: &str, is_admin_now: bool, p: &Palette) {
    let font_id = FontId::new(12.5, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE);
    let dot_space = 11.5;
    let pad_x = 12.0;
    let size = vec2(
        (galley.size().x + pad_x * 2.0 + dot_space).ceil(),
        (galley.size().y + 10.0).ceil().max(27.0),
    );
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());

    let (bg, fg, border_col, dot_col) = if is_admin_now {
        let dc = if matches!(p.mode, ThemeMode::MinimalBlack | ThemeMode::MinimalWhite) {
            p.admin_pro_fg
        } else {
            p.success
        };
        (p.admin_pro_bg, p.admin_pro_fg, p.admin_pro_border, dc)
    } else {
        let dc = if matches!(p.mode, ThemeMode::MinimalBlack | ThemeMode::MinimalWhite) {
            p.admin_std_fg
        } else {
            p.warning
        };
        (p.admin_std_bg, p.admin_std_fg, p.admin_std_border, dc)
    };

    if p.is_glass {
        let gkind = if is_admin_now {
            GlassKind::BadgeAdminPro
        } else {
            GlassKind::BadgeAdminStd
        };
        paint_liquid_glass_surface(ui.painter(), rect, size.y * 0.5, gkind, None);
    } else {
        paint_bordered_rect(ui.painter(), rect, size.y * 0.5, bg, Some(border_col));
    }

    let cy = rect.center().y;
    let dot_cx = rect.min.x + pad_x + 3.2;
    ui.painter().circle_filled(pos2(dot_cx, cy), 3.2, dot_col);
    ui.painter().text(
        pos2(rect.min.x + pad_x + dot_space, cy),
        Align2::LEFT_CENTER,
        text,
        font_id,
        fg,
    );
}

fn paint_radio_indicator(
    painter: &Painter,
    center: Pos2,
    selected: bool,
    ring_col: Color32,
    dot_col: Color32,
) {
    painter.circle_stroke(center, 6.8, Stroke::new(1.5_f32, ring_col));
    if selected {
        painter.circle_filled(center, 3.4, dot_col);
    }
}

fn paint_checkbox(painter: &Painter, center: Pos2, checked: bool, p: &Palette) {
    let box_rect = Rect::from_center_size(center, vec2(15.0, 15.0));
    let (fill, border) = if checked {
        (p.accent, p.accent)
    } else {
        (p.input_bg, p.input_border)
    };
    paint_bordered_rect(painter, box_rect, 4.0, fill, Some(border));
    if checked {
        paint_vector_check(painter, center, 4.8, 1.7, p.on_accent);
    }
}

fn ping_state_color(state: PingState, p: &Palette) -> Color32 {
    match state {
        PingState::Testing => p.accent,
        PingState::Fast => p.success,
        PingState::Mid => p.accent,
        PingState::Slow => p.warning,
        PingState::Fail => p.danger,
        PingState::Idle => p.text_muted,
    }
}

fn measure_ping_pill_width(ui: &Ui, lang: Lang) -> f32 {
    let font_id = FontId::new(11.5, FontFamily::Proportional);
    let timeout_lbl = tr("超时", lang);
    let samples = [
        tr_args("主:{a} / 备:{b}", &[("a", "999ms"), ("b", "999ms")], lang),
        tr_args(
            "主:{a} / 备:{b}",
            &[("a", timeout_lbl.as_str()), ("b", timeout_lbl.as_str())],
            lang,
        ),
        tr("测速中...", lang),
    ];
    let max_text_w = samples
        .into_iter()
        .map(|s| {
            ui.painter()
                .layout_no_wrap(s, font_id.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    (max_text_w + 20.0).ceil().clamp(142.0, 176.0)
}

fn truncate_text_to_width(ui: &Ui, text: &str, font_id: &FontId, max_w: f32) -> (String, bool) {
    if text.is_empty() || max_w <= 10.0 {
        return (String::new(), false);
    }
    let full_g = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE);
    if full_g.size().x <= max_w {
        return (text.to_string(), false);
    }

    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        let g = ui
            .painter()
            .layout_no_wrap(cand, font_id.clone(), Color32::WHITE);
        if g.size().x <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let truncated = if lo > 0 {
        chars[..lo].iter().collect::<String>() + "…"
    } else {
        "…".to_string()
    };
    (truncated, true)
}

fn resolve_entry_ipv6(item: &DnsEntry) -> Option<(String, String)> {
    if !item.ipv6_primary.trim().is_empty() {
        Some((
            item.ipv6_primary.trim().to_string(),
            item.ipv6_secondary.trim().to_string(),
        ))
    } else {
        preset_ipv6_and_doh(&item.primary)
            .0
            .map(|(p6, s6)| (p6.to_string(), s6.to_string()))
    }
}

struct DnsRowOutcome {
    select_clicked: bool,
    toggle_check: bool,
    delete_clicked: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_dns_row(
    ui: &mut Ui,
    row_w: f32,
    row_h: f32,
    item: &DnsEntry,
    has_imp: bool,
    selected: bool,
    checked: bool,
    badge: &PingBadge,
    p: &Palette,
    lang: Lang,
    interactive: bool,
    pill_w: f32,
) -> DnsRowOutcome {
    let mut outcome = DnsRowOutcome {
        select_clicked: false,
        toggle_check: false,
        delete_clicked: false,
    };

    let sense = if interactive {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, row_h), sense);
    if interactive && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let cy = rect.center().y;
    let pad_x = 12.0;
    let mut x_cur = rect.min.x + pad_x;

    let chk_rect = if has_imp && item.imported {
        Some(Rect::from_center_size(pos2(x_cur + 11.0, cy), vec2(24.0, row_h)))
    } else {
        None
    };
    if has_imp {
        x_cur += 26.0;
    }

    let del_col_w = 24.0;
    let del_rect = if item.imported {
        Some(Rect::from_center_size(
            pos2(rect.max.x - pad_x - del_col_w * 0.5, cy),
            vec2(del_col_w + 4.0, row_h),
        ))
    } else {
        None
    };

    let del_hovered = interactive
        && del_rect
            .zip(pointer_pos)
            .map(|(r, pos)| r.contains(pos))
            .unwrap_or(false);

    if interactive && resp.clicked() {
        let click_pos = ui.input(|i| i.pointer.interact_pos());
        if let (Some(dr), Some(cp)) = (del_rect, click_pos) {
            if dr.contains(cp) {
                outcome.delete_clicked = true;
            }
        }
        if !outcome.delete_clicked {
            if let (Some(cr), Some(cp)) = (chk_rect, click_pos) {
                if cr.contains(cp) {
                    outcome.toggle_check = true;
                }
            }
        }
        if !outcome.delete_clicked && !outcome.toggle_check {
            outcome.select_clicked = true;
        }
    }

    if p.is_glass {
        let gkind = if selected {
            GlassKind::RowSelected
        } else if interactive && resp.hovered() {
            GlassKind::RowHover
        } else {
            GlassKind::Row
        };
        paint_liquid_glass_surface(ui.painter(), rect, 9.0, gkind, None);
    } else {
        let (bg, border) = if selected {
            (p.row_selected, p.row_sel_border)
        } else if interactive && resp.hovered() {
            (p.row_hover, p.row_hover_border)
        } else {
            (p.row_bg, p.row_border)
        };
        paint_bordered_rect(ui.painter(), rect, 9.0, bg, Some(border));
    }

    if let Some(cr) = chk_rect {
        paint_checkbox(ui.painter(), cr.center(), checked, p);
    }

    let radio_cx = x_cur + 11.0;
    let ring_col = if selected {
        p.accent
    } else if interactive && resp.hovered() {
        p.text_sub
    } else {
        p.text_muted
    };
    paint_radio_indicator(ui.painter(), pos2(radio_cx, cy), selected, ring_col, p.accent);
    x_cur += 26.0;

    let pill_h = 24.0;
    if let Some(dr) = del_rect {
        let del_fg = if del_hovered { p.danger } else { p.text_muted };
        paint_vector_cross(ui.painter(), dr.center(), 4.0, 1.5, del_fg);
    }

    let ping_right = if has_imp {
        rect.max.x - pad_x - del_col_w - 6.0
    } else {
        rect.max.x - pad_x
    };

    let ping_rect = Rect::from_min_max(
        pos2(ping_right - pill_w, cy - pill_h * 0.5),
        pos2(ping_right, cy + pill_h * 0.5),
    );
    if p.is_glass {
        paint_liquid_glass_surface(
            ui.painter(),
            ping_rect,
            pill_h * 0.5,
            GlassKind::PingCapsule,
            None,
        );
    } else {
        paint_bordered_rect(
            ui.painter(),
            ping_rect,
            pill_h * 0.5,
            p.ping_bg,
            Some(p.ping_border),
        );
    }
    let ping_font = FontId::new(11.5, FontFamily::Proportional);
    let ping_full = tr(&badge.text, lang);
    let (ping_shown, _) =
        truncate_text_to_width(ui, &ping_full, &ping_font, (pill_w - 12.0).max(24.0));
    ui.painter().text(
        ping_rect.center(),
        Align2::CENTER_CENTER,
        &ping_shown,
        ping_font,
        ping_state_color(badge.state, p),
    );

    // 统一双行清晰结构：上行展示 [地区标签] + 服务名称 + IPv4 主/备；下行展示完整 IPv6 或明确标注“无 IPv6”
    let avail_mid = (ping_rect.min.x - 10.0 - x_cur).max(140.0);
    let prefix_w = if lang == Lang::En { 24.0 } else { 19.0 };
    let min_ip_col_w = 104.0 + prefix_w;
    let name_col_w = if avail_mid >= min_ip_col_w * 2.0 + 115.0 {
        (avail_mid * 0.36).clamp(115.0, 210.0)
    } else {
        (avail_mid - min_ip_col_w * 2.0).clamp(88.0, 145.0)
    };
    let ip_col_w = ((avail_mid - name_col_w) * 0.5).max(106.0);

    let raw_name = if item.imported {
        item.name.clone()
    } else {
        tr(&item.name, lang)
    };
    let text_font = FontId::new(12.5, FontFamily::Proportional);
    let prefix_font = FontId::new(11.5, FontFamily::Proportional);

    let ipv6_pair = resolve_entry_ipv6(item);
    let top_y = rect.min.y + 16.5;
    let bot_y = rect.min.y + 36.5;

    // 左侧第一行：服务名称；左侧第二行：所属国家/地区徽章（统一结构，港澳台可直观区分香港/澳門/台灣）
    let (name_shown, name_trunc) =
        truncate_text_to_width(ui, &raw_name, &text_font, (name_col_w - 8.0).max(32.0));
    ui.painter().text(
        pos2(x_cur, top_y),
        Align2::LEFT_CENTER,
        &name_shown,
        text_font.clone(),
        p.text_main,
    );

    let region_label = if item.region.is_empty() {
        tr("自定义", lang)
    } else {
        item.region.clone()
    };
    let reg_font = FontId::new(10.5, FontFamily::Proportional);
    let reg_max_w = (name_col_w - 14.0).max(28.0);
    let (reg_shown, _) = truncate_text_to_width(ui, &region_label, &reg_font, reg_max_w);
    let reg_txt_w = ui
        .painter()
        .layout_no_wrap(reg_shown.clone(), reg_font.clone(), p.accent)
        .size()
        .x;
    let reg_rect = Rect::from_min_size(
        pos2(x_cur, bot_y - 8.0),
        vec2((reg_txt_w + 10.0).min(name_col_w - 6.0), 16.0),
    );
    paint_bordered_rect(
        ui.painter(),
        reg_rect,
        4.0,
        p.accent_soft,
        Some(if p.is_glass {
            p.row_border
        } else {
            p.divider
        }),
    );
    ui.painter().text(
        reg_rect.center(),
        Align2::CENTER_CENTER,
        &reg_shown,
        reg_font,
        if p.is_glass || p.is_dark {
            p.text_sub
        } else {
            p.accent
        },
    );

    // 上行右侧：IPv4 主 / 备
    let pri_x = x_cur + name_col_w;
    ui.painter().text(
        pos2(pri_x, top_y),
        Align2::LEFT_CENTER,
        tr("主", lang),
        prefix_font.clone(),
        p.text_muted,
    );
    let pri_max_w = (ip_col_w - prefix_w - 6.0).max(24.0);
    let (pri_shown, pri_trunc) = truncate_text_to_width(ui, &item.primary, &text_font, pri_max_w);
    ui.painter().text(
        pos2(pri_x + prefix_w, top_y),
        Align2::LEFT_CENTER,
        &pri_shown,
        text_font.clone(),
        p.text_main,
    );

    let sec_x = pri_x + ip_col_w;
    let mut sec_trunc = false;
    if sec_x + prefix_w + 24.0 < ping_rect.min.x {
        let empty_lbl = tr("（空）", lang);
        let sec_val = if item.secondary.is_empty() {
            empty_lbl.as_str()
        } else {
            item.secondary.as_str()
        };
        ui.painter().text(
            pos2(sec_x, top_y),
            Align2::LEFT_CENTER,
            tr("备", lang),
            prefix_font.clone(),
            p.text_muted,
        );
        let sec_max_w = (ping_rect.min.x - 8.0 - (sec_x + prefix_w)).max(24.0);
        let (sec_shown, truncated) = truncate_text_to_width(ui, sec_val, &text_font, sec_max_w);
        sec_trunc = truncated;
        ui.painter().text(
            pos2(sec_x + prefix_w, top_y),
            Align2::LEFT_CENTER,
            sec_shown,
            text_font,
            p.text_sub,
        );
    }

    // 下行右侧：明确展示 IPv6 地址，无 IPv6 时清晰标注“无 IPv6”
    let v6_font = FontId::new(10.5, FontFamily::Proportional);
    let (v6_str, v6_color) = if let Some((v6_p, v6_s)) = ipv6_pair.as_ref() {
        let text = if v6_s.is_empty() {
            format!("IPv6  {v6_p}")
        } else {
            format!("IPv6  {v6_p}  /  {v6_s}")
        };
        (text, p.text_sub)
    } else {
        (format!("IPv6  {}", tr("无 IPv6", lang)), p.text_muted)
    };
    let v6_max_w = (ping_rect.min.x - 10.0 - pri_x).max(60.0);
    let (v6_shown, v6_trunc) = truncate_text_to_width(ui, &v6_str, &v6_font, v6_max_w);
    ui.painter().text(
        pos2(pri_x, bot_y),
        Align2::LEFT_CENTER,
        v6_shown,
        v6_font,
        v6_color,
    );

    if name_trunc || pri_trunc || sec_trunc || v6_trunc {
        let ipv4_full = if item.secondary.is_empty() {
            item.primary.clone()
        } else {
            format!("{} / {}", item.primary, item.secondary)
        };
        resp.on_hover_text(format!("{raw_name} [{region_label}]\nIPv4: {ipv4_full}\n{v6_str}"));
    }

    outcome
}
