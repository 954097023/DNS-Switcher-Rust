# 🔧 玖九 DNS 切换工具 JoJiu DNS Switcher v2.1.0
原生 **Rust + egui** 桌面 DNS 切换与并发延迟探测工具，单文件 EXE，无黑框、零外部 DLL 依赖。

## ✨ 核心亮点
- 🪟 **液态玻璃视觉**：Win11 接入原生 DWM 亚克力模糊与圆角沉浸式标题栏，四层玻璃深度质感；Win10 自动降级深色主题，规避渲染异常。
- 📐 **精致紧凑布局**：默认窗口宽 748px（最窄 672px），自定义 DNS 输入框统一行高与垂直居中，多语言排版自然协调。
- 📦 **极致体积压缩**：纯原生 PE 仅 1.90MB；移除全部重型第三方依赖，改用 Win32 原生 API 直驱；资源段从 268KB 压缩至约 24KB。
- ⚡ **超低内存占用**：空闲工作集＜10MB，日常交互 12–18MB；网卡探测与 Ping 测速直驱 `iphlpapi.dll`，无额外子进程开销，响应速度大幅提升。
- 📋 **规范版本信息**：编译内置完整 Windows 版本版权信息，状态栏展示版本号，点击可呼出多语言关于弹窗。

## 🚀 快速使用
- ▶️ 直接运行：双击 `DNS切换工具.exe`
- 🔨 编译打包：运行 `build_release.bat` 一键构建；首次为全量编译，后续自动增量。

<img width="1220" height="1154" alt="xgt" src="https://github.com/user-attachments/assets/e6ab3a27-5dc8-4935-8ea1-2b0a6177ef60" />
<img width="258" height="312" alt="yuyan" src="https://github.com/user-attachments/assets/eb36a969-5acb-43fb-ba75-da16c9513307" />


## 📂 项目结构与文件职责
### 顶层文件夹
| 文件夹 | 用途 |
|---|---|
| `src\` | 全部 Rust 源码，9 个模块约 8700 行 |
| `assets\` | 图标与徽标资源 |
| `dist\` | 发布成品 EXE 目录 |
| `.cargo\` | Cargo 构建配置说明 |
| `target\` | 编译缓存（可再生，已删除） |

### 构建与配置文件
| 文件 | 职责 |
|---|---|
| `Cargo.toml` | 项目清单、依赖与 release 优化配置 |
| `Cargo.lock` | 依赖版本锁定，Cargo 自动维护 |
| `build.rs` | 编译预处理：资源嵌入、版本信息、链接参数 |
| `build_release.bat` | 一键编译打包脚本 |
| `README.md` | 项目说明文档 |

### `src\` 源码模块
| 文件 | 职责 |
|---|---|
| `main.rs` | 程序入口、窗口初始化与提权 |
| `app.rs` | 核心界面渲染、交互与业务逻辑（主修改入口） |
| `models.rs` | 数据模型、DNS 预设与配置读写 |
| `network.rs` | 网卡识别、DNS 设置与 ICMP 测速 |
| `theme.rs` | 主题调色板、液态玻璃渲染逻辑 |
| `i18n.rs` | 四语种翻译表与语言切换 |
| `table_import.rs` | xlsx / csv 表格解析导入 |
| `fonts.rs` | 字体资源内存映射加载 |
| `win_sys.rs` | Win32 系统 API 封装 |

> `target\` 为编译产物缓存，属可再生数据，删除不影响源码与成品功能，重新执行编译会自动重建。

## 🛠️ 升级指引
功能交互改 `app.rs`，文案改 `i18n.rs`，DNS 预设改 `models.rs`，网络逻辑改 `network.rs`，外观主题改 `theme.rs` + `win_sys.rs`。

---
Copyright © 2026 JoJiu All rights reserved.
