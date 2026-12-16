# 玖九 DNS 切换工具 v2.2.0 / JoJiu DNS Switcher v2.2.0

<p align="center">
  <a href="#简体中文"><strong>简体中文</strong></a> ·
  <a href="#english"><strong>English</strong></a>
</p>

---

<a id="简体中文"></a>

# 玖九 DNS 切换工具 v2.2.0（Rust + egui 原生超轻量多主题版）

## ✨ 核心亮点
- 🪟 **液态玻璃视觉与 Win10/11 标题栏适配**：Windows 11 接入原生 DWM 亚克力模糊与圆角沉浸式标题栏，构建四层玻璃深度质感；非 Win11 系统自动隐藏液态玻璃并回退深色主题，Windows 10 支持沉浸式深色标题栏并强制即时重绘，同时锁定 egui 双主题槽位避免控件发白。
- 📐 **精致紧凑与自适应布局**：默认窗口宽 `748px`（最窄 `672px`），底部操作卡片紧凑锁高，窗口拉伸时多余垂直空间自动分配给上方 DNS 列表；自定义 DNS 输入框统一行高与垂直居中，多语言排版自然协调。
- 📦 **极致体积压缩**：纯原生无壳 PE 仅约 `1.70 MB`；移除全部重型第三方依赖，改用纯 Rust 与 Win32 原生 API 直驱；资源段从 `268 KB` 压缩至约 `24 KB`。
- ⚡ **超低内存占用与真实测速**：空闲工作集 `< 10 MB`，日常交互 `12–18 MB`；网卡探测直驱 `iphlpapi.dll`，测速采用原生并发 UDP 53 DNS A 记录报文探测，零子进程开销。
- 📋 **规范版本信息**：编译内置完整 Windows 版本版权信息与清单，状态栏展示版本号，点击可呼出多语言「关于软件」弹窗。

## 🖼️ 界面预览

<details>
<summary><strong>点击展开查看 v2.2.0 界面截图（4 张）</strong></summary>

<br>

| <img width="420" alt="界面预览 1" src="https://github.com/user-attachments/assets/db652bfa-3e9f-48df-87bc-1db27528954a" /> | <img width="420" alt="界面预览 2" src="https://github.com/user-attachments/assets/d2330ac0-e895-4f2b-a819-71561201a9a4" /> |
| :---: | :---: |
| <img width="420" alt="界面预览 3" src="https://github.com/user-attachments/assets/69dfeb4c-fd70-4d69-ac55-0e86d147d302" /> | <img width="420" alt="界面预览 4" src="https://github.com/user-attachments/assets/f4ef658b-16b5-4b6f-bbfb-02a11d0171f1" /> |

</details>

## v2.2.0 核心亮点与深度优化

- **多网卡切换、IPv6 与 Windows 11 DoH（DNS over HTTPS）全面支持**：
  - 支持枚举并手动选择活跃网络适配器，精准指定目标网卡执行 DNS 切换与恢复，不再局限于单一默认网卡。
  - 新增 **IPv6 DNS 静态配置 / DHCP 恢复**，以及**一键启用或禁用当前网卡的 IPv6 协议绑定**。
  - 新增 **Windows 11 原生 DoH 加密 DNS 模板**自动配置与移除，内置主流公共 DNS 的 IPv6 与 DoH 映射。
- **UDP 53 真实解析测速、一键优选、定时自动测速选择优选与网络诊断工具箱**：
  - 测速引擎升级为**原生 UDP 53 DNS A 记录并发报文探测**（按语言/区域自适应探测域名，支持单次丢包重试），真实反映 DNS 解析延迟，零子进程开销。
  - 新增**「一键优选」**，自动筛选最低延迟节点并完成应用。
  - 新增**「定时自动测速选择优选」**（勾选**「定时优选」**）：
    - **秒级超时设置**：超时单位支持小数秒输入（默认 `1.2 秒`，最低支持 `0.1 秒`，最高 `10 秒`），灵活适配本地与海外节点测速。
    - **零延迟倒计时与静默自动循环**：勾选后立即显示精准实时倒计时（`下次测速：mm:ss`），倒计时结束自动静默测速并切换至最快 DNS（不弹窗打断、不阻塞下一轮），执行完成后自动开启下一轮循环。
    - **执行统计实时展示**：每次定时优选完成后，在倒计时正下方以绿/红双色实时显示 **`成功：[次数]；失败：[次数]`**。
  - 新增**域名解析诊断**（支持多目标并发诊断解析结果）与**系统网络一键重置**，满足常见网络排障需求。
- **按语言自动切换对应国家/地区预设 DNS**：
  - 切换界面语言时，内置免费公共 DNS 预设列表会实时切换为对应国家/地区的专属节点（并配套标注所属地区与 IPv6 / DoH 信息）：
    - **简体中文**：中国内地公共 DNS；
    - **繁体中文**：香港、澳门、台湾公共 DNS（统一展示并标注所属地区）；
    - **英文**：美国公共 DNS；
    - **日文**：日本公共 DNS。
  - 首次启动支持自动检测系统语言，UDP 53 测速探测域名亦随语言区域自适应。
- **自定义 DNS 管理、表格导入增强与日志导出**：
  - 支持在界面中直接添加自定义 DNS 条目并持久保存，列表支持自然排序与**虚拟化滚动渲染**。
  - 配置文件读写升级为**原子替换写入**，防止异常中断导致配置损坏；`.xlsx` / `.csv` / `.tsv` 表格导入新增可选 **IPv6 / DoH 列**支持与防内存放大保护。
  - 新增**独立日志查看弹窗**与**日志导出**功能。
- **多层光学「液态玻璃 (`Liquid Glass`)」视觉与自适应布局**：
  - Windows 11 接入原生 DWM 亚克力（Acrylic）实时窗口背景模糊（`DwmSetWindowAttribute` / `SetWindowCompositionAttribute`）与圆角沉浸式标题栏，构建四层玻璃深度体系；非 Windows 11 系统自动隐藏液态玻璃主题并回退为深色主题。
  - 修复 Windows 10 下深色标题栏需拖动窗口才重绘的问题（通过 `SetWindowPos` / `WM_NCACTIVATE` / `RedrawWindow` 强制即时刷新非客户区），同步锁定 egui Dark/Light 双主题槽位防止系统主题切换重置控件底色，并优化控件按压激活态（`active`）配色与文字对比度。
  - 首次启动默认窗口宽度收窄至 `748px`（最小支持 `672px`），底部操作与日志卡片按内容紧凑锁高，窗口拉伸时多余垂直空间全部让给上方 DNS 列表；「自定义 DNS」输入框限高 `25px` 垂直居中。
- **极致体积压缩（`~1.70 MB`，纯原生无壳 PE）与安全加固**：
  - 移除 `encoding_rs`、`serde` / `serde_json`、`zip`、`roxmltree`、`csv`、`rfd` 等全部重型第三方依赖，改由纯 Rust 轻量实现与 Win32 系统原生 API（`iphlpapi.dll`、`MultiByteToWideChar`、`GetOpenFileNameW` / `GetSaveFileNameW`）直驱。
  - 翻译词典独立拆分至 `i18n_entries.rs` 并在编译期生成二进制表直嵌（零运行时解压开销），配合零堆分配栈上模板匹配引擎与系统语言自动检测，初始化与突发任务后自动整理进程堆。
  - 系统命令统一通过 `System32` 绝对路径解析执行，提权交接参数严格校验与安全转义；编译期纯 Rust 原生嵌入 PNG-in-ICO 图标、完整 `RT_MANIFEST`（`asInvoker`、Win10/11 `supportedOS`、`PerMonitorV2` DPI、Common Controls v6）与 `VS_VERSION_INFO`（`2.2.0.0`），版本号与版权信息统一在底部状态栏展示并支持点击呼出多语言「关于软件」弹窗。

<details>
<summary><strong>展开查看 v2.1.0 历史版本核心亮点与深度优化</strong></summary>

<img width="1220" height="1154" alt="xgt" src="https://github.com/user-attachments/assets/e6ab3a27-5dc8-4935-8ea1-2b0a6177ef60" />
<img width="258" height="312" alt="yuyan" src="https://github.com/user-attachments/assets/eb36a969-5acb-43fb-ba75-da16c9513307" />

</details>

## 快速使用与打包

- **直接运行成品**：下载 GitHub Release 中的 `JoJiu-DNS-Switcher-V2.2.0.exe` 直接双击运行（或运行本地编译生成的 `dist\DNS切换工具-V2.2.0.exe`）。
- **重新编译打包**：双击 `build_release.bat`（自动读取 `Cargo.toml` 版本号并同步输出带版本号的成品 EXE 到根目录与 `dist\`）。
- **注意**：若 `target/` 构建缓存已清空，首次编译为全量构建，耗时较长属正常现象，之后恢复增量编译。

## 📂 项目结构与文件职责

### 顶层文件夹
| 文件夹 | 用途 |
|---|---|
| `src\` | 全部 Rust 源码，10 个模块约 14,100 行（各模块职责见下表） |
| `assets\` | 图标资源：`dns_switcher.ico`（多分辨率图标）、`dns_switcher_logo_44.png`（44px 徽标） |
| `dist\` | 本地发布成品目录（已由 `.gitignore` 排除，不入库） |
| `.cargo\` | Cargo 构建配置目录，内含 `config.toml`（链接参数统一由 `build.rs` 管理，此处仅作说明） |
| `.github\` | GitHub Actions 自动化工作流目录，内含 `workflows\release.yml` 自动构建发布配置 |
| `target\` | Cargo 构建缓存（中间产物、依赖库、增量缓存），纯属可再生数据，已由 `.gitignore` 排除，发布 GitHub 时无需入库 |

### 构建与配置文件
| 文件 | 行数 | 职责 |
|---|---|---|
| `Cargo.toml` | 25 | 项目清单：包名 / 版本 / 作者 / 描述、运行与构建依赖、release 优化策略（体积最小 + LTO + 去符号 + panic=abort） |
| `Cargo.lock` | 2653 | 依赖精确版本与校验和锁定，保证每次编译依赖一致；**由 Cargo 自动维护，勿手动修改** |
| `build.rs` | 757 | 编译前预处理：生成内置多语言二进制词典、提取并 zlib 压缩 64×64 图标、纯 Rust 构造 COFF 资源嵌入图标、`RT_MANIFEST` 与 `VS_VERSION_INFO`、输出链接参数 |
| `build_release.bat` | 38 | 一键打包：检查工具链 → `cargo build --release` → 复制 EXE 到根目录与 `dist\`（依赖 `%~dp0`，须留在根目录） |
| `.gitignore` | 22 | Git 忽略规则，排除 `target\`、`dist\`、`*.exe` 及临时文件 |
| `README.md` | 自适应 | 本文件：项目说明、使用打包方式与升级指南（中英双语） |

> `target\` 为编译产物缓存，属可再生数据，删除不影响源码与成品功能，重新执行编译会自动重建。

10 个 `.rs` 文件、约 14,100 行，按「入口 → 核心 → 领域模块 → 系统封装」分层：

| 文件 | 行数 | 职责 |
|---|---|---|
| `main.rs` | 104 | 程序入口、提权交接参数安全校验、窗口初始标题 / 尺寸 / 透明 |
| `app.rs` | 5606 | 核心状态机、全部界面渲染、虚拟化 DNS 列表、多网卡选择弹窗、切换 / 刷新 / 测速择优 / 诊断 / 网络重置 / 导入、独立日志弹窗与导出、弹窗队列、定时器 |
| `models.rs` | 1495 | 数据模型、四区预设 DNS、自然排序、原子配置读写、版本号与版权常量、迷你 JSON |
| `network.rs` | 2056 | 多网卡枚举与识别、IPv4/IPv6 DNS 与 Win11 DoH 设置、IPv6 协议开关、UDP 53 并发测速与域名诊断、系统网络重置、安全 System32 命令执行 |
| `theme.rs` | 1235 | 5 套主题调色板、液态玻璃渲染、标题栏主题命令 |
| `i18n.rs` | 468 | 零堆分配栈上模板匹配翻译引擎、语言枚举与系统语言检测 |
| `i18n_entries.rs` | 1034 | 四语种完整翻译词典表（简中 / 繁中 / 英文 / 日文） |
| `table_import.rs` | 1015 | `.xlsx` / `.csv` / `.tsv` 表格解析导入（支持可选 IPv6 / DoH 列与防内存放大保护） |
| `fonts.rs` | 163 | 系统 CJK 字体只读内存映射与多语种回退加载 |
| `win_sys.rs` | 943 | Win32 封装：DWM 亚克力、提权、原生打开/保存文件对话框、原子替换、UTF-16/ANSI/GBK 解码、Win10/11 判断 |

### 升级场景 → 改动清单

- **加/改按钮、面板、交互逻辑**：只改 `app.rs`（`render_*` 渲染函数 + 对应 `on_*` 业务函数），这是最高频的升级点。
- **加/改界面文案**：在 `i18n_entries.rs` 的 `ENTRIES` 表中加简体键 + 三语译文；涉及新界面元素时再配 `app.rs`。
- **加/换预设 DNS**：改 `models.rs` 的 `preset_dns_list_for_lang()`；涉及内置 IPv6 / DoH 映射时同步改 `network.rs` 的 `preset_ipv6_and_doh()`。
- **改 DNS 设置方式 / 测速策略 / 网卡筛选 / 诊断重置**：改 `network.rs`（`apply_dns_static`、`apply_ipv6_dns_static`、`apply_win11_doh_template`、`dns_udp53_probe_ipv4_with_domain`、`diagnose_domain_resolve`、`list_active_adapters`、`reset_system_network` 等）。
- **加主题或改配色 / 玻璃效果**：改 `theme.rs`（`ThemeMode`、`ALL_THEMES`、对应 `*_PALETTE`）；涉及系统标题栏时再配 `win_sys.rs::apply_window_backdrop`。
- **改 Win10/11 兼容、提权、文件对话框**：改 `win_sys.rs`。
- **改导入表格格式**：改 `table_import.rs`。
- **改窗口初始尺寸 / 图标 / 启动参数**：改 `main.rs`。
- **改字体**：改 `fonts.rs`（一般不建议改动）。

### 配套文件（非源码）

- **升版本号**：改 `Cargo.toml` 的 `version`（`build.rs` 与 `models.rs::APP_VERSION` 会自动读取，无需手改）；`README.md` 中手写的版本号需同步。
- **改品牌 / 版权**：`Cargo.toml`、`build.rs`（版本资源）、`models.rs` 两个版权常量、`i18n.rs`、`README.md`。
- **换图标**：`assets\` 下两个图片文件。
- **改打包流程**：`build_release.bat`（依赖 `%~dp0` 与相对的 `target\`、`dist\`，须留在根目录）。
- `Cargo.lock` 由 Cargo 自动维护，**不要手动修改**。

一句话总结：**绝大多数功能升级只动 `app.rs`；文案动 `i18n_entries.rs`；数据动 `models.rs`；网络动 `network.rs`；外观动 `theme.rs` + `win_sys.rs`。**

---

<a id="english"></a>

# JoJiu DNS Switcher v2.2.0 (Native Ultra-Lightweight Rust + egui Multi-Theme Edition)

A native **Rust + egui (`eframe`)** desktop DNS switcher and concurrent latency probing tool for Windows. Single standalone executable with no console window, zero external DLL dependencies, and zero private font heap copies.

## 🖼️ Screenshots

<details>
<summary><strong>Click to expand v2.2.0 UI screenshots (4 images)</strong></summary>

<br>

| <img width="420" alt="Screenshot 1" src="https://github.com/user-attachments/assets/db652bfa-3e9f-48df-87bc-1db27528954a" /> | <img width="420" alt="Screenshot 2" src="https://github.com/user-attachments/assets/d2330ac0-e895-4f2b-a819-71561201a9a4" /> |
| :---: | :---: |
| <img width="420" alt="Screenshot 3" src="https://github.com/user-attachments/assets/69dfeb4c-fd70-4d69-ac55-0e86d147d302" /> | <img width="420" alt="Screenshot 4" src="https://github.com/user-attachments/assets/f4ef658b-16b5-4b6f-bbfb-02a11d0171f1" /> |

</details>

## v2.2.0 Highlights & Deep Optimizations

- **Multi-Adapter Selection, IPv6 & Windows 11 DoH (DNS over HTTPS)**:
  - Enumerate and manually select any active network adapter for DNS switching and DHCP restoration instead of being limited to a single default adapter.
  - Added **static IPv6 DNS configuration / DHCP restoration** and a **one-click toggle to enable or disable IPv6 protocol binding** on the active adapter.
  - Added **Windows 11 native DoH encrypted DNS template** auto-configuration and removal, with built-in IPv6 and DoH mappings for major public DNS providers.
- **UDP 53 Real Resolution Probing, One-Click Auto-Best, Scheduled Auto-Best & Network Diagnostics**:
  - Upgraded the latency benchmark engine to **native concurrent UDP 53 DNS A-record packet probing** (with region-adaptive probe domains and single-packet retry), measuring real DNS resolution latency with zero subprocess overhead.
  - Added **One-Click Auto-Best** to automatically pick and apply the lowest-latency server.
  - Added **Scheduled Auto-Best Speed Test**:
    - **Sub-second Timeout**: Timeout is configured in seconds with decimal precision (default `1.2s`, minimum `0.1s`, maximum `10s`).
    - **Zero-Delay Countdown & Silent Auto-Loop**: Checking **Auto-Best** immediately starts a smooth, accurate countdown (`Next: mm:ss`). When it hits zero, it silently probes and switches to the fastest DNS without modal interruptions, then automatically starts the next cycle.
    - **Live Success / Failure Counters**: After each scheduled run, a color-coded counter (`OK: [n]` in green; `Fail: [n]` in red) is displayed directly beneath the countdown.
  - Added **Domain Resolution Diagnostics** (concurrent multi-target resolution checks) and **One-Click System Network Reset** for common troubleshooting.
- **Language-Based Country/Region Preset DNS Auto-Switching**:
  - Switching the UI language dynamically switches the built-in free public DNS preset list to the corresponding country/region (complete with region tags and IPv6 / DoH metadata):
    - **Simplified Chinese**: Mainland China public DNS;
    - **Traditional Chinese**: Hong Kong, Macau & Taiwan public DNS (displayed together with region tags);
    - **English**: United States public DNS;
    - **Japanese**: Japan public DNS.
  - Automatically detects the OS locale on first launch, and adapts UDP 53 probe domains to the active language region.
- **Custom DNS Management, Enhanced Table Import & Log Export**:
  - Add and persist custom DNS entries directly in the UI, with natural sorting and **virtualized scroll rendering** for large lists.
  - Upgraded config persistence to **atomic file replacement** to prevent corruption; `.xlsx` / `.csv` / `.tsv` table import now supports optional **IPv6 / DoH columns** with memory-amplification protection.
  - Added a **standalone log viewer modal** and **export logs to text file**.
- **Multi-Layer Optical "Liquid Glass" Visuals & Adaptive Layout**:
  - Native Windows 11 DWM Acrylic real-time backdrop blur (`DwmSetWindowAttribute` / `SetWindowCompositionAttribute`) with rounded immersive titlebar and a four-layer glass depth hierarchy. On non-Windows 11 systems, Liquid Glass is automatically hidden (falling back to Dark theme).
  - Fixed Windows 10 dark titlebar non-client redraw lag (forcing immediate repaint via `SetWindowPos` / `WM_NCACTIVATE` / `RedrawWindow`), locked both egui Dark/Light style slots to prevent OS theme changes from resetting input/checkbox backgrounds, and refined widget active-state fill and text contrast.
  - Compact default startup width (`748px`, minimum `672px`) with a height-locked bottom action/log card so extra vertical space automatically expands the DNS list; custom DNS inputs are vertically centered at `25px`.
- **Ultra-Small Binary (`~1.70 MB`, Unpacked Native PE) & Security Hardening**:
  - Removed heavy dependencies (`encoding_rs`, `serde`/`serde_json`, `zip`, `roxmltree`, `csv`, `rfd`) in favor of pure Rust lightweight implementations and native Win32 APIs (`iphlpapi.dll`, `MultiByteToWideChar`, `GetOpenFileNameW` / `GetSaveFileNameW`).
  - Split the four-language dictionary into `i18n_entries.rs` and embedded it as a pre-built binary table (`i18n_dict.bin`, zero runtime decompression overhead) with a zero-heap-allocation stack template matcher and automatic process heap trimming after initialization/burst tasks.
  - System commands are resolved via absolute `System32` paths with strict UAC handoff argument validation and escaping. Pure Rust build-time COFF `.rsrc` embeds PNG-in-ICO icons, full `RT_MANIFEST` (`asInvoker`, Win10/11 `supportedOS`, `PerMonitorV2` DPI, Common Controls v6), and `VS_VERSION_INFO` (`2.2.0.0`).

<details>
<summary><strong>Expand to view v2.1.0 historical highlights & optimizations</strong></summary>

- **Multi-Layer Optical "Liquid Glass" Theme (Windows 11 only)**:
  - Native Windows 11 DWM Acrylic real-time window backdrop blur (`DwmSetWindowAttribute` / `SetWindowCompositionAttribute`) and rounded immersive titlebar.
  - Automatically hides Liquid Glass on Windows 10 (falling back to Dark theme) with a fixed light titlebar to avoid initial rendering glitches on Win10 transparent windows.
  - Four-layer glass depth system: fluid aurora defocused backdrop → dual-prism Fresnel refractive main cards → translucent ice-crystal tiles/rows & recessed dark-crystal inputs → high-density frosted popups & modals.
- **Compact Layout & Control Refinements**:
  - Narrowed default startup window width from `910px` to `748px` (minimum `672px`) to eliminate excess right-side whitespace across all 4 languages.
  - Unified Custom DNS row height (`38px`) and strictly capped input box height (`25px`, vertically centered).
- **Extreme Binary Size Reduction (`2.39 MB` → `1.90 MB`, Unpacked Native PE)**:
  - Removed `encoding_rs`, `serde`/`serde_json`, `zip`, `roxmltree`, `csv`, and `rfd`, replacing them with lightweight pure Rust code and Win32 APIs.
  - Re-encoded high-res icon frames as PNG-in-ICO and zlib-compressed the embedded brand logo, shrinking `.rsrc` from `268 KB` to `~24 KB`.
- **Ultra-Low Memory Footprint (`< 10 MB` idle working set, `~12–18 MB` active)**:
  - Native `iphlpapi.dll` (`GetAdaptersAddresses` + `GetBestInterface` + `IcmpSendEcho`) and direct registry reads eliminated `powershell.exe` / `ping.exe` subprocess overhead.
  - Zero-heap-allocation translation matching, trimmed thread stacks, and automatic process heap trimming.
- **Complete Version & Copyright Metadata**:
  - Pure Rust COFF `.rsrc` embedding of `VS_VERSION_INFO` (`2.1.0.0`), unified footer version/copyright display, and clickable multilingual "About" dialog.

</details>

## Quick Start & Build

- **Run Directly**: Download `JoJiu-DNS-Switcher-V2.2.0.exe` from GitHub Releases and double-click to run (or run the locally built `dist\DNS切换工具-V2.2.0.exe`).
- **Rebuild & Package**: Double-click `build_release.bat` (automatically reads the version from `Cargo.toml` and syncs the versioned EXE to both root and `dist\`).
- **Note**: If the `target/` build cache has been cleaned, the first build will be a full compilation; subsequent builds will be incremental.

## Project Structure & File Responsibilities

### Top-Level Directories

| Directory | Purpose |
|---|---|
| `src\` | All Rust source code: 10 modules, ~14,100 lines (details below) |
| `assets\` | Icon assets: `dns_switcher.ico` (multi-resolution) and `dns_switcher_logo_44.png` (44px badge) |
| `dist\` | Local release output folder (excluded by `.gitignore`, not committed to GitHub) |
| `.cargo\` | Cargo config directory (`config.toml`; linker flags are managed centrally in `build.rs`) |
| `.github\` | GitHub Actions workflows (`workflows\release.yml` for automated release builds) |
| `target\` | Cargo build cache (regenerable artifacts, excluded by `.gitignore`, not committed to GitHub) |

### Build & Config Files

| File | Lines | Responsibility |
|---|---|---|
| `Cargo.toml` | 25 | Crate manifest: metadata, dependencies, and release profile (`opt-level="z"`, LTO, strip, `panic="abort"`) |
| `Cargo.lock` | 2653 | Exact dependency lockfile; **managed automatically by Cargo, do not edit manually** |
| `build.rs` | 758 | Build script: extracts & zlib-compresses 64×64 icon, generates pure-Rust COFF `.rsrc` for icons, `RT_MANIFEST`, and `VS_VERSION_INFO`, emits linker flags |
| `build_release.bat` | 38 | One-click build & package script (`cargo build --release` → copy EXE to root and `dist\`; must remain in root) |
| `.gitignore` | — | Git ignore rules excluding `target\` and temporary files |
| `README.md` | Dynamic | Bilingual project documentation, build instructions, and upgrade guide |

### `src\` Module Responsibilities

10 `.rs` files (~14,100 lines), layered as Entry → Core → Domain Modules → System Wrappers:

| File | Lines | Responsibility |
|---|---|---|
| `main.rs` | 104 | Entry point, UAC elevation handoff argument validation, initial window title / size / transparency |
| `app.rs` | 5606 | Core state machine, UI rendering, virtualized DNS list, adapter picker popup, switch / refresh / fastest-DNS / diagnose / network-reset / import actions, standalone log modal & export, modal queue, timers |
| `models.rs` | 1495 | Data models, 4-region preset DNS lists, natural sorting, atomic config persistence, version/copyright constants, mini JSON parser |
| `network.rs` | 2056 | Multi-adapter enumeration, IPv4/IPv6 DNS & Win11 DoH configuration, IPv6 protocol toggle, concurrent UDP 53 probing & domain diagnostics, system network reset, safe `System32` command execution |
| `theme.rs` | 1235 | 5 theme palettes, Liquid Glass rendering, titlebar theme commands |
| `i18n.rs` | 468 | Zero-heap-allocation stack template translation engine, language enum, OS locale detection |
| `i18n_entries.rs` | 1034 | Complete 4-language translation dictionary (ZH-CN / ZH-TW / EN / JA) |
| `table_import.rs` | 1015 | `.xlsx` / `.csv` / `.tsv` table importer (optional IPv6 / DoH columns + memory-amplification protection) |
| `fonts.rs` | 163 | Read-only memory-mapped system CJK fonts with multilingual fallback |
| `win_sys.rs` | 943 | Win32 wrappers: DWM Acrylic, UAC elevation, native open/save file dialogs, atomic file replace, UTF-16/ANSI/GBK decoding, Win10/11 detection |

### Upgrade Guide → Files to Modify

- **UI buttons, panels & interactions**: `app.rs` (`render_*` and `on_*` handlers).
- **UI copy / translations**: `i18n_entries.rs` (`ENTRIES` table) + `app.rs` if adding new elements.
- **Preset DNS entries**: `models.rs` (`preset_dns_list_for_lang()`) and `network.rs` (`preset_ipv6_and_doh()`) for IPv6/DoH mappings.
- **DNS application / probing / adapter / diagnostics / reset**: `network.rs`.
- **Themes / colors / glass effects**: `theme.rs` (+ `win_sys.rs::apply_window_backdrop` for titlebar changes).
- **Win10/11 compatibility, UAC, file dialogs**: `win_sys.rs`.
- **Table import formats**: `table_import.rs`.
- **Startup window size / icon / CLI args**: `main.rs`.
- **Version bump**: Update `version` in `Cargo.toml` (`build.rs` and `models.rs::APP_VERSION` read it automatically) and sync `README.md`.

In short: **UI/features → `app.rs`; copy → `i18n_entries.rs`; data → `models.rs`; networking → `network.rs`; visuals → `theme.rs` + `win_sys.rs`.**

---
Copyright © 2026 JoJiu All rights reserved.
