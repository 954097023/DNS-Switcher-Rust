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
    load_imported_dns, load_saved_theme_and_lang, new_import_id, preset_dns_list,
    save_imported_dns, save_prefs, sort_dns_entries, DnsEntry, LogRecord, LogTag, NetworkInfo,
    PendingAction, PingBadge, PingState, APP_COPYRIGHT, APP_COPYRIGHT_UI, APP_FILE_VERSION,
    APP_VERSION, HANDOVER_TIMEOUT_SEC,
};
use crate::network::{
    apply_dns_dhcp, apply_dns_static, flush_dns_cache, format_ping_single, get_active_network_info,
    parse_custom_dns_input, ping_ipv4, resolve_target_adapter,
};
use crate::table_import::{parse_dns_table_file, ImportedDnsRow};
use crate::theme::{
    apply_theme_to_egui, liquid_glass_card_shape, liquid_glass_popup_shape,
    paint_liquid_glass_backdrop, paint_liquid_glass_surface, palette, GlassKind, Palette,
    ThemeMode, ALL_THEMES,
};
use crate::win_sys::{
    apply_window_backdrop, generate_unique_hex, is_admin, is_windows_10, now_timestamp_str,
    pick_table_file_dialog, relaunch_as_admin, trim_process_memory,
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
    if thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(f)
        .is_err()
    {
        // 极端系统资源受限下的安全兜底
        let _ = thread::Builder::new().spawn(|| {});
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
}

#[derive(Debug, Clone)]
struct ModalDialog {
    title: String,
    message: String,
    icon: ModalIcon,
    confirm_action: Option<ConfirmAction>,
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
    label: String,
    p_ip: String,
    s_ip: String,
    p_badge: String,
    s_badge: String,
}

enum AppEvent {
    Log(String, LogTag),
    NetworkRefreshed {
        seq: u64,
        silent: bool,
        info: NetworkInfo,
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
    PingRowUpdated {
        key: String,
        badge: PingBadge,
    },
    PingAllFinished {
        log_msg: String,
        tag: LogTag,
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
    busy: bool,
    import_dialog_open: bool,

    // 网络状态卡片字段
    net_connected_flag: Option<bool>,
    net_connected: String,
    net_adapter: String,
    net_dns_mode: String,
    net_primary: String,
    net_secondary: String,
    refresh_seq: u64,
    refresh_inflight: usize,

    // DNS 列表状态
    presets: Vec<DnsEntry>,
    imported_dns: Vec<DnsEntry>,
    checked_dns_ids: HashSet<String>,
    selected_dns: String,
    custom_dns_input: String,
    ping_badges: HashMap<String, PingBadge>,

    // 执行日志
    log_records: Vec<LogRecord>,
    log_dirty_scroll: bool,

    // 模态弹窗 & 提权交接
    modal: Option<ModalDialog>,
    pending_startup_action: Option<(Instant, PendingAction)>,
    elevate_handover: Option<ElevateHandover>,

    // 原生 DWM 亚克力背景同步 & 低内存冷页回收调度
    backdrop_synced_theme: Option<ThemeMode>,
    backdrop_retry_left: u8,
    next_mem_trim_at: Option<Instant>,

    // 窗口首次定位：进程启动（含提权重启后的新进程）后自动居中一次
    window_centered: bool,

    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
}

impl DnsSwitcherApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        pending_action: Option<PendingAction>,
        icon_rgba64: Vec<u8>,
    ) -> Self {
        let (mut theme_mode, lang) = load_saved_theme_and_lang();
        // Windows 10 下液态玻璃会导致系统标题栏与窗口边框渲染异常，启动时回退为默认深色主题；
        // Windows 11 保持原有主题逻辑不变。
        if is_windows_10() && theme_mode == ThemeMode::LiquidGlass {
            theme_mode = ThemeMode::Dark;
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

        let presets = preset_dns_list();
        let imported_dns = load_imported_dns();
        let mut ping_badges = HashMap::with_capacity(presets.len() + imported_dns.len() + 1);
        for item in presets.iter().chain(imported_dns.iter()) {
            ping_badges.insert(item.id.clone(), PingBadge::default());
        }
        ping_badges.insert("custom".to_string(), PingBadge::default());

        let is_admin_mode = is_admin();

        let mut app = Self {
            logo_texture,
            theme_mode,
            theme_menu_open: false,
            theme_btn_rect: None,
            lang,
            lang_menu_open: false,
            lang_btn_rect: None,
            is_admin_mode,
            busy: false,
            import_dialog_open: false,
            net_connected_flag: None,
            net_connected: "检测中...".to_string(),
            net_adapter: "-".to_string(),
            net_dns_mode: "-".to_string(),
            net_primary: "-".to_string(),
            net_secondary: "-".to_string(),
            refresh_seq: 0,
            refresh_inflight: 0,
            presets,
            imported_dns,
            checked_dns_ids: HashSet::new(),
            selected_dns: "google".to_string(),
            custom_dns_input: "1.1.1.1,1.0.0.1".to_string(),
            ping_badges,
            log_records: Vec::with_capacity(8),
            log_dirty_scroll: false,
            modal: None,
            pending_startup_action: pending_action
                .map(|act| (Instant::now() + Duration::from_millis(400), act)),
            elevate_handover: None,
            backdrop_synced_theme: None,
            backdrop_retry_left: 12,
            next_mem_trim_at: Some(Instant::now() + Duration::from_millis(650)),
            window_centered: false,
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

    fn show_about_modal(&mut self) {
        let body = tr_args(
            "产品名称：玖九 DNS 切换工具（JoJiu DNS Switcher）\n当前版本：v{v}（文件版本 {fv}）\n运行架构：Windows x64 原生轻量版\n版权信息：{c}",
            &[
                ("v", APP_VERSION),
                ("fv", APP_FILE_VERSION),
                ("c", APP_COPYRIGHT),
            ],
            self.lang,
        );
        self.show_info_modal("关于软件", body, ModalIcon::Info);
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
        self.modal = Some(ModalDialog {
            title: title.into(),
            message: message.into(),
            icon,
            confirm_action: None,
        });
    }

    fn show_confirm_modal(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        icon: ModalIcon,
        action: ConfirmAction,
    ) {
        self.modal = Some(ModalDialog {
            title: title.into(),
            message: message.into(),
            icon,
            confirm_action: Some(action),
        });
    }

    fn begin_task(&mut self) -> bool {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return false;
        }
        self.busy = true;
        true
    }

    fn end_task(&mut self) {
        self.busy = false;
    }

    fn set_theme(&mut self, ctx: &egui::Context, new_mode: ThemeMode) {
        // Windows 10 不支持液态玻璃，禁止切换，避免标题栏与边框渲染异常。
        if is_windows_10() && new_mode == ThemeMode::LiquidGlass {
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
        save_prefs(self.theme_mode, self.lang);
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
            let info = get_active_network_info();
            let _ = tx.send(AppEvent::NetworkRefreshed {
                seq: my_seq,
                silent,
                info,
            });
            ctx_clone.request_repaint();
        });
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

    fn launch_elevated(&mut self, payload: PendingAction, fail_msg: &str) {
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
            let payload = PendingAction {
                action: "switch_static".to_string(),
                choice: Some(self.selected_dns.clone()),
                custom_raw: Some(self.custom_dns_input.clone()),
            };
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
        spawn_worker(move || {
            let (ok, msg) = match resolve_target_adapter() {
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
                    let (res_ok, res_msg) =
                        apply_dns_static(alias, &primary, &secondary, info.if_index);
                    if res_ok {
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
            let payload = PendingAction {
                action: "restore_dhcp".to_string(),
                choice: None,
                custom_raw: None,
            };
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
        spawn_worker(move || {
            let (ok, full_msg) = match resolve_target_adapter() {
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
                        let (flush_ok, flush_msg) = flush_dns_cache();
                        let flush_txt = if flush_ok {
                            "并已自动刷新 DNS 缓存".to_string()
                        } else {
                            format!("（自动刷新 DNS 缓存提示：{flush_msg}）")
                        };
                        let msg =
                            format!("已将【{adapter}】切换回自动获取 DNS（DHCP）{flush_txt}。");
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

    fn on_ping_all_dns(&mut self, ctx: &egui::Context) {
        if self.busy {
            self.append_log("当前有任务正在执行，请稍候...", LogTag::Warn);
            return;
        }

        let mut targets: Vec<PingTarget> = self
            .all_dns_items()
            .map(|item| PingTarget {
                key: item.id.clone(),
                label: item.name.clone(),
                primary: item.primary.clone(),
                secondary: item.secondary.clone(),
            })
            .collect();

        match parse_custom_dns_input(&self.custom_dns_input) {
            Ok((pri, sec)) => {
                targets.push(PingTarget {
                    key: "custom".to_string(),
                    label: "自定义 DNS".to_string(),
                    primary: pri,
                    secondary: sec.unwrap_or_default(),
                });
            }
            Err(_) => {
                self.ping_badges.insert(
                    "custom".to_string(),
                    PingBadge {
                        text: "格式无效".to_string(),
                        state: PingState::Fail,
                    },
                );
            }
        }

        if !self.begin_task() {
            return;
        }

        for t in &targets {
            self.ping_badges.insert(
                t.key.clone(),
                PingBadge {
                    text: "测速中...".to_string(),
                    state: PingState::Testing,
                },
            );
        }

        self.append_log(
            format!(
                "开始并发 Ping 全部 DNS（同时检测主 DNS 与备 DNS，共 {} 组）...",
                targets.len()
            ),
            LogTag::Info,
        );

        let tx = self.tx.clone();
        let ctx_clone = ctx.clone();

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
                                        .spawn_scoped(inner, move || ping_ipv4(s_ip, 1000))
                                        .ok();
                                    let pri_r = ping_ipv4(p_ip, 1000);
                                    let sec_r =
                                        h_sec.map(|h| h.join().unwrap_or((false, None)));
                                    (pri_r, sec_r)
                                })
                            } else {
                                (ping_ipv4(p_ip, 1000), None)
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
                                    label: target.label,
                                    p_ip: target.primary,
                                    s_ip: target.secondary,
                                    p_badge,
                                    s_badge,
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
                "并发 Ping 测速完成（耗时 {:.2}s） -> {}",
                elapsed,
                parts.join(" | ")
            );
            let _ = tx.send(AppEvent::PingAllFinished {
                log_msg,
                tag: LogTag::Ok,
            });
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
        spawn_worker(move || {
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
                updated += 1;
            } else {
                self.imported_dns.push(DnsEntry {
                    id: new_import_id(),
                    name: e.name,
                    primary: e.primary,
                    secondary: e.secondary,
                    imported: true,
                });
                added += 1;
            }
        }

        sort_dns_entries(&mut self.imported_dns);
        self.imported_dns.shrink_to_fit();
        save_imported_dns(&self.imported_dns);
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

    fn handle_modal_confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteSingleDns { id, name } => {
                self.imported_dns.retain(|x| x.id != id);
                self.imported_dns.shrink_to_fit();
                self.checked_dns_ids.remove(&id);
                if self.selected_dns == id {
                    self.selected_dns = "google".to_string();
                }
                save_imported_dns(&self.imported_dns);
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
                    self.selected_dns = "google".to_string();
                }
                save_imported_dns(&self.imported_dns);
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
                    self.selected_dns = "google".to_string();
                }
                save_imported_dns(&self.imported_dns);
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
                let payload = PendingAction {
                    action: "elevate_only".to_string(),
                    choice: None,
                    custom_raw: None,
                };
                self.launch_elevated(payload, "未能提升为管理员身份（可能已取消 UAC 提示）。");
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
                AppEvent::NetworkRefreshed { seq, silent, info } => {
                    self.refresh_inflight = self.refresh_inflight.saturating_sub(1);
                    if seq != self.refresh_seq {
                        continue;
                    }
                    if !info.connected {
                        self.net_connected_flag = Some(false);
                        self.net_connected = "未连接".to_string();
                        self.net_adapter = info.adapter_display.clone();
                        self.net_dns_mode = info.dns_mode.clone();
                        self.net_primary = "-".to_string();
                        self.net_secondary = "-".to_string();
                        if !silent {
                            let detail = info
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
                    } else {
                        self.net_connected_flag = Some(true);
                        self.net_connected = "已连接".to_string();
                        self.net_adapter = info.adapter_display.clone();
                        self.net_dns_mode = info.dns_mode.clone();
                        self.net_primary = info.primary_dns.clone();
                        self.net_secondary = info.secondary_dns.clone();
                        if info.degraded && !silent {
                            let note = info.note.unwrap_or_default();
                            self.append_log(
                                format!("未能完整读取网卡详情，当前显示为降级信息：{note}"),
                                LogTag::Warn,
                            );
                        } else if !silent {
                            self.append_log(
                                format!(
                                    "网络状态已刷新：适配器【{}】，DNS 模式【{}】，主 DNS：{} / 备 DNS：{}。",
                                    info.adapter_display,
                                    info.dns_mode,
                                    info.primary_dns,
                                    info.secondary_dns
                                ),
                                LogTag::Ok,
                            );
                        }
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
                    self.refresh_network_status(ctx, true);
                    self.schedule_memory_trim(900);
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
                AppEvent::PingRowUpdated { key, badge } => {
                    self.ping_badges.insert(key, badge);
                }
                AppEvent::PingAllFinished { log_msg, tag } => {
                    self.end_task();
                    self.append_log(log_msg, tag);
                    self.schedule_memory_trim(800);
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
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                    }
                }

                ui.add_space(5.0);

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
                    }
                }

                ui.add_space(5.0);

                let badge_text = if self.is_admin_mode {
                    tr("管理员模式（已授权）", lang)
                } else {
                    tr("标准用户模式（按需提权）", lang)
                };
                draw_admin_badge(ui, &badge_text, self.is_admin_mode, p);

                ui.add_space(5.0);

                if draw_pill_button(
                    ui,
                    &tr("提升为管理员", lang),
                    BtnKind::Secondary,
                    p,
                    !self.is_admin_mode && !modal_open,
                    12.0,
                    vec2(10.5, 4.5),
                    9.0,
                ) {
                    self.on_elevate_once();
                }

                let avail_w = (ui.available_width() - 6.0).max(0.0);
                if avail_w > 36.0 {
                    let (hdr_rect, hdr_resp) =
                        ui.allocate_exact_size(vec2(avail_w, 40.0), Sense::click());
                    let title_full = tr("DNS 切换工具", lang);
                    let title_font = FontId::new(18.5, FontFamily::Proportional);
                    let (title_shown, _) =
                        truncate_text_to_width(ui, &title_full, &title_font, avail_w);

                    if avail_w >= 110.0 {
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
                        let sub_font = FontId::new(11.0, FontFamily::Proportional);
                        let (sub_shown, sub_trunc) =
                            truncate_text_to_width(ui, &sub_full, &sub_font, avail_w);
                        ui.painter().text(
                            pos2(hdr_rect.min.x, hdr_rect.min.y + 30.5),
                            Align2::LEFT_CENTER,
                            &sub_shown,
                            sub_font,
                            p.text_sub,
                        );
                        if !modal_open && hdr_resp.clicked() {
                            open_about = true;
                        }
                        if sub_trunc {
                            hdr_resp.on_hover_text(format!(
                                "{sub_full}\n{}",
                                tr("点击查看版本与版权信息", lang)
                            ));
                        } else {
                            hdr_resp.on_hover_text(tr("点击查看版本与版权信息", lang));
                        }
                    } else {
                        ui.painter().text(
                            pos2(hdr_rect.min.x, hdr_rect.center().y),
                            Align2::LEFT_CENTER,
                            &title_shown,
                            title_font,
                            p.text_main,
                        );
                    }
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

            let tiles: [(&str, String, Color32, bool); 5] = [
                (
                    "连接状态",
                    conn_disp,
                    conn_color,
                    self.net_connected_flag == Some(true),
                ),
                ("网络适配器", adapter_disp, p.val_media, false),
                ("DNS 模式", mode_disp, p.val_mode, false),
                ("主 DNS", pri_disp, p.val_pri, false),
                ("备 DNS", sec_disp, p.val_sec, false),
            ];

            let gap = 7.0;
            let total_w = ui.available_width();
            let tile_w = ((total_w - gap * 4.0) / 5.0).max(62.0);
            let tile_h = 50.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (k_zh, val_str, val_col, show_dot) in tiles {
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

                    let k_label = tr(k_zh, lang);
                    ui.painter().text(
                        pos2(rect.min.x + 11.0, rect.min.y + 15.0),
                        Align2::LEFT_CENTER,
                        &k_label,
                        FontId::new(11.5, FontFamily::Proportional),
                        p.text_muted,
                    );

                    let val_font = FontId::new(13.0, FontFamily::Proportional);
                    let dot_offset = if show_dot {
                        let dot_col =
                            if matches!(p.mode, ThemeMode::MinimalBlack | ThemeMode::MinimalWhite) {
                                p.success
                            } else {
                                val_col
                            };
                        ui.painter().circle_filled(
                            pos2(rect.min.x + 15.0, rect.min.y + 36.0),
                            3.4,
                            dot_col,
                        );
                        11.5
                    } else {
                        0.0
                    };

                    let max_val_w = (tile_w - 22.0 - dot_offset).max(16.0);
                    let (shown_val, truncated) =
                        truncate_text_to_width(ui, &val_str, &val_font, max_val_w);
                    ui.painter().text(
                        pos2(rect.min.x + 11.0 + dot_offset, rect.min.y + 36.0),
                        Align2::LEFT_CENTER,
                        &shown_val,
                        val_font,
                        val_col,
                    );
                    if truncated {
                        resp.on_hover_text(val_str);
                    }
                }
            });
        });
    }

    fn render_dns_card(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();
        let imp_count = self.imported_dns.len();
        let chk_count = self.checked_dns_ids.len();

        let rem_before_dns = ui.available_height();
        let fixed_dns_parts_h = 150.0;
        let reserved_log_and_footer_h = 158.0;
        let dynamic_max_list_h = (rem_before_dns
            - fixed_dns_parts_h
            - 9.0
            - reserved_log_and_footer_h)
            .clamp(116.0, 220.0);

        draw_card_frame(ui, p, |ui| {
            // 1. 卡片标题 + Excel 导入/删除工具栏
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
                draw_section_title(ui, p, &title_str);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if draw_pill_button(
                        ui,
                        &tr("清空导入", lang),
                        BtnKind::Secondary,
                        p,
                        imp_count > 0 && !self.busy && !modal_open,
                        12.0,
                        vec2(12.0, 4.5),
                        9.0,
                    ) {
                        self.request_clear_imported_dns();
                    }

                    ui.add_space(6.0);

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
                        12.0,
                        vec2(12.0, 4.5),
                        9.0,
                    ) {
                        self.request_delete_selected_dns();
                    }

                    ui.add_space(6.0);

                    if draw_pill_button(
                        ui,
                        &tr("导入 Excel", lang),
                        BtnKind::Secondary,
                        p,
                        !self.busy && !self.import_dialog_open && !modal_open,
                        12.0,
                        vec2(12.0, 4.5),
                        9.0,
                    ) {
                        let ctx = ui.ctx().clone();
                        self.on_import_dns_excel(&ctx);
                    }
                });
            });

            ui.add_space(8.0);

            // 2. DNS 预设 + 导入项可滚动列表
            let has_imp = imp_count > 0;
            let total_rows = self.presets.len() + imp_count;
            let row_h = 38.0;
            let row_gap = 6.0;
            let exact_list_h = if total_rows == 0 {
                row_h
            } else {
                total_rows as f32 * row_h + (total_rows.saturating_sub(1)) as f32 * row_gap
            };
            let view_h = exact_list_h.min(dynamic_max_list_h);
            let scroll_active = exact_list_h > view_h + 0.5;

            let mut clicked_select: Option<String> = None;
            let mut toggled_check: Option<String> = None;
            let mut clicked_delete: Option<String> = None;

            ui.push_id("dns_server_scroll_list", |ui| {
                ScrollArea::vertical()
                    .max_height(view_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = row_gap;
                        let row_w = ui.available_width();

                        for item in self.presets.iter().chain(self.imported_dns.iter()) {
                            let selected = self.selected_dns == item.id;
                            let checked = has_imp
                                && item.imported
                                && self.checked_dns_ids.contains(&item.id);
                            let badge = self.ping_badges.get(&item.id).cloned().unwrap_or_default();

                            let outcome = draw_dns_row(
                                ui,
                                row_w,
                                row_h,
                                item,
                                has_imp,
                                selected,
                                checked,
                                &badge,
                                p,
                                lang,
                                !modal_open && !self.lang_menu_open && !self.theme_menu_open,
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

            ui.add_space(7.0);

            // 3. 自定义 DNS 行（与上方滚动区右边缘同宽对齐，英文长提示语在窄窗口下自动缩放/截断绝不溢出覆盖）
            self.render_custom_dns_row(
                ui,
                p,
                has_imp,
                scroll_active,
                !modal_open && !self.lang_menu_open && !self.theme_menu_open,
            );

            ui.add_space(10.0);

            let div_w = ui.available_width();
            let (div_rect, _) = ui.allocate_exact_size(vec2(div_w, 1.0), Sense::hover());
            ui.painter().rect_filled(div_rect, 0.0, p.divider);

            ui.add_space(10.0);

            // 4. 底部主操作按钮区
            let actions_enabled = !self.busy && !modal_open;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                if draw_pill_button(
                    ui,
                    &tr("一键切换到所选", lang),
                    BtnKind::Primary,
                    p,
                    actions_enabled,
                    12.5,
                    vec2(15.0, 5.5),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_switch_selected(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &tr("恢复自动获取 DNS", lang),
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    12.5,
                    vec2(13.0, 5.5),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_restore_dhcp(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &tr("Ping 测速", lang),
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    12.5,
                    vec2(13.0, 5.5),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_ping_all_dns(&ctx);
                }

                if draw_pill_button(
                    ui,
                    &tr("刷新 DNS 缓存", lang),
                    BtnKind::Secondary,
                    p,
                    actions_enabled,
                    12.5,
                    vec2(13.0, 5.5),
                    9.0,
                ) {
                    let ctx = ui.ctx().clone();
                    self.on_flush_dns_only(&ctx);
                }
            });
        });
    }

    fn render_custom_dns_row(
        &mut self,
        ui: &mut Ui,
        p: &'static Palette,
        has_imp: bool,
        scroll_active: bool,
        interactive: bool,
    ) {
        let lang = self.lang;
        let sb_gutter = if scroll_active { 12.0 } else { 0.0 };
        let row_w = (ui.available_width() - sb_gutter).max(200.0);
        // 行高统一为 38px（与上方预设行严格一致），内部输入框锁定 25px 高度，彻底消除高度过高接近溢出问题
        let row_h = 38.0;
        let input_h = 25.0;

        let hint_full = tr("多个地址用逗号分隔", lang);
        let hint_font = FontId::new(11.5, FontFamily::Proportional);
        let hint_natural_w = ui
            .painter()
            .layout_no_wrap(hint_full.clone(), hint_font.clone(), Color32::WHITE)
            .size()
            .x;
        let pill_w = measure_ping_pill_width(ui, lang);
        let right_reserved = 12.0 + if has_imp { 30.0 } else { 0.0 } + pill_w;

        let (row_rect, _) = ui.allocate_exact_size(vec2(row_w, row_h), Sense::hover());
        let hover_pos = ui.input(|i| i.pointer.hover_pos());
        let hovered_row = interactive
            && hover_pos
                .map(|pos| row_rect.contains(pos))
                .unwrap_or(false);
        let selected_before = self.selected_dns == "custom";

        // 1) 先绘制行背景（保证多层液态玻璃折光与高光完整置于所有子控件下方）
        if p.is_glass {
            let g_kind = if selected_before {
                GlassKind::RowSelected
            } else if hovered_row {
                GlassKind::RowHover
            } else {
                GlassKind::Row
            };
            paint_liquid_glass_surface(ui.painter(), row_rect, 9.0, g_kind, None);
        } else {
            let (bg_col, border_col) = if selected_before {
                (p.row_selected, p.row_sel_border)
            } else if hovered_row {
                (p.row_hover, p.row_hover_border)
            } else {
                (p.row_bg, p.row_border)
            };
            paint_bordered_rect(ui.painter(), row_rect, 9.0, bg_col, Some(border_col));
        }

        let cy = row_rect.center().y;
        let mut x_cur = row_rect.min.x + 12.0;
        if has_imp {
            x_cur += 26.0;
        }

        // 2) 单选圆环指示器（与上方列表行圆环中心严格同列：+11.0）
        let radio_rect = Rect::from_center_size(pos2(x_cur + 11.0, cy), vec2(22.0, row_h));
        let radio_hovered = interactive
            && hover_pos
                .map(|pos| radio_rect.contains(pos))
                .unwrap_or(false);
        let ring_col = if selected_before {
            p.accent
        } else if radio_hovered || hovered_row {
            p.text_sub
        } else {
            p.text_muted
        };
        paint_radio_indicator(
            ui.painter(),
            radio_rect.center(),
            selected_before,
            ring_col,
            p.accent,
        );
        x_cur += 26.0;

        // 3) 标题「自定义 DNS」
        let name_str = tr("自定义 DNS", lang);
        let name_font = FontId::new(13.0, FontFamily::Proportional);
        let name_g = ui
            .painter()
            .layout_no_wrap(name_str.clone(), name_font.clone(), p.text_main);
        let name_w = name_g.size().x.ceil();
        ui.painter().text(
            pos2(x_cur, cy),
            Align2::LEFT_CENTER,
            &name_str,
            name_font,
            p.text_main,
        );
        x_cur += name_w + 10.0;

        // 4) 严格限高 25px 的自适应宽度 IPv4 输入框（上下各留 6.5px 充足呼吸间距，绝不贴边溢出）
        let ping_left_x = row_rect.max.x - right_reserved;
        let mid_space = (ping_left_x - x_cur).max(116.0);
        let ideal_box_w = (mid_space - hint_natural_w - 22.0).clamp(142.0, 198.0);
        let input_box_w = ideal_box_w.min((mid_space - 14.0).max(112.0));

        let box_rect = Rect::from_min_max(
            pos2(x_cur, cy - input_h * 0.5),
            pos2(x_cur + input_box_w, cy + input_h * 0.5),
        );
        let edit_id = ui.make_persistent_id("custom_dns_ipv4_edit");
        let was_focused = ui.ctx().memory(|m| m.has_focus(edit_id));
        let init_border = if was_focused {
            p.input_focus
        } else {
            p.input_border
        };

        if p.is_glass {
            paint_liquid_glass_surface(
                ui.painter(),
                box_rect,
                6.5,
                GlassKind::RecessedWell,
                Some(init_border),
            );
        } else {
            paint_bordered_rect(ui.painter(), box_rect, 6.5, p.input_bg, Some(init_border));
        }

        let text_inner_rect = box_rect.shrink2(vec2(8.0, 2.0));
        let mut edit_triggered_select = false;
        ui.allocate_new_ui(
            egui::UiBuilder::new()
                .max_rect(text_inner_rect)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.set_clip_rect(box_rect.shrink(1.0));
                let resp = ui.add_enabled(
                    interactive,
                    egui::TextEdit::singleline(&mut self.custom_dns_input)
                        .id(edit_id)
                        .font(FontId::new(12.5, FontFamily::Proportional))
                        .text_color(p.input_fg)
                        .frame(false)
                        .margin(Margin::ZERO)
                        .min_size(vec2(text_inner_rect.width(), 0.0))
                        .desired_width(text_inner_rect.width()),
                );
                if interactive && (resp.has_focus() || resp.clicked() || resp.changed()) {
                    edit_triggered_select = true;
                }
                if resp.has_focus() != was_focused {
                    let bcol = if resp.has_focus() {
                        p.input_focus
                    } else {
                        p.input_border
                    };
                    ui.painter()
                        .rect_stroke(box_rect, Rounding::same(6.5), Stroke::new(1.0_f32, bcol));
                }
            },
        );

        // 5) 中间分隔提示语（严格限制在 [输入框右缘 + 9px .. 测速胶囊左缘 - 10px] 区间内）
        let hint_x = box_rect.max.x + 9.0;
        let hint_max_w = ping_left_x - 10.0 - hint_x;
        if hint_max_w >= 32.0 {
            let (hint_shown, hint_trunc) =
                truncate_text_to_width(ui, &hint_full, &hint_font, hint_max_w);
            ui.painter().text(
                pos2(hint_x, cy),
                Align2::LEFT_CENTER,
                &hint_shown,
                hint_font,
                p.text_muted,
            );
            if hint_trunc {
                let hint_rect =
                    Rect::from_min_max(pos2(hint_x, row_rect.min.y), pos2(ping_left_x, row_rect.max.y));
                let h_resp = ui.interact(hint_rect, ui.id().with("custom_dns_hint_tip"), Sense::hover());
                h_resp.on_hover_text(hint_full);
            }
        }

        // 6) 右侧测速胶囊徽章（与上方列表行完全同列对齐）
        let pill_h = 24.0;
        let ping_rect = Rect::from_min_max(
            pos2(ping_left_x, cy - pill_h * 0.5),
            pos2(ping_left_x + pill_w, cy + pill_h * 0.5),
        );
        let badge = self.ping_badges.get("custom").cloned().unwrap_or_default();
        if p.is_glass {
            paint_liquid_glass_surface(ui.painter(), ping_rect, pill_h * 0.5, GlassKind::PingCapsule, None);
        } else {
            paint_bordered_rect(ui.painter(), ping_rect, pill_h * 0.5, p.ping_bg, Some(p.ping_border));
        }
        ui.painter().text(
            ping_rect.center(),
            Align2::CENTER_CENTER,
            tr(&badge.text, lang),
            FontId::new(11.5, FontFamily::Proportional),
            ping_state_color(badge.state, p),
        );

        let hovered_outside_input = hovered_row
            && hover_pos
                .map(|pos| !box_rect.contains(pos))
                .unwrap_or(false);
        if hovered_outside_input {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let clicked_outside_input = interactive
            && ui.input(|i| i.pointer.primary_clicked())
            && ui
                .input(|i| i.pointer.interact_pos())
                .map(|pos| row_rect.contains(pos) && !box_rect.contains(pos))
                .unwrap_or(false);

        if edit_triggered_select || clicked_outside_input {
            self.selected_dns = "custom".to_string();
        }
    }

    fn render_log_card(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();
        // 底部预留 21px 给版本与版权状态栏
        let exact_rem_h = (ui.available_height() - 21.0).max(90.0);

        draw_card_frame_exact_height(ui, p, exact_rem_h, |ui| {
            ui.horizontal(|ui| {
                draw_section_title(ui, p, &tr("执行结果", lang));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if draw_pill_button(
                        ui,
                        &tr("清空记录", lang),
                        BtnKind::Secondary,
                        p,
                        !modal_open,
                        12.0,
                        vec2(12.0, 4.5),
                        9.0,
                    ) {
                        self.clear_logs();
                    }
                });
            });

            ui.add_space(7.0);

            let console_outer_h = ui.available_height().max(46.0);
            let scroll_max_h = (console_outer_h - 14.0).max(32.0);

            let well_bg_slot = ui.painter().add(Shape::Noop);
            let well_resp = egui::Frame::none()
                .inner_margin(Margin::symmetric(12.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(scroll_max_h);

                    ui.push_id("exec_log_scroll_area", |ui| {
                        ScrollArea::vertical()
                            .max_height(scroll_max_h)
                            .auto_shrink([false, false])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 4.0;

                                for rec in &self.log_records {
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

                                    let mut job = egui::text::LayoutJob::default();
                                    job.append(
                                        &format!("【{}】", rec.timestamp),
                                        0.0,
                                        egui::TextFormat {
                                            font_id: FontId::new(12.5, FontFamily::Proportional),
                                            color: p.text_muted,
                                            ..Default::default()
                                        },
                                    );
                                    job.append(
                                        &clean_msg,
                                        4.0,
                                        egui::TextFormat {
                                            font_id: FontId::new(12.5, FontFamily::Proportional),
                                            color: msg_col,
                                            ..Default::default()
                                        },
                                    );

                                    let resp = ui.add(egui::Label::new(job).selectable(true));
                                    if self.log_dirty_scroll {
                                        resp.scroll_to_me(Some(Align::BOTTOM));
                                    }
                                }
                                self.log_dirty_scroll = false;
                            });
                    });
                });

            let wrect = well_resp.response.rect;
            if p.is_glass {
                let mut shapes = Vec::with_capacity(3);
                shapes.push(Shape::rect_filled(wrect, Rounding::same(9.0), p.console_bg));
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
        });
    }

    fn render_footer(&mut self, ui: &mut Ui, p: &'static Palette) {
        let lang = self.lang;
        let modal_open = self.modal.is_some();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 16.0), Sense::click());
        if !modal_open && resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }

        let font = FontId::new(11.0, FontFamily::Proportional);
        let col = if !modal_open && resp.hovered() {
            p.text_sub
        } else {
            p.text_muted
        };

        let left_info = format!("{} v{APP_VERSION}", tr("玖九 DNS 切换工具", lang));
        ui.painter().text(
            pos2(rect.min.x + 4.0, rect.center().y),
            Align2::LEFT_CENTER,
            left_info,
            font.clone(),
            col,
        );
        ui.painter().text(
            pos2(rect.max.x - 4.0, rect.center().y),
            Align2::RIGHT_CENTER,
            APP_COPYRIGHT_UI,
            font,
            col,
        );

        if !modal_open
            && resp
                .on_hover_text(tr("点击查看版本与版权信息", lang))
                .clicked()
        {
            self.show_about_modal();
        }
    }

    fn render_theme_popup(&mut self, ctx: &egui::Context, p: &'static Palette) {
        if !self.theme_menu_open || self.modal.is_some() {
            return;
        }
        let Some(anchor_rect) = self.theme_btn_rect else {
            return;
        };
        let lang = self.lang;

        let mut picked_theme: Option<ThemeMode> = None;
        let mut close_menu = ctx.input(|i| i.key_pressed(Key::Escape));

        let menu_w = 160.0;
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
                        // Windows 10 下隐藏液态玻璃选项，仅 Windows 11 显示。
                        if is_windows_10() && t_mode == ThemeMode::LiquidGlass {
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
                        ui.painter().text(
                            pos2(item_rect.min.x + 28.0, item_rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::new(12.5, FontFamily::Proportional),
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
        if !self.lang_menu_open || self.modal.is_some() {
            return;
        }
        let Some(anchor_rect) = self.lang_btn_rect else {
            return;
        };

        let mut picked_lang: Option<Lang> = None;
        let mut close_menu = ctx.input(|i| i.key_pressed(Key::Escape));

        let menu_w = 128.0;
        let popup_pos = pos2(anchor_rect.min.x, anchor_rect.max.y + 4.0);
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
        let lang = self.lang;
        let is_confirm = dialog.confirm_action.is_some();

        let screen_rect = ctx.screen_rect();
        egui::Area::new(Id::new("modal_backdrop_shield"))
            .order(Order::Middle)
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

        if ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)) {
            confirmed = true;
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            cancelled = true;
        }

        let title_tr = tr(&dialog.title, lang);
        let msg_tr = tr(&dialog.message, lang);

        egui::Area::new(Id::new("styled_modal_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                // 根据标题与正文实际宽度自适应收窄弹窗横向宽度（范围 260..=324，消除右侧大片空白）
                let title_w = ui
                    .painter()
                    .layout_no_wrap(
                        title_tr.clone(),
                        FontId::new(15.0, FontFamily::Proportional),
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
                let text_col_w = title_w.max(msg_max_line_w).ceil().clamp(210.0, 276.0);
                let modal_inner_w = 36.0 + 12.0 + text_col_w;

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
                            ModalIcon::Ok => (p.success, p.admin_pro_bg),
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
                                    FontId::new(17.5, FontFamily::Proportional),
                                    glyph_fg,
                                );
                            }
                            ModalIcon::Info => {
                                ui.painter().text(
                                    ic,
                                    Align2::CENTER_CENTER,
                                    "i",
                                    FontId::new(16.5, FontFamily::Proportional),
                                    glyph_fg,
                                );
                            }
                        }

                        ui.add_space(12.0);

                        ui.vertical(|ui| {
                            ui.set_width(text_col_w);
                            ui.label(
                                RichText::new(title_tr)
                                    .size(15.0)
                                    .strong()
                                    .color(p.text_main),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                RichText::new(msg_tr)
                                    .size(12.5)
                                    .color(p.text_sub),
                            );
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
                            "OK".to_string()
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
            self.modal = None;
            if let Some(act) = dialog.confirm_action {
                self.handle_modal_confirm(act);
            }
        } else if cancelled {
            self.modal = None;
            if let Some(act) = dialog.confirm_action {
                self.handle_modal_cancel(act);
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
        self.render_modal_overlay(ctx, p);
    }
}

// ==================== 纯矢量自绘 UI 图元工具集（统一 1px 线条风格） ====================

fn translate_adapter_display(raw: &str, lang: Lang) -> String {
    if lang == Lang::ZhCn {
        return raw.to_string();
    }
    if let Some((prefix, rest)) = raw.split_once(" (") {
        format!("{} ({}", tr(prefix, lang), rest)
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
    let font_id = FontId::new(font_size, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE);
    let desired = vec2(
        (galley.size().x + pad.x * 2.0).ceil(),
        (galley.size().y + pad.y * 2.0).ceil().max(26.0),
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
    let font_id = FontId::new(12.0, FontFamily::Proportional);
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
    let sample = tr_args("主:{a} / 备:{b}", &[("a", "999ms"), ("b", "999ms")], lang);
    let font_id = FontId::new(11.5, FontFamily::Proportional);
    let g = ui
        .painter()
        .layout_no_wrap(sample, font_id, Color32::WHITE);
    (g.size().x + 24.0).ceil().max(142.0)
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

    let pill_w = measure_ping_pill_width(ui, lang);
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
    ui.painter().text(
        ping_rect.center(),
        Align2::CENTER_CENTER,
        tr(&badge.text, lang),
        FontId::new(11.5, FontFamily::Proportional),
        ping_state_color(badge.state, p),
    );

    // 窄窗口自适应分列：优先保证主/备 IPv4 列有充足间距不重叠，名称超长时自动省略号截断并悬浮提示
    let avail_mid = (ping_rect.min.x - 14.0 - x_cur).max(160.0);
    let prefix_w = if lang == Lang::En { 26.0 } else { 21.0 };
    let min_ip_col_w = 112.0 + prefix_w;
    let name_col_w = if avail_mid >= min_ip_col_w * 2.0 + 110.0 {
        (avail_mid * 0.33).clamp(110.0, 200.0)
    } else {
        (avail_mid - min_ip_col_w * 2.0).clamp(84.0, 140.0)
    };
    let ip_col_w = ((avail_mid - name_col_w) * 0.5).max(115.0);

    let raw_name = if item.imported {
        item.name.clone()
    } else {
        tr(&item.name, lang)
    };
    let text_font = FontId::new(13.0, FontFamily::Proportional);
    let prefix_font = FontId::new(12.0, FontFamily::Proportional);

    let (name_shown, name_trunc) =
        truncate_text_to_width(ui, &raw_name, &text_font, name_col_w - 10.0);
    ui.painter().text(
        pos2(x_cur, cy),
        Align2::LEFT_CENTER,
        &name_shown,
        text_font.clone(),
        p.text_main,
    );

    let pri_x = x_cur + name_col_w;
    ui.painter().text(
        pos2(pri_x, cy),
        Align2::LEFT_CENTER,
        tr("主", lang),
        prefix_font.clone(),
        p.text_muted,
    );
    ui.painter().text(
        pos2(pri_x + prefix_w, cy),
        Align2::LEFT_CENTER,
        &item.primary,
        text_font.clone(),
        p.text_main,
    );

    let sec_x = pri_x + ip_col_w;
    if sec_x + prefix_w + 28.0 < ping_rect.min.x {
        let empty_lbl = tr("（空）", lang);
        let sec_val = if item.secondary.is_empty() {
            empty_lbl.as_str()
        } else {
            item.secondary.as_str()
        };
        ui.painter().text(
            pos2(sec_x, cy),
            Align2::LEFT_CENTER,
            tr("备", lang),
            prefix_font,
            p.text_muted,
        );
        let sec_max_w = (ping_rect.min.x - 8.0 - (sec_x + prefix_w)).max(24.0);
        let (sec_shown, _) = truncate_text_to_width(ui, sec_val, &text_font, sec_max_w);
        ui.painter().text(
            pos2(sec_x + prefix_w, cy),
            Align2::LEFT_CENTER,
            sec_shown,
            text_font,
            p.text_sub,
        );
    }

    if name_trunc {
        resp.on_hover_text(raw_name);
    }

    outcome
}
