//! 多主题设计令牌系统（5 套主题 + 液态玻璃多层光学折射渲染管线）
//!
//! 1. `Dark`（深色主题）：经典深靛蓝暗色
//! 2. `Light`（浅色主题）：经典冷灰白底
//! 3. `LiquidGlass`（液态玻璃）：Windows DWM 原生亚克力实时模糊 + 多层流体极光透射场 + 双层折光棱边与镜面高光脊
//! 4. `MinimalBlack`（简约线条黑）：纯净浅色背景 + 层次分明的黑色极简线条
//! 5. `MinimalWhite`（简约线条白）：深邃暗黑背景 + 层次分明的白色极简线条

use egui::{
    epaint::Vertex, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke,
    TextureId,
};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u32 * a as u32 + 127) / 255) as u8;
    let pg = ((g as u32 * a as u32 + 127) / 255) as u8;
    let pb = ((b as u32 * a as u32 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeMode {
    Dark,
    Light,
    LiquidGlass,
    MinimalBlack,
    MinimalWhite,
}

pub const ALL_THEMES: &[ThemeMode] = &[
    ThemeMode::Dark,
    ThemeMode::Light,
    ThemeMode::LiquidGlass,
    ThemeMode::MinimalBlack,
    ThemeMode::MinimalWhite,
];

impl ThemeMode {
    pub fn code(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::LiquidGlass => "liquid_glass",
            ThemeMode::MinimalBlack => "minimal_black",
            ThemeMode::MinimalWhite => "minimal_white",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "light" => ThemeMode::Light,
            "liquid_glass" => ThemeMode::LiquidGlass,
            "minimal_black" => ThemeMode::MinimalBlack,
            "minimal_white" => ThemeMode::MinimalWhite,
            _ => ThemeMode::Dark,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            ThemeMode::Dark => "深色主题",
            ThemeMode::Light => "浅色主题",
            ThemeMode::LiquidGlass => "液态玻璃",
            ThemeMode::MinimalBlack => "简约线条黑",
            ThemeMode::MinimalWhite => "简约线条白",
        }
    }

    pub fn swatch(self) -> (Color32, Color32) {
        match self {
            ThemeMode::Dark => (rgb(0x13, 0x1A, 0x29), rgb(0x5B, 0x8C, 0xFF)),
            ThemeMode::Light => (rgb(0xFF, 0xFF, 0xFF), rgb(0x24, 0x56, 0xE6)),
            ThemeMode::LiquidGlass => (rgb(0x16, 0x4E, 0x78), rgb(0x67, 0xE8, 0xF9)),
            ThemeMode::MinimalBlack => (rgb(0xFF, 0xFF, 0xFF), rgb(0x18, 0x18, 0x1B)),
            ThemeMode::MinimalWhite => (rgb(0x0A, 0x0A, 0x0A), rgb(0xF4, 0xF4, 0xF5)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassKind {
    Tile,
    Row,
    RowHover,
    RowSelected,
    #[allow(dead_code)]
    RecessedWell,
    PingCapsule,
    BtnPrimary,
    BtnPrimaryHover,
    BtnPrimaryActive,
    BtnSecondary,
    BtnSecondaryHover,
    BtnSecondaryActive,
    BtnDanger,
    BtnDangerHover,
    BtnDangerActive,
    BadgeAdminPro,
    BadgeAdminStd,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub mode: ThemeMode,
    pub is_dark: bool,
    pub is_glass: bool,

    // —— 基础层 ——
    pub bg: Color32,
    pub card_bg: Color32,
    pub popup_bg: Color32,
    pub card_border: Color32,
    pub card_shadow: Color32,
    pub tile_bg: Color32,
    pub tile_border: Color32,
    pub divider: Color32,

    // —— 列表行 ——
    pub row_bg: Color32,
    pub row_hover: Color32,
    pub row_selected: Color32,
    pub row_border: Color32,
    pub row_hover_border: Color32,
    pub row_sel_border: Color32,

    // —— 文本三级层次 ——
    pub text_main: Color32,
    pub text_sub: Color32,
    pub text_muted: Color32,

    // —— 主操作强调色 ——
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,

    // —— 语义色 ——
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub modal_err_bg: Color32,

    // —— 测速胶囊 ——
    pub ping_bg: Color32,
    pub ping_border: Color32,

    // —— 控制台 ——
    pub console_bg: Color32,
    pub console_border: Color32,
    pub console_fg: Color32,

    // —— 输入框 ——
    pub input_bg: Color32,
    pub input_border: Color32,
    #[allow(dead_code)]
    pub input_fg: Color32,
    #[allow(dead_code)]
    pub input_focus: Color32,

    // —— 次级按钮 ——
    pub btn_sec_bg: Color32,
    pub btn_sec_hover: Color32,
    pub btn_sec_active: Color32,
    pub btn_sec_fg: Color32,
    pub btn_sec_border: Color32,

    // —— 危险按钮 ——
    pub btn_danger_bg: Color32,
    pub btn_danger_hover: Color32,
    pub btn_danger_active: Color32,
    pub btn_danger_fg: Color32,
    pub btn_danger_border: Color32,

    // —— 禁用态 ——
    pub disabled_bg: Color32,
    pub disabled_fg: Color32,
    pub disabled_border: Color32,

    // —— 权限徽章 ——
    pub admin_std_bg: Color32,
    pub admin_std_fg: Color32,
    pub admin_std_border: Color32,
    pub admin_pro_bg: Color32,
    pub admin_pro_fg: Color32,
    pub admin_pro_border: Color32,

    // —— 网络卡片取值 ——
    pub val_ok: Color32,
    pub val_media: Color32,
    pub val_mode: Color32,
    pub val_pri: Color32,
    pub val_sec: Color32,

    // —— 滚动条 ——
    #[allow(dead_code)]
    pub sb_thumb: Color32,
    #[allow(dead_code)]
    pub sb_thumb_hover: Color32,
}

// ==================== 1. 深色主题 (Dark) ====================
pub const DARK_PALETTE: Palette = Palette {
    mode: ThemeMode::Dark,
    is_dark: true,
    is_glass: false,

    bg: rgb(0x0B, 0x0F, 0x1A),
    card_bg: rgb(0x13, 0x1A, 0x29),
    popup_bg: rgb(0x16, 0x1F, 0x33),
    card_border: rgb(0x22, 0x2C, 0x41),
    card_shadow: rgb(0x08, 0x0B, 0x13),
    tile_bg: rgb(0x18, 0x21, 0x36),
    tile_border: rgb(0x25, 0x30, 0x4A),
    divider: rgb(0x1F, 0x29, 0x40),

    row_bg: rgb(0x17, 0x20, 0x33),
    row_hover: rgb(0x1E, 0x2A, 0x44),
    row_selected: rgb(0x1B, 0x2D, 0x57),
    row_border: rgb(0x25, 0x30, 0x4A),
    row_hover_border: rgb(0x3A, 0x4B, 0x70),
    row_sel_border: rgb(0x5B, 0x8C, 0xFF),

    text_main: rgb(0xEE, 0xF2, 0xFA),
    text_sub: rgb(0xA9, 0xB5, 0xCC),
    text_muted: rgb(0x7C, 0x89, 0xA3),

    accent: rgb(0x3B, 0x6E, 0xF5),
    accent_hover: rgb(0x5B, 0x8C, 0xFF),
    accent_active: rgb(0x2F, 0x5B, 0xD8),
    accent_soft: rgb(0x1B, 0x2D, 0x57),
    on_accent: rgb(0xFF, 0xFF, 0xFF),

    success: rgb(0x34, 0xD3, 0x99),
    warning: rgb(0xFB, 0xBF, 0x24),
    danger: rgb(0xF8, 0x71, 0x71),
    modal_err_bg: rgb(0x3A, 0x1A, 0x1C),

    ping_bg: rgb(0x10, 0x17, 0x28),
    ping_border: rgb(0x25, 0x30, 0x4A),

    console_bg: rgb(0x0D, 0x13, 0x22),
    console_border: rgb(0x22, 0x2C, 0x41),
    console_fg: rgb(0xDC, 0xE3, 0xF1),

    input_bg: rgb(0x0D, 0x13, 0x22),
    input_border: rgb(0x2E, 0x3B, 0x56),
    input_fg: rgb(0xEE, 0xF2, 0xFA),
    input_focus: rgb(0x5B, 0x8C, 0xFF),

    btn_sec_bg: rgb(0x18, 0x21, 0x36),
    btn_sec_hover: rgb(0x21, 0x2D, 0x48),
    btn_sec_active: rgb(0x13, 0x1B, 0x2E),
    btn_sec_fg: rgb(0xE3, 0xE9, 0xF5),
    btn_sec_border: rgb(0x2E, 0x3B, 0x56),

    btn_danger_bg: rgb(0x18, 0x21, 0x36),
    btn_danger_hover: rgb(0x2E, 0x1B, 0x24),
    btn_danger_active: rgb(0x24, 0x15, 0x19),
    btn_danger_fg: rgb(0xF8, 0x71, 0x71),
    btn_danger_border: rgb(0x57, 0x30, 0x36),

    disabled_bg: rgb(0x12, 0x19, 0x29),
    disabled_fg: rgb(0x70, 0x7E, 0x9C),
    disabled_border: rgb(0x1F, 0x29, 0x40),

    admin_std_bg: rgb(0x29, 0x20, 0x0F),
    admin_std_fg: rgb(0xFB, 0xBF, 0x24),
    admin_std_border: rgb(0x47, 0x36, 0x16),
    admin_pro_bg: rgb(0x0E, 0x2A, 0x22),
    admin_pro_fg: rgb(0x34, 0xD3, 0x99),
    admin_pro_border: rgb(0x18, 0x47, 0x38),

    val_ok: rgb(0x34, 0xD3, 0x99),
    val_media: rgb(0xEE, 0xF2, 0xFA),
    val_mode: rgb(0xEE, 0xF2, 0xFA),
    val_pri: rgb(0xEE, 0xF2, 0xFA),
    val_sec: rgb(0xA9, 0xB5, 0xCC),

    sb_thumb: rgb(0x33, 0x41, 0x5F),
    sb_thumb_hover: rgb(0x47, 0x5A, 0x82),
};

// ==================== 2. 浅色主题 (Light) ====================
pub const LIGHT_PALETTE: Palette = Palette {
    mode: ThemeMode::Light,
    is_dark: false,
    is_glass: false,

    bg: rgb(0xED, 0xF1, 0xF8),
    card_bg: rgb(0xFF, 0xFF, 0xFF),
    popup_bg: rgb(0xFF, 0xFF, 0xFF),
    card_border: rgb(0xD6, 0xDE, 0xEC),
    card_shadow: rgb(0xDC, 0xE3, 0xF0),
    tile_bg: rgb(0xF5, 0xF8, 0xFD),
    tile_border: rgb(0xDC, 0xE3, 0xF0),
    divider: rgb(0xE3, 0xE9, 0xF3),

    row_bg: rgb(0xF5, 0xF8, 0xFD),
    row_hover: rgb(0xEA, 0xF0, 0xFC),
    row_selected: rgb(0xDD, 0xE8, 0xFF),
    row_border: rgb(0xDC, 0xE3, 0xF0),
    row_hover_border: rgb(0xB6, 0xC3, 0xDA),
    row_sel_border: rgb(0x24, 0x56, 0xE6),

    text_main: rgb(0x0F, 0x17, 0x2A),
    text_sub: rgb(0x33, 0x41, 0x55),
    text_muted: rgb(0x56, 0x63, 0x7A),

    accent: rgb(0x24, 0x56, 0xE6),
    accent_hover: rgb(0x1A, 0x46, 0xC8),
    accent_active: rgb(0x15, 0x37, 0xA3),
    accent_soft: rgb(0xDD, 0xE8, 0xFF),
    on_accent: rgb(0xFF, 0xFF, 0xFF),

    success: rgb(0x04, 0x78, 0x57),
    warning: rgb(0xB4, 0x53, 0x09),
    danger: rgb(0xC8, 0x1E, 0x1E),
    modal_err_bg: rgb(0xFE, 0xE2, 0xE2),

    ping_bg: rgb(0xFF, 0xFF, 0xFF),
    ping_border: rgb(0xD6, 0xDE, 0xEC),

    console_bg: rgb(0xF5, 0xF8, 0xFD),
    console_border: rgb(0xD6, 0xDE, 0xEC),
    console_fg: rgb(0x0F, 0x17, 0x2A),

    input_bg: rgb(0xFF, 0xFF, 0xFF),
    input_border: rgb(0xC3, 0xCF, 0xE2),
    input_fg: rgb(0x0F, 0x17, 0x2A),
    input_focus: rgb(0x24, 0x56, 0xE6),

    btn_sec_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_sec_hover: rgb(0xEE, 0xF3, 0xFC),
    btn_sec_active: rgb(0xDD, 0xE6, 0xF5),
    btn_sec_fg: rgb(0x1E, 0x29, 0x3B),
    btn_sec_border: rgb(0xC3, 0xCF, 0xE2),

    btn_danger_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_danger_hover: rgb(0xFE, 0xED, 0xED),
    btn_danger_active: rgb(0xFC, 0xD9, 0xD9),
    btn_danger_fg: rgb(0xB9, 0x1C, 0x1C),
    btn_danger_border: rgb(0xED, 0xB4, 0xB4),

    disabled_bg: rgb(0xE9, 0xED, 0xF5),
    disabled_fg: rgb(0x7B, 0x87, 0x98),
    disabled_border: rgb(0xDC, 0xE3, 0xF0),

    admin_std_bg: rgb(0xFE, 0xF3, 0xC7),
    admin_std_fg: rgb(0x92, 0x40, 0x0E),
    admin_std_border: rgb(0xFD, 0xE6, 0x8A),
    admin_pro_bg: rgb(0xD1, 0xFA, 0xE5),
    admin_pro_fg: rgb(0x06, 0x5F, 0x46),
    admin_pro_border: rgb(0xA7, 0xF3, 0xD0),

    val_ok: rgb(0x04, 0x78, 0x57),
    val_media: rgb(0x0F, 0x17, 0x2A),
    val_mode: rgb(0x0F, 0x17, 0x2A),
    val_pri: rgb(0x0F, 0x17, 0x2A),
    val_sec: rgb(0x33, 0x41, 0x55),

    sb_thumb: rgb(0xB3, 0xC0, 0xD6),
    sb_thumb_hover: rgb(0x8F, 0xA1, 0xBF),
};

// ==================== 3. 液态玻璃主题 (Liquid Glass —— 高通透多层光学折光玻璃) ====================
pub const LIQUID_GLASS_PALETTE: Palette = Palette {
    mode: ThemeMode::LiquidGlass,
    is_dark: true,
    is_glass: true,

    // 半透明底板以透出 Windows DWM 亚克力模糊，同时由多层流体极光网格提供丰富水波折光层次
    bg: Color32::TRANSPARENT,
    card_bg: rgba(18, 42, 74, 92),
    popup_bg: rgba(13, 30, 56, 226),
    card_border: rgba(178, 230, 255, 102),
    card_shadow: rgba(2, 8, 20, 96),
    tile_bg: rgba(215, 242, 255, 22),
    tile_border: rgba(186, 232, 255, 76),
    divider: rgba(186, 230, 255, 52),

    row_bg: rgba(205, 238, 255, 18),
    row_hover: rgba(72, 148, 218, 76),
    row_selected: rgba(14, 158, 232, 92),
    row_border: rgba(176, 226, 255, 62),
    row_hover_border: rgba(172, 236, 255, 156),
    row_sel_border: rgb(0x67, 0xE8, 0xF9),

    text_main: rgb(0xF8, 0xFA, 0xFC),
    text_sub: rgb(0xD8, 0xE8, 0xF8),
    text_muted: rgb(0x9C, 0xBC, 0xDC),

    accent: rgb(0x02, 0x84, 0xC7),
    accent_hover: rgb(0x03, 0x69, 0xA1),
    accent_active: rgb(0x07, 0x59, 0x85),
    accent_soft: rgba(56, 198, 248, 58),
    on_accent: rgb(0xFF, 0xFF, 0xFF),

    success: rgb(0x4A, 0xDE, 0x80),
    warning: rgb(0xFB, 0xBF, 0x24),
    danger: rgb(0xFB, 0x71, 0x85),
    modal_err_bg: rgba(153, 27, 45, 118),

    ping_bg: rgba(5, 14, 28, 122),
    ping_border: rgba(165, 224, 255, 66),

    console_bg: rgba(4, 12, 25, 134),
    console_border: rgba(165, 222, 255, 64),
    console_fg: rgb(0xEA, 0xF3, 0xFC),

    input_bg: rgba(4, 12, 26, 148),
    input_border: rgba(176, 228, 255, 88),
    input_fg: rgb(0xF8, 0xFA, 0xFC),
    input_focus: rgb(0x67, 0xE8, 0xF9),

    btn_sec_bg: rgba(210, 240, 255, 26),
    btn_sec_hover: rgba(125, 211, 252, 58),
    btn_sec_active: rgba(14, 116, 178, 96),
    btn_sec_fg: rgb(0xF1, 0xF7, 0xFD),
    btn_sec_border: rgba(186, 232, 255, 98),

    btn_danger_bg: rgba(244, 63, 94, 34),
    btn_danger_hover: rgba(244, 63, 94, 82),
    btn_danger_active: rgba(225, 29, 72, 115),
    btn_danger_fg: rgb(0xFE, 0xCD, 0xD3),
    btn_danger_border: rgba(253, 164, 175, 112),

    disabled_bg: rgba(148, 197, 248, 12),
    disabled_fg: rgba(176, 206, 236, 152),
    disabled_border: rgba(165, 218, 255, 36),

    admin_std_bg: rgba(245, 158, 11, 42),
    admin_std_fg: rgb(0xFE, 0xF0, 0x8A),
    admin_std_border: rgba(252, 211, 77, 98),
    admin_pro_bg: rgba(16, 185, 129, 46),
    admin_pro_fg: rgb(0x86, 0xEF, 0xAC),
    admin_pro_border: rgba(110, 231, 183, 106),

    val_ok: rgb(0x4A, 0xDE, 0x80),
    val_media: rgb(0xF8, 0xFA, 0xFC),
    val_mode: rgb(0xBA, 0xE6, 0xFD),
    val_pri: rgb(0xF8, 0xFA, 0xFC),
    val_sec: rgb(0xD8, 0xE8, 0xF8),

    sb_thumb: rgba(165, 224, 255, 86),
    sb_thumb_hover: rgba(186, 236, 255, 148),
};

// ==================== 4. 简约线条黑主题（浅色背景 + 黑色简约线条） ====================
pub const MINIMAL_BLACK_PALETTE: Palette = Palette {
    mode: ThemeMode::MinimalBlack,
    is_dark: false,
    is_glass: false,

    bg: rgb(0xF8, 0xF9, 0xFA),
    card_bg: rgb(0xFF, 0xFF, 0xFF),
    popup_bg: rgb(0xFF, 0xFF, 0xFF),
    card_border: rgb(0x27, 0x27, 0x2A),
    card_shadow: Color32::TRANSPARENT,
    tile_bg: rgb(0xFF, 0xFF, 0xFF),
    tile_border: rgb(0xD4, 0xD4, 0xD8),
    divider: rgb(0xE4, 0xE4, 0xE7),

    row_bg: rgb(0xFF, 0xFF, 0xFF),
    row_hover: rgb(0xF4, 0xF4, 0xF5),
    row_selected: rgb(0xEC, 0xEC, 0xEE),
    row_border: rgb(0xD4, 0xD4, 0xD8),
    row_hover_border: rgb(0x52, 0x52, 0x5B),
    row_sel_border: rgb(0x18, 0x18, 0x1B),

    text_main: rgb(0x11, 0x11, 0x13),
    text_sub: rgb(0x3F, 0x3F, 0x46),
    text_muted: rgb(0x71, 0x71, 0x7A),

    accent: rgb(0x18, 0x18, 0x1B),
    accent_hover: rgb(0x2E, 0x2E, 0x33),
    accent_active: rgb(0x09, 0x09, 0x0B),
    accent_soft: rgb(0xEC, 0xEC, 0xEE),
    on_accent: rgb(0xFF, 0xFF, 0xFF),

    success: rgb(0x06, 0x5F, 0x46),
    warning: rgb(0x92, 0x40, 0x0E),
    danger: rgb(0xB9, 0x1C, 0x1C),
    modal_err_bg: rgb(0xFE, 0xF2, 0xF2),

    ping_bg: rgb(0xFA, 0xFA, 0xFA),
    ping_border: rgb(0xD4, 0xD4, 0xD8),

    console_bg: rgb(0xFA, 0xFA, 0xFA),
    console_border: rgb(0xD4, 0xD4, 0xD8),
    console_fg: rgb(0x18, 0x18, 0x1B),

    input_bg: rgb(0xFF, 0xFF, 0xFF),
    input_border: rgb(0x71, 0x71, 0x7A),
    input_fg: rgb(0x11, 0x11, 0x13),
    input_focus: rgb(0x18, 0x18, 0x1B),

    btn_sec_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_sec_hover: rgb(0xF4, 0xF4, 0xF5),
    btn_sec_active: rgb(0xE4, 0xE4, 0xE7),
    btn_sec_fg: rgb(0x18, 0x18, 0x1B),
    btn_sec_border: rgb(0x27, 0x27, 0x2A),

    btn_danger_bg: rgb(0xFF, 0xFF, 0xFF),
    btn_danger_hover: rgb(0xFE, 0xF2, 0xF2),
    btn_danger_active: rgb(0xFE, 0xE2, 0xE2),
    btn_danger_fg: rgb(0x99, 0x1B, 0x1B),
    btn_danger_border: rgb(0xDC, 0x26, 0x26),

    disabled_bg: rgb(0xF4, 0xF4, 0xF5),
    disabled_fg: rgb(0x71, 0x71, 0x7A),
    disabled_border: rgb(0xE4, 0xE4, 0xE7),

    admin_std_bg: rgb(0xFF, 0xFF, 0xFF),
    admin_std_fg: rgb(0x18, 0x18, 0x1B),
    admin_std_border: rgb(0x27, 0x27, 0x2A),
    admin_pro_bg: rgb(0x18, 0x18, 0x1B),
    admin_pro_fg: rgb(0xFF, 0xFF, 0xFF),
    admin_pro_border: rgb(0x18, 0x18, 0x1B),

    val_ok: rgb(0x06, 0x5F, 0x46),
    val_media: rgb(0x11, 0x11, 0x13),
    val_mode: rgb(0x11, 0x11, 0x13),
    val_pri: rgb(0x11, 0x11, 0x13),
    val_sec: rgb(0x3F, 0x3F, 0x46),

    sb_thumb: rgb(0xA1, 0xA1, 0xAA),
    sb_thumb_hover: rgb(0x3F, 0x3F, 0x46),
};

// ==================== 5. 简约线条白主题（深色背景 + 白色简约线条） ====================
pub const MINIMAL_WHITE_PALETTE: Palette = Palette {
    mode: ThemeMode::MinimalWhite,
    is_dark: true,
    is_glass: false,

    bg: rgb(0x09, 0x09, 0x0B),
    card_bg: rgb(0x0F, 0x0F, 0x12),
    popup_bg: rgb(0x14, 0x14, 0x17),
    card_border: rgb(0xD4, 0xD4, 0xD8),
    card_shadow: Color32::TRANSPARENT,
    tile_bg: rgb(0x12, 0x12, 0x15),
    tile_border: rgb(0x3F, 0x3F, 0x46),
    divider: rgb(0x27, 0x27, 0x2A),

    row_bg: rgb(0x12, 0x12, 0x15),
    row_hover: rgb(0x1C, 0x1C, 0x21),
    row_selected: rgb(0x24, 0x24, 0x29),
    row_border: rgb(0x3F, 0x3F, 0x46),
    row_hover_border: rgb(0xA1, 0xA1, 0xAA),
    row_sel_border: rgb(0xF4, 0xF4, 0xF5),

    text_main: rgb(0xFA, 0xFA, 0xFA),
    text_sub: rgb(0xD4, 0xD4, 0xD8),
    text_muted: rgb(0x8E, 0x8E, 0x96),

    accent: rgb(0xF4, 0xF4, 0xF5),
    accent_hover: rgb(0xE4, 0xE4, 0xE7),
    accent_active: rgb(0xD4, 0xD4, 0xD8),
    accent_soft: rgb(0x27, 0x27, 0x2A),
    on_accent: rgb(0x09, 0x09, 0x0B),

    success: rgb(0x6E, 0xE7, 0xB7),
    warning: rgb(0xFC, 0xD3, 0x4D),
    danger: rgb(0xFC, 0xA5, 0xA5),
    modal_err_bg: rgb(0x29, 0x14, 0x16),

    ping_bg: rgb(0x0C, 0x0C, 0x0E),
    ping_border: rgb(0x3F, 0x3F, 0x46),

    console_bg: rgb(0x0B, 0x0B, 0x0D),
    console_border: rgb(0x3F, 0x3F, 0x46),
    console_fg: rgb(0xF4, 0xF4, 0xF5),

    input_bg: rgb(0x0B, 0x0B, 0x0D),
    input_border: rgb(0x71, 0x71, 0x7A),
    input_fg: rgb(0xFA, 0xFA, 0xFA),
    input_focus: rgb(0xFA, 0xFA, 0xFA),

    btn_sec_bg: rgb(0x12, 0x12, 0x15),
    btn_sec_hover: rgb(0x1F, 0x1F, 0x24),
    btn_sec_active: rgb(0x2A, 0x2A, 0x30),
    btn_sec_fg: rgb(0xFA, 0xFA, 0xFA),
    btn_sec_border: rgb(0xD4, 0xD4, 0xD8),

    btn_danger_bg: rgb(0x12, 0x12, 0x15),
    btn_danger_hover: rgb(0x29, 0x14, 0x16),
    btn_danger_active: rgb(0x3B, 0x18, 0x1C),
    btn_danger_fg: rgb(0xFC, 0xA5, 0xA5),
    btn_danger_border: rgb(0xF8, 0x71, 0x71),

    disabled_bg: rgb(0x12, 0x12, 0x15),
    disabled_fg: rgb(0x71, 0x71, 0x7A),
    disabled_border: rgb(0x27, 0x27, 0x2A),

    admin_std_bg: rgb(0x12, 0x12, 0x15),
    admin_std_fg: rgb(0xFA, 0xFA, 0xFA),
    admin_std_border: rgb(0xD4, 0xD4, 0xD8),
    admin_pro_bg: rgb(0xF4, 0xF4, 0xF5),
    admin_pro_fg: rgb(0x09, 0x09, 0x0B),
    admin_pro_border: rgb(0xF4, 0xF4, 0xF5),

    val_ok: rgb(0x6E, 0xE7, 0xB7),
    val_media: rgb(0xFA, 0xFA, 0xFA),
    val_mode: rgb(0xFA, 0xFA, 0xFA),
    val_pri: rgb(0xFA, 0xFA, 0xFA),
    val_sec: rgb(0xD4, 0xD4, 0xD8),

    sb_thumb: rgb(0x52, 0x52, 0x5B),
    sb_thumb_hover: rgb(0xD4, 0xD4, 0xD8),
};

pub fn palette(mode: ThemeMode) -> &'static Palette {
    match mode {
        ThemeMode::Dark => &DARK_PALETTE,
        ThemeMode::Light => &LIGHT_PALETTE,
        ThemeMode::LiquidGlass => &LIQUID_GLASS_PALETTE,
        ThemeMode::MinimalBlack => &MINIMAL_BLACK_PALETTE,
        ThemeMode::MinimalWhite => &MINIMAL_WHITE_PALETTE,
    }
}

/// GPU 平滑径向散焦光斑（双环二次衰减 28 段三角扇，模拟高斯模糊极光透射，无任何同心圆色阶且 0 纹理内存）
fn paint_soft_gaussian_bloom(
    painter: &Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    core_color: Color32,
    mid_color: Color32,
) {
    const SEGS: usize = 28;
    let uv = pos2(0.0, 0.0);
    let mut mesh = Mesh::with_texture(TextureId::default());

    mesh.vertices.push(Vertex {
        pos: center,
        uv,
        color: core_color,
    });

    // 内环 (0.44 R)
    for i in 0..SEGS {
        let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        let (s, c) = ang.sin_cos();
        mesh.vertices.push(Vertex {
            pos: pos2(center.x + c * rx * 0.44, center.y + s * ry * 0.44),
            uv,
            color: mid_color,
        });
    }

    // 外环 (1.0 R -> 完全透明)
    for i in 0..SEGS {
        let ang = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
        let (s, c) = ang.sin_cos();
        mesh.vertices.push(Vertex {
            pos: pos2(center.x + c * rx, center.y + s * ry),
            uv,
            color: Color32::TRANSPARENT,
        });
    }

    for i in 0..SEGS {
        let next = (i + 1) % SEGS;
        let m0 = (1 + i) as u32;
        let m1 = (1 + next) as u32;
        let o0 = (1 + SEGS + i) as u32;
        let o1 = (1 + SEGS + next) as u32;

        mesh.indices.extend_from_slice(&[0, m0, m1]);
        mesh.indices.extend_from_slice(&[m0, o0, m1, m1, o0, o1]);
    }

    painter.add(Shape::Mesh(mesh));
}

fn tapered_horizontal_specular_shape(
    x_left: f32,
    x_right: f32,
    y: f32,
    width: f32,
    peak: Color32,
    shoulder: Color32,
) -> Option<Shape> {
    let span = x_right - x_left;
    if span <= 8.0 {
        return None;
    }
    let uv = pos2(0.0, 0.0);
    let half_h = width * 0.5;
    let xs = [
        x_left,
        x_left + span * 0.16,
        x_left + span * 0.42,
        x_left + span * 0.72,
        x_right,
    ];
    let cols = [
        Color32::TRANSPARENT,
        peak,
        peak,
        shoulder,
        Color32::TRANSPARENT,
    ];

    let mut mesh = Mesh::with_texture(TextureId::default());
    for i in 0..5 {
        mesh.vertices.push(Vertex {
            pos: pos2(xs[i], y - half_h),
            uv,
            color: cols[i],
        });
        mesh.vertices.push(Vertex {
            pos: pos2(xs[i], y + half_h),
            uv,
            color: cols[i],
        });
    }
    for seg in 0..4u32 {
        let tl = seg * 2;
        let bl = tl + 1;
        let tr = tl + 2;
        let br = tl + 3;
        mesh.indices.extend_from_slice(&[tl, tr, bl, tr, br, bl]);
    }
    Some(Shape::Mesh(mesh))
}

/// 绘制渐变衰减高光边线（两端圆角处平滑渐隐为 0 alpha，中间呈现晶莹弧面折光脊）
fn paint_tapered_horizontal_specular(
    painter: &Painter,
    x_left: f32,
    x_right: f32,
    y: f32,
    width: f32,
    peak: Color32,
    shoulder: Color32,
) {
    if let Some(sh) =
        tapered_horizontal_specular_shape(x_left, x_right, y, width, peak, shoulder)
    {
        painter.add(sh);
    }
}

fn vertical_glass_sheen_shape(
    rect: Rect,
    radius: f32,
    top_col: Color32,
    mid_col: Color32,
    bot_col: Color32,
) -> Option<Shape> {
    let inset = (radius * 0.32).max(1.2);
    let r = rect.shrink(inset);
    if r.width() <= 4.0 || r.height() <= 4.0 {
        return None;
    }
    let uv = pos2(0.0, 0.0);
    let ym = r.min.y + r.height() * 0.45;
    let verts = [
        Vertex { pos: pos2(r.min.x, r.min.y), uv, color: top_col },
        Vertex { pos: pos2(r.max.x, r.min.y), uv, color: mid_col },
        Vertex { pos: pos2(r.min.x, ym), uv, color: mid_col },
        Vertex { pos: pos2(r.max.x, ym), uv, color: Color32::TRANSPARENT },
        Vertex { pos: pos2(r.min.x, r.max.y), uv, color: bot_col },
        Vertex { pos: pos2(r.max.x, r.max.y), uv, color: bot_col },
    ];
    let mut mesh = Mesh::with_texture(TextureId::default());
    mesh.vertices.extend_from_slice(&verts);
    mesh.indices
        .extend_from_slice(&[0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]);
    Some(Shape::Mesh(mesh))
}

/// 液态玻璃多层流体极光底板（配合 Windows DWM 亚克力模糊透射，营造冰青-深海蓝-星云紫立体景深）
pub fn paint_liquid_glass_backdrop(painter: &Painter, screen: Rect) {
    let w = screen.width().max(1.0);
    let h = screen.height().max(1.0);
    let xs = [
        screen.min.x,
        screen.min.x + w * 0.30,
        screen.min.x + w * 0.68,
        screen.max.x,
    ];
    let ys = [
        screen.min.y,
        screen.min.y + h * 0.32,
        screen.min.y + h * 0.68,
        screen.max.y,
    ];

    // 4×4 顶点半透明流体底板（alpha ~ 196..218：既透出系统亚克力实时桌面模糊，又保证文字高对比清晰度）
    let grid_colors: [[Color32; 4]; 4] = [
        [
            rgba(11, 56, 92, 198),
            rgba(15, 76, 118, 192),
            rgba(18, 52, 98, 202),
            rgba(26, 42, 92, 208),
        ],
        [
            rgba(9, 42, 76, 206),
            rgba(14, 68, 112, 196),
            rgba(22, 58, 108, 200),
            rgba(34, 44, 102, 208),
        ],
        [
            rgba(8, 34, 64, 212),
            rgba(12, 56, 96, 202),
            rgba(28, 52, 106, 204),
            rgba(42, 40, 104, 206),
        ],
        [
            rgba(7, 26, 52, 216),
            rgba(12, 52, 88, 206),
            rgba(18, 44, 88, 210),
            rgba(28, 36, 86, 214),
        ],
    ];

    let uv = pos2(0.0, 0.0);
    let mut mesh = Mesh::with_texture(TextureId::default());
    for r in 0..4 {
        for c in 0..4 {
            mesh.vertices.push(Vertex {
                pos: pos2(xs[c], ys[r]),
                uv,
                color: grid_colors[r][c],
            });
        }
    }
    for r in 0..3u32 {
        for c in 0..3u32 {
            let tl = r * 4 + c;
            let tr = tl + 1;
            let bl = tl + 4;
            let br = bl + 1;
            mesh.indices.extend_from_slice(&[tl, tr, bl, tr, br, bl]);
        }
    }
    painter.add(Shape::Mesh(mesh));

    // 三团散焦流体光晕穿过上层半透明毛玻璃卡片边缘，形成真实的光学透射与模糊层次差
    paint_soft_gaussian_bloom(
        painter,
        pos2(screen.min.x + w * 0.18, screen.min.y + h * 0.16),
        w * 0.48,
        h * 0.36,
        rgba(56, 218, 255, 68),
        rgba(14, 165, 233, 26),
    );
    paint_soft_gaussian_bloom(
        painter,
        pos2(screen.min.x + w * 0.84, screen.min.y + h * 0.46),
        w * 0.46,
        h * 0.40,
        rgba(99, 142, 255, 62),
        rgba(59, 130, 246, 22),
    );
    paint_soft_gaussian_bloom(
        painter,
        pos2(screen.min.x + w * 0.28, screen.min.y + h * 0.84),
        w * 0.50,
        h * 0.34,
        rgba(34, 211, 238, 52),
        rgba(20, 184, 166, 18),
    );
}

/// 生成主层级液态磨砂玻璃大卡片复合图元（双层弥散投影 + 半透明冰雾主体 + 菲涅尔斜向柔光 + 双棱折光边框 + 顶部镜面高光脊）
pub fn liquid_glass_card_shape(rect: Rect, radius: f32) -> Shape {
    let mut shapes = Vec::with_capacity(9);

    shapes.push(Shape::rect_filled(
        rect.expand(1.0).translate(vec2(0.0, 4.0)),
        Rounding::same(radius + 1.0),
        rgba(2, 7, 18, 52),
    ));
    shapes.push(Shape::rect_filled(
        rect.translate(vec2(0.0, 1.8)),
        Rounding::same(radius),
        rgba(3, 10, 24, 72),
    ));

    shapes.push(Shape::rect_filled(
        rect,
        Rounding::same(radius),
        rgba(16, 40, 72, 92),
    ));
    shapes.push(Shape::rect_filled(
        rect,
        Rounding::same(radius),
        rgba(195, 234, 255, 14),
    ));

    if let Some(sheen) = vertical_glass_sheen_shape(
        rect,
        radius,
        rgba(230, 248, 255, 26),
        rgba(148, 218, 255, 9),
        rgba(34, 211, 238, 10),
    ) {
        shapes.push(sheen);
    }

    shapes.push(Shape::rect_stroke(
        rect,
        Rounding::same(radius),
        Stroke::new(1.0_f32, rgba(176, 230, 255, 104)),
    ));
    if rect.width() > 6.0 && rect.height() > 6.0 {
        shapes.push(Shape::rect_stroke(
            rect.shrink(1.0),
            Rounding::same((radius - 1.0).max(2.0)),
            Stroke::new(1.0_f32, rgba(255, 255, 255, 22)),
        ));
    }

    let inset_x = (radius * 0.85).max(8.0);
    if let Some(top_spec) = tapered_horizontal_specular_shape(
        rect.min.x + inset_x,
        rect.max.x - inset_x,
        rect.min.y + 0.8,
        1.35,
        rgba(242, 252, 255, 192),
        rgba(165, 232, 255, 110),
    ) {
        shapes.push(top_spec);
    }
    if let Some(bot_spec) = tapered_horizontal_specular_shape(
        rect.min.x + inset_x * 1.2,
        rect.max.x - inset_x * 1.2,
        rect.max.y - 0.8,
        1.0,
        rgba(56, 212, 255, 68),
        rgba(99, 179, 255, 42),
    ) {
        shapes.push(bot_spec);
    }

    Shape::Vec(shapes)
}

/// 生成悬浮弹出层（主题/语言菜单与模态弹窗）的高密度磨砂光学玻璃复合图元
pub fn liquid_glass_popup_shape(rect: Rect, radius: f32) -> Shape {
    let mut shapes = Vec::with_capacity(7);
    shapes.push(Shape::rect_filled(
        rect.expand(1.5).translate(vec2(0.0, 5.0)),
        Rounding::same(radius + 1.5),
        rgba(1, 6, 16, 108),
    ));
    shapes.push(Shape::rect_filled(
        rect,
        Rounding::same(radius),
        rgba(13, 30, 56, 232),
    ));
    if let Some(sheen) = vertical_glass_sheen_shape(
        rect,
        radius,
        rgba(224, 246, 255, 32),
        rgba(148, 216, 255, 10),
        rgba(34, 211, 238, 12),
    ) {
        shapes.push(sheen);
    }
    shapes.push(Shape::rect_stroke(
        rect,
        Rounding::same(radius),
        Stroke::new(1.0_f32, rgba(186, 234, 255, 128)),
    ));
    if rect.width() > 6.0 && rect.height() > 6.0 {
        shapes.push(Shape::rect_stroke(
            rect.shrink(1.0),
            Rounding::same((radius - 1.0).max(2.0)),
            Stroke::new(1.0_f32, rgba(255, 255, 255, 24)),
        ));
    }
    let inset_x = (radius * 0.85).max(7.0);
    if let Some(top_spec) = tapered_horizontal_specular_shape(
        rect.min.x + inset_x,
        rect.max.x - inset_x,
        rect.min.y + 0.8,
        1.3,
        rgba(245, 253, 255, 198),
        rgba(165, 232, 255, 112),
    ) {
        shapes.push(top_spec);
    }
    Shape::Vec(shapes)
}

/// 绘制卡片内部次级玻璃控件（网络磁贴、DNS 行、凹陷输入槽、胶囊按钮），构建清晰的三级玻璃层次
pub fn paint_liquid_glass_surface(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    kind: GlassKind,
    override_border: Option<Color32>,
) {
    let r_round = Rounding::same(radius);
    match kind {
        GlassKind::RecessedWell | GlassKind::PingCapsule => {
            let fill = if kind == GlassKind::PingCapsule {
                rgba(4, 13, 27, 124)
            } else {
                rgba(4, 11, 24, 146)
            };
            let bcol = override_border.unwrap_or(rgba(165, 224, 255, 72));
            painter.rect_filled(rect, r_round, fill);
            // 凹陷玻璃槽：顶部微暗内阴影 + 底部受光亮唇边
            let inset_x = (radius * 0.75).max(5.0);
            paint_tapered_horizontal_specular(
                painter,
                rect.min.x + inset_x,
                rect.max.x - inset_x,
                rect.max.y - 0.75,
                1.05,
                rgba(186, 234, 255, 88),
                rgba(125, 211, 252, 48),
            );
            painter.rect_stroke(rect, r_round, Stroke::new(1.0_f32, bcol));
        }
        GlassKind::BtnPrimary | GlassKind::BtnPrimaryHover | GlassKind::BtnPrimaryActive => {
            let (base, top_gloss, rim) = match kind {
                GlassKind::BtnPrimaryHover => (
                    rgba(3, 120, 186, 236),
                    rgba(255, 255, 255, 42),
                    rgba(210, 244, 255, 225),
                ),
                GlassKind::BtnPrimaryActive => (
                    rgba(4, 96, 152, 242),
                    rgba(255, 255, 255, 24),
                    rgba(165, 234, 255, 195),
                ),
                _ => (
                    rgba(2, 132, 199, 228),
                    rgba(255, 255, 255, 36),
                    rgba(196, 240, 255, 205),
                ),
            };
            painter.rect_filled(
                rect.translate(vec2(0.0, 1.5)),
                r_round,
                rgba(6, 148, 218, 64),
            );
            painter.rect_filled(rect, r_round, base);
            let upper = Rect::from_min_max(
                pos2(rect.min.x + 1.0, rect.min.y + 1.0),
                pos2(rect.max.x - 1.0, rect.center().y),
            );
            if upper.width() > 2.0 && upper.height() > 1.5 {
                let top_r = (radius - 1.0).max(2.0);
                painter.rect_filled(
                    upper,
                    Rounding {
                        nw: top_r,
                        ne: top_r,
                        sw: 0.0,
                        se: 0.0,
                    },
                    top_gloss,
                );
            }
            painter.rect_stroke(rect, r_round, Stroke::new(1.0_f32, rim));
            let inset_x = (radius * 0.75).max(5.0);
            paint_tapered_horizontal_specular(
                painter,
                rect.min.x + inset_x,
                rect.max.x - inset_x,
                rect.min.y + 0.85,
                1.25,
                rgba(255, 255, 255, 215),
                rgba(205, 245, 255, 135),
            );
        }
        _ => {
            let (fill, sheen_top, rim, spec_peak) = match kind {
                GlassKind::Tile => (
                    rgba(205, 238, 255, 22),
                    rgba(255, 255, 255, 22),
                    rgba(186, 232, 255, 82),
                    rgba(240, 252, 255, 138),
                ),
                GlassKind::Row => (
                    rgba(195, 234, 255, 18),
                    rgba(255, 255, 255, 16),
                    rgba(176, 228, 255, 66),
                    rgba(235, 250, 255, 112),
                ),
                GlassKind::RowHover => (
                    rgba(64, 146, 220, 74),
                    rgba(224, 246, 255, 34),
                    rgba(178, 238, 255, 162),
                    rgba(245, 253, 255, 178),
                ),
                GlassKind::RowSelected => (
                    rgba(14, 158, 232, 92),
                    rgba(186, 240, 255, 42),
                    rgb(0x67, 0xE8, 0xF9),
                    rgba(248, 254, 255, 210),
                ),
                GlassKind::BtnSecondary => (
                    rgba(210, 240, 255, 26),
                    rgba(255, 255, 255, 26),
                    rgba(186, 234, 255, 102),
                    rgba(242, 252, 255, 152),
                ),
                GlassKind::BtnSecondaryHover => (
                    rgba(105, 198, 252, 62),
                    rgba(240, 250, 255, 38),
                    rgba(198, 242, 255, 172),
                    rgba(250, 254, 255, 195),
                ),
                GlassKind::BtnSecondaryActive => (
                    rgba(14, 122, 188, 104),
                    rgba(205, 242, 255, 22),
                    rgb(0x67, 0xE8, 0xF9),
                    rgba(230, 248, 255, 140),
                ),
                GlassKind::BtnDanger => (
                    rgba(244, 63, 94, 34),
                    rgba(255, 205, 215, 22),
                    rgba(253, 164, 175, 114),
                    rgba(255, 228, 234, 142),
                ),
                GlassKind::BtnDangerHover => (
                    rgba(244, 63, 94, 84),
                    rgba(255, 220, 226, 36),
                    rgba(254, 205, 211, 176),
                    rgba(255, 240, 243, 186),
                ),
                GlassKind::BtnDangerActive => (
                    rgba(225, 29, 72, 118),
                    rgba(255, 200, 210, 20),
                    rgba(253, 164, 175, 195),
                    rgba(255, 228, 234, 130),
                ),
                GlassKind::BadgeAdminPro => (
                    rgba(16, 185, 129, 46),
                    rgba(167, 243, 208, 24),
                    rgba(110, 231, 183, 112),
                    rgba(209, 250, 229, 148),
                ),
                GlassKind::BadgeAdminStd => (
                    rgba(245, 158, 11, 42),
                    rgba(253, 230, 138, 24),
                    rgba(252, 211, 77, 106),
                    rgba(254, 243, 199, 145),
                ),
                _ => (
                    rgba(205, 238, 255, 20),
                    rgba(255, 255, 255, 18),
                    rgba(176, 228, 255, 72),
                    rgba(235, 250, 255, 120),
                ),
            };

            let final_rim = override_border.unwrap_or(rim);
            painter.rect_filled(rect, r_round, fill);

            let upper_h = (rect.height() * 0.48).max(2.0);
            let upper = Rect::from_min_max(
                pos2(rect.min.x + 1.0, rect.min.y + 1.0),
                pos2(rect.max.x - 1.0, rect.min.y + upper_h),
            );
            if upper.width() > 2.0 && upper.height() > 1.5 {
                let top_r = (radius - 1.0).max(2.0);
                painter.rect_filled(
                    upper,
                    Rounding {
                        nw: top_r,
                        ne: top_r,
                        sw: 0.0,
                        se: 0.0,
                    },
                    sheen_top,
                );
            }

            painter.rect_stroke(rect, r_round, Stroke::new(1.0_f32, final_rim));
            let inset_x = (radius * 0.78).max(5.0);
            paint_tapered_horizontal_specular(
                painter,
                rect.min.x + inset_x,
                rect.max.x - inset_x,
                rect.min.y + 0.78,
                1.1,
                spec_peak,
                rgba(165, 230, 255, 68),
            );
        }
    }
}

pub fn apply_theme_to_egui(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.popup_bg;
    visuals.window_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.row_bg;

    visuals.widgets.noninteractive.bg_fill = p.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.card_border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_main);

    visuals.widgets.inactive.bg_fill = p.btn_sec_bg;
    visuals.widgets.inactive.weak_bg_fill = p.btn_sec_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.btn_sec_border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.btn_sec_fg);

    visuals.widgets.hovered.bg_fill = p.btn_sec_hover;
    visuals.widgets.hovered.weak_bg_fill = p.btn_sec_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_main);

    visuals.widgets.active.bg_fill = p.btn_sec_active;
    visuals.widgets.active.weak_bg_fill = p.btn_sec_active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent_active);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_main);

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.accent);

    let mut style = (*ctx.style()).clone();
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 6.0;
    style.spacing.scroll.bar_outer_margin = 0.0;
    style.visuals = visuals;
    // 同时写入 egui 0.29 的 Dark/Light 双主题槽位并显式锁定当前 Theme，
    // 防止系统浅色主题或 winit ThemeChanged 事件把输入框/复选框重置为默认白底。
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if p.is_dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    let system_theme = if p.is_dark {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    };
    ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(system_theme));
}
