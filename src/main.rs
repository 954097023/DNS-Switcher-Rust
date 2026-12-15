#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod fonts;
mod i18n;
mod models;
mod network;
mod table_import;
mod theme;
mod win_sys;

use std::env;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use app::{decode_app_icon_64_rgba, DnsSwitcherApp};
use i18n::{tr, Lang};
use models::{load_saved_theme_and_lang, set_config_dir_override, PendingAction};

/// 仅接受位于系统临时目录下且文件名符合交接规范的文件，防止提权后误删任意路径
fn is_safe_pending_action_path(path: &Path) -> bool {
    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if !(file_name.starts_with("dns_switcher_pending_") && file_name.ends_with(".json")) {
        return false;
    }
    let Some(parent) = path.parent() else {
        return false;
    };
    let expected_dir = env::temp_dir();
    match (fs::canonicalize(parent), fs::canonicalize(&expected_dir)) {
        (Ok(p), Ok(e)) => p == e,
        _ => parent == expected_dir,
    }
}

/// 解析提权重启交接参数 `--pending-action <json_path>`
/// 无论解析成功与否均立即删除交接文件，通知原标准用户进程「已接管」
fn parse_cli_pending_action() -> Option<PendingAction> {
    let args: Vec<String> = env::args().skip(1).collect();
    let idx = args.iter().position(|a| a == "--pending-action")?;
    let path_str = args.get(idx + 1)?;
    let path = Path::new(path_str);
    if !path.is_file() || !is_safe_pending_action_path(path) {
        return None;
    }
    let content = fs::read_to_string(path).ok();
    let _ = fs::remove_file(path);
    let text = content?;
    let parsed = PendingAction::from_json_str(&text)?;
    if let Some(ref cfg_dir) = parsed.config_dir {
        let trimmed = cfg_dir.trim();
        if !trimmed.is_empty() {
            set_config_dir_override(Path::new(trimmed).to_path_buf());
        }
    }
    Some(parsed)
}

fn load_window_icon(rgba64: Vec<u8>) -> Arc<egui::IconData> {
    Arc::new(egui::IconData {
        rgba: rgba64,
        width: 64,
        height: 64,
    })
}

fn main() -> eframe::Result<()> {
    let pending_action = parse_cli_pending_action();
    let (_, saved_lang) = load_saved_theme_and_lang();
    let initial_lang = pending_action
        .as_ref()
        .and_then(|p| p.lang.as_deref())
        .filter(|s| !s.trim().is_empty())
        .map(Lang::from_code)
        .unwrap_or(saved_lang);
    let initial_title = tr("玖九 DNS 切换工具", initial_lang);
    let icon_rgba64 = decode_app_icon_64_rgba();

    // 默认窗口宽度由 910px 进一步收窄至 748px，消除右侧冗余留白，同时开启透明帧缓冲以承载液态玻璃亚克力透射
    let viewport = egui::ViewportBuilder::default()
        .with_title(&initial_title)
        .with_inner_size([748.0, 738.0])
        .with_min_inner_size([672.0, 616.0])
        .with_transparent(true)
        .with_icon(load_window_icon(icon_rgba64.clone()));

    let options = eframe::NativeOptions {
        viewport,
        // 首次启动与提权重启后的新进程共用此入口：窗口创建时即定位到当前显示器中央
        centered: true,
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        dithering: false,
        ..Default::default()
    };

    eframe::run_native(
        &initial_title,
        options,
        Box::new(move |cc| Ok(Box::new(DnsSwitcherApp::new(cc, pending_action, icon_rgba64)))),
    )
}
