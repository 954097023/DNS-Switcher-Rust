# 玖九 DNS 切换工具 v2.1.0（JoJiu DNS Switcher · Rust + egui 原生超轻量多主题版）

本项目为原生 **Rust + egui (`eframe`)** 桌面级 DNS 切换与并发延迟探测工具，单文件无黑框、零外部 DLL 依赖、零私有字体堆内存拷贝。

## v2.1.0 核心亮点与深度优化

- **多层光学「液态玻璃 (`Liquid Glass`)」视觉升级（仅 Windows 11 启用）**：
  - Windows 11 接入原生 DWM 亚克力（Acrylic）实时窗口背景模糊（`DwmSetWindowAttribute` / `SetWindowCompositionAttribute`）与圆角沉浸式标题栏。
  - Windows 10 下自动隐藏液态玻璃主题并回退为深色主题，系统标题栏固定使用浅色（白底黑字、黑色窗口按钮），规避 Win10 透明窗口深色标题栏首次渲染异常；其他系统与非玻璃主题不受影响。
  - 构建四层玻璃深度体系：**流体极光散焦透射底板** → **双棱菲涅尔折光主卡片（带双层环境悬浮投影、斜向漫射柔光、顶部弧面镜面高光脊与底部微青焦散反光边）** → **次级半透明冰晶磁贴/行与凹陷暗晶输入槽** → **高密度磨砂悬浮菜单与弹窗**。
- **精致紧凑布局与控件细节修正**：
  - 首次启动默认窗口宽度由 `910px` 精简收窄至 `748px`（最小支持缩窄至 `672px`），消除右侧多余留白，四语种下主/备 IPv4 与提示语均自然协调排布。
  - 修正「自定义 DNS」行高与输入框高度：行高与预设列表统一为 `38px`，输入框严格限高 `25px` 并垂直居中对齐，彻底解决输入框过高贴边问题。
- **极致体积压缩（`2.39 MB` → `1.90 MB`，纯原生无壳 PE）**：
  - 移除 `encoding_rs`（~300KB 码表）、`serde` / `serde_json`、`zip`、`roxmltree`、`csv`、`rfd` 等全部重型第三方依赖，改由纯 Rust 轻量实现与 Win32 系统原生 API（`MultiByteToWideChar`、`GetOpenFileNameW`）直驱。
  - 编译期将高分辨率图标帧无损重编码为自适应滤波 PNG-in-ICO，并将内置品牌图标 zlib 压缩存储，`.rsrc` 资源段由 `268 KB` 骤降至 `~24 KB`。
- **超低运行内存占用（实测空闲工作集 `< 10 MB`，日常交互 `~12–18 MB`）**：
  - 网卡状态探测与 Ping 测速全面升级为 Windows 原生 `iphlpapi.dll`（`GetAdaptersAddresses` + `GetBestInterface` + `IcmpSendEcho`）与注册表直读，零 `powershell.exe` / `ping.exe` 子进程开销，响应速度提升数十倍。
  - 翻译引擎改为零堆分配栈上模板匹配，精简主线程与后台工作线程栈空间，并在初始化与突发任务完成后自动整理进程堆并回收显卡驱动一次性 GLSL 编译器冷页。
- **完善版本与版权信息**：
  - 编译期通过纯 Rust COFF `.rsrc` 原生嵌入完整 Windows `VS_VERSION_INFO`（公司 `JoJiu`、产品名称「玖九 DNS 切换工具 / JoJiu DNS Switcher」、文件版本 `2.1.0.0`、产品版本 `2.1.0`、版权 `Copyright 2026 JoJiu All rights reserved.`），资源管理器「属性 → 详细信息」完整可见。
  - 版本号与版权信息统一在界面底部状态栏展示（不再于大标题旁重复显示版本徽标）；点击标题或底部状态栏即可呼出多语言「关于软件」详情弹窗。

## 快速使用与打包

- **直接运行成品**：双击根目录 `DNS切换工具.exe` 或 `dist\DNS切换工具.exe`。
- **重新编译打包**：双击 `build_release.bat`（自动同步更新根目录与 `dist\` 下的成品 EXE）。
- **注意**：`target/` 构建缓存已删除，首次编译为全量构建，耗时较长属正常现象，之后恢复增量编译。

## 项目结构与文件职责

### 顶层文件夹

| 文件夹 | 用途 |
|---|---|
| `src\` | 全部 Rust 源码，9 个模块约 8700 行（各模块职责见下表） |
| `assets\` | 图标资源：`dns_switcher.ico`（多分辨率图标）、`dns_switcher_logo_44.png`（44px 徽标） |
| `dist\` | 发布成品目录，存放 `DNS切换工具.exe`，与根目录副本内容完全一致 |
| `.cargo\` | Cargo 构建配置目录，内含 `config.toml`（链接参数统一由 `build.rs` 管理，此处仅作说明） |
| `target\` | Cargo 构建缓存（中间产物、依赖库、增量缓存），**当前已删除**；下次编译会自动重建，发布 GitHub 时无需入库（详见下方说明） |

### 构建与配置文件

| 文件 | 行数 | 职责 |
|---|---|---|
| `Cargo.toml` | 25 | 项目清单：包名 / 版本 / 作者 / 描述、运行与构建依赖、release 优化策略（体积最小 + LTO + 去符号 + panic=abort） |
| `Cargo.lock` | 2653 | 依赖精确版本与校验和锁定，保证每次编译依赖一致；**由 Cargo 自动维护，勿手动修改** |
| `build.rs` | 682 | 编译前预处理：从 ICO 提取并 zlib 压缩 64×64 图标、用纯 Rust 构造 COFF 资源嵌入图标与 `VS_VERSION_INFO`、输出链接参数 |
| `build_release.bat` | 38 | 一键打包：检查工具链 → `cargo build --release` → 复制 EXE 到根目录与 `dist\`（依赖 `%~dp0`，须留在根目录） |
| `README.md` | 自适应 | 本文件：项目说明、使用打包方式与升级指南 |

### `src\` 源码模块职责

9 个 `.rs` 文件、约 8700 行，按「入口 → 核心 → 领域模块 → 系统封装」分层：

| 文件 | 行数 | 职责 |
|---|---|---|
| `main.rs` | 75 | 程序入口、提权交接参数、窗口初始标题 / 尺寸 / 透明 |
| `app.rs` | 3406 | 核心状态机、全部界面渲染、DNS 切换 / 刷新 / 测速 / 导入、弹窗、定时器（升级主战场） |
| `models.rs` | 615 | 数据模型、预设 DNS、配置读写、版本号与版权常量、迷你 JSON |
| `network.rs` | 980 | 网卡识别、DNS 设置与恢复、ICMP 测速、IPv4 校验 |
| `theme.rs` | 1231 | 5 套主题调色板、液态玻璃渲染、标题栏主题命令 |
| `i18n.rs` | 826 | 四语种翻译表、语言枚举与切换 |
| `table_import.rs` | 749 | xlsx / csv 表格解析导入 |
| `fonts.rs` | 166 | 雅黑字体内存映射加载 |
| `win_sys.rs` | 696 | Win32 封装：DWM 亚克力、提权、文件对话框、GBK 解码、Win10 判断 |

### 关于 `target\` 构建缓存

`target\` 是 Cargo 的构建产物目录，存放编译中间产物、依赖库与增量缓存，**纯属可再生数据，已删除**（从而项目体积从约 1.5 GB 降至 4.7 MB）。删除它**不影响**源码、配置、成品 EXE，也不影响后续维护、升级与重构：

- 下次执行 `cargo build` / `cargo check` / `build_release.bat` 时会自动重新生成 `target\`；
- 由于缓存已清空，**下一次编译是全新全量构建**，会比增量编译慢一些——这是**一次性**代价，编译完成后又会恢复增量速度；
- 发布到 GitHub 时可将重新生成的 `target\` 排除在仓库之外（构建产物无需入库）。

### 升级场景 → 改动清单

- **加/改按钮、面板、交互逻辑**：只改 `app.rs`（`render_*` 渲染函数 + 对应 `on_*` 业务函数），这是最高频的升级点。
- **加/改界面文案**：在 `i18n.rs` 的 `ENTRIES` 表中加简体键 + 三语译文；涉及新界面元素时再配 `app.rs`。
- **加/换预设 DNS**：改 `models.rs` 的 `preset_dns_list()`。
- **改 DNS 设置方式 / 测速策略 / 网卡筛选**：改 `network.rs`（`apply_dns_static`、`icmp_ping_ipv4`、`query_active_adapter_native` 等）。
- **加主题或改配色 / 玻璃效果**：改 `theme.rs`（`ThemeMode`、`ALL_THEMES`、对应 `*_PALETTE`）；涉及系统标题栏时再配 `win_sys.rs::apply_window_backdrop`。
- **改 Win10/11 兼容、提权、文件对话框**：改 `win_sys.rs`。
- **改导入表格格式**：改 `table_import.rs`。
- **改窗口初始尺寸 / 图标 / 启动参数**：改 `main.rs`。
- **改字体**：改 `fonts.rs`（一般不建议改动）。

### 配套文件（非源码）

- **升版本号**：改 `Cargo.toml` 的 `version`（`build.rs` 与 `models.rs::APP_VERSION` 会自动读取，无需手改）；`README.md` 中手写的 `v2.1.0` 需同步。
- **改品牌 / 版权**：`Cargo.toml`、`build.rs`（版本资源）、`models.rs` 两个版权常量、`i18n.rs`、`README.md`。
- **换图标**：`assets\` 下两个图片文件。
- **改打包流程**：`build_release.bat`（依赖 `%~dp0` 与相对的 `target\`、`dist\`，须留在根目录）。
- `Cargo.lock` 由 Cargo 自动维护，**不要手动修改**。

一句话总结：**绝大多数功能升级只动 `app.rs`；文案动 `i18n.rs`；数据动 `models.rs`；网络动 `network.rs`；外观动 `theme.rs` + `win_sys.rs`。**

---
Copyright © 2026 JoJiu All rights reserved.
