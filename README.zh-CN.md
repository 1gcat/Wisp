<a id="top"></a>

<div align="center">

<img src="assets/logo.svg" width="96" height="96" alt="Wisp Logo" />

<h1>Wisp</h1>

<p><strong>轻量、原生的 Windows 硬件监控工具，基于 Rust 1.101 与 <a href="https://crates.io/crates/cpui">CPUI</a> 构建，无需 WebView。</strong></p>

<p>
  <a href="README.md">English</a> · <strong>简体中文</strong>
</p>

<p>
  <a href="https://github.com/1gcat/Wisp/actions/workflows/ci.yml"><img src="https://github.com/1gcat/Wisp/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/1gcat/Wisp/releases/latest"><img src="https://img.shields.io/github/v/release/1gcat/Wisp?style=flat&logo=github&label=Release&color=0891B2" alt="Latest Release" /></a>
  <a href="https://github.com/1gcat/Wisp/releases"><img src="https://img.shields.io/github/downloads/1gcat/Wisp/total?style=flat&logo=github&label=Downloads&color=0D9488" alt="Total Downloads" /></a>
  <a href="https://github.com/1gcat/Wisp/stargazers"><img src="https://img.shields.io/github/stars/1gcat/Wisp?style=flat&logo=github&label=Stars&color=F59E0B" alt="GitHub Stars" /></a>
  <a href="https://github.com/1gcat/Wisp/issues"><img src="https://img.shields.io/github/issues/1gcat/Wisp?style=flat&logo=github&label=Issues&color=8957E5" alt="GitHub Issues" /></a>
  <a href="https://github.com/1gcat/Wisp/commits/main"><img src="https://img.shields.io/github/last-commit/1gcat/Wisp?style=flat&logo=git&label=Last%20Commit&color=6E7681" alt="Last Commit" /></a>
</p>

<p>
  <a href="https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/"><img src="https://img.shields.io/badge/Rust-1.101%2B%20(Edition%202024)-000000?style=flat&logo=rust&logoColor=white" alt="Rust 1.101+" /></a>
  <a href="https://crates.io/crates/cpui"><img src="https://img.shields.io/badge/UI-CPUI%200.4-06B6D4?style=flat" alt="CPUI" /></a>
  <a href="#下载安装"><img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=flat" alt="支持平台 Windows" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MITNC--1.1-D93025?style=flat" alt="License: MITNC-1.1" /></a>
</p>

<p>
  <a href="#核心特性">核心特性</a> ·
  <a href="#深浅色主题展示">界面展示</a> ·
  <a href="#动态托盘风格">托盘风格</a> ·
  <a href="#下载安装">下载安装</a> ·
  <a href="#传感器采集架构">传感器架构</a> ·
  <a href="#源码构建">源码构建</a> ·
  <a href="#star-趋势">Star 趋势</a> ·
  <a href="#许可证">许可证</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/demo-light.png" />
  <img src="docs/images/demo-dark.png" alt="Wisp 硬件监控界面预览" width="880" />
</picture>

</div>

<br />

**Wisp** 是一款面向 Windows 10 / 11 的轻量级原生硬件监控工具，用于实时监测 CPU 与 GPU 的温度和使用率。它基于 Rust 与 [CPUI](https://crates.io/crates/cpui) 编写，采用纯 CPU 软件渲染，不依赖 WebView 或 Electron，不创建 GPU 渲染上下文；在硬件采集上优先调用微软官方 Windows API，不捆绑存在安全隐患的旧内核驱动。

> **为什么叫“Wisp”？** 英文 *wisp* 意为“一缕轻烟”或“一缕薄雾”。硬件监控工具本身不应成为系统资源的负担——Wisp 空闲时内存占用约 28 MB，收起至系统托盘后停止界面重绘，后台开销极低。

---

## 核心特性

- **纯 CPU 渲染的原生界面**：基于纯 Rust 即时模式软件渲染框架（`cpui 0.4` + `cpui-desktop`），不创建 GPU 上下文，空闲内存占用约 28 MB，内置 270° 弧形仪表与 60 秒双指标实时面积图。
- **官方接口优先的硬件采集**：优先调用微软官方 Windows API（PDH `% Processor Utility`、DXGI 硬件适配器枚举、WDDM `D3DKMTQueryAdapterInfo`、PDH `GPU Engine`）及显卡厂商官方用户态库（如 `nvml.dll`），不捆绑易被 Windows Defender 拦截的高危旧驱动（如 `WinRing0`）。
- **5 套高精度动态托盘图标**：采用 2× 超采样抗锯齿实时绘制，内置 5 套风格（*灵息微芒*、*双环温仪*、*双柱仪*、*数显双读*、*极简灵珠*），随 CPU / GPU 五个温度阶段与负载变化实时更新，并自动适配 Windows 深/浅色任务栏。
- **内置双语与自适应主题**：内置**英文**与**简体中文**（默认跟随系统语言），提供 **浅色（雪岚白）**、**深色（墨霭黑）** 与 **跟随系统** 三种模式，通过 `RegNotifyChangeKeyValue` 监听系统主题变更并即时切换，无需轮询。
- **安装版与便携版**：安装版将配置与日志存放于 `%USERPROFILE%\.Wisp`；便携版将所有用户数据保存在 `Wisp.exe` 同级目录，解压即用、不写入其他目录。
- **带校验的自动更新**：默认在启动时静默检查 GitHub Releases 的静态 `latest.json`（可在设置中关闭）。安装版支持流式下载（带进度显示）、SHA-256 完整性校验，以及 Inno Setup 静默更新并自动重启；便携版提供更新提示与新版下载链接。

---

## 深浅色主题展示

Wisp 内置 **墨霭黑（Obsidian Mist）** 与 **雪岚白（Alabaster Mist）** 两套深浅主题配色，支持手动切换或随 Windows 系统主题自动同步：

<table>
  <tr>
    <td align="center" width="50%">
      <strong>深色模式 · 墨霭黑</strong><br /><br />
      <img src="docs/images/demo-dark.png" alt="Wisp 深色模式界面预览" />
    </td>
    <td align="center" width="50%">
      <strong>浅色模式 · 雪岚白</strong><br /><br />
      <img src="docs/images/demo-light.png" alt="Wisp 浅色模式界面预览" />
    </td>
  </tr>
</table>

---

## 动态托盘风格

在 **托盘与外观** 页面中可实时预览各温度阶段的图标效果，也可通过系统托盘右键菜单一键切换 5 套风格。图标会随 **清凉 → 正常 → 偏暖 → 高温 → 过热** 五个温度阶段以及 CPU / GPU 使用率实时变化：

<div align="center">
  <img src="docs/images/tray-styles.png" alt="Wisp 5 套动态托盘图标风格在 5 个温度阶段下的展示" width="880" />
</div>

| 风格 | 设计说明 |
| :--- | :--- |
| **灵息微芒（Wisp Flame）** | 双火焰状光带（左 CPU、右 GPU），高度反映负载，颜色随温度阶段变化；达到偏暖及以上状态时，顶部亮起提示光点。 |
| **双环温仪（Thermal Ring）** | 同心双 270° 弧形仪表（外环 CPU、内环 GPU），中心圆点颜色同步指示当前最高温度阶段。 |
| **双柱仪（Dual Bars）** | 高对比度左右垂直柱状条，顶部带有高亮边缘，即使在 100% 缩放的 16 px 任务栏中依然清晰易读。 |
| **数显双读（Digital Duo）** | 像素对齐的双行实时数值显示（上方 CPU、下方 GPU），左侧配有温度状态色条。 |
| **极简灵珠（Minimal Orb）** | 简约克制的左右双半圆光球（左 CPU、右 GPU），颜色随温度阶段变化，半径与中心光点随负载升高而扩大。 |

---

## 下载安装

前往 [GitHub Releases](https://github.com/1gcat/Wisp/releases/latest) 下载对应架构的最新发行包：

| 版本形态 | 发行包 | 配置与日志路径 | 更新体验 |
| :--- | :--- | :--- | :--- |
| **安装版**（`x64` / `arm64`） | `Wisp-<版本>-windows-<架构>-setup.exe` | `%USERPROFILE%\.Wisp\` | 支持应用内流式下载、SHA-256 校验，以及静默覆盖安装并自动重启 |
| **便携版**（`x64` / `arm64`） | `Wisp-<版本>-windows-<架构>-portable.zip` | `Wisp.exe` 同级目录 | 检测到新版本后展示更新说明，并提供一键跳转下载链接 |

---

## 传感器采集架构

Wisp 在硬件数据采集上优先使用微软官方 API，兼顾安全性、HVCI / Windows Defender 兼容性与免提权运行：

| 指标 | 默认零驱动方案（免管理员权限） | 可选安全扩展源 |
| :--- | :--- | :--- |
| **CPU 使用率** | 微软官方 PDH `\Processor Information(_Total)\% Processor Utility`（与任务管理器口径一致），不可用时自动回退至 `GetSystemTimes` | — |
| **GPU 温度与使用率** | 微软 DXGI 适配器枚举 + WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` + PDH `\GPU Engine(*)\Utilization Percentage` + 显卡厂商官方用户态 `nvml.dll` | 自动过滤并去重虚拟显示与间接显示适配器 |
| **CPU 温度** | 微软官方 PDH `\Thermal Zone Information(*)\High Precision Temperature`，内置台式机静态占位值自动识别 | **HWiNFO 共享内存**（`Global\HWiNFO_SENS_SM2`，只读免驱动）与已签名的 **PawnIO** 驱动检测（`winget install namazso.PawnIO`） |

> [!TIP]
> 微软尚未在 Windows 中提供官方用户态 API 直接读取桌面端 CPU 核心/封装 MSR 温度（这也是 Windows 任务管理器只显示 GPU 温度的原因）。当检测到台式机主板 ACPI 返回固定占位值（如恒定 `27.8°C`）时，Wisp 会如实标注为 **ACPI（静态占位）**，并引导你在 **传感器与更新** 页面按需启用 **HWiNFO 共享内存**，或安装官方签名的 **PawnIO** 驱动。

---

## 源码构建

### 环境要求

- **Rust 1.101.0+**（Windows MSVC 工具链：`x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc`）
- **Inno Setup 6**（可选，仅打包 `.exe` 安装包时需要 `iscc` 在 `PATH` 中）

### 常用命令

```powershell
git clone https://github.com/1gcat/Wisp.git
cd Wisp

# 运行安装版开发构建
cargo run -p wisp-app

# 运行便携版开发构建（数据写入程序同目录）
cargo run -p wisp-app --features portable

# 打包安装版与便携版
cargo xtask build-all --arch x64

# 重新生成 icon.ico、icon.png 及深/浅色预览图
cargo xtask gen-assets

# 提交前完整校验
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --features wisp-app/portable -- -D warnings
cargo test --workspace
cargo test -p wisp-core -p wisp-app --features portable
```

<details>
<summary><strong>工作区架构</strong>（点击展开）</summary>

<br />

| 路径 | 职责 |
| :--- | :--- |
| `crates/wisp-core` | 领域模型、定长历史环形缓冲、原子写入 TOML 配置、安装/便携路径解析、编译期校验双语 i18n、按日轮转 `tracing` 日志与 panic 钩子、静态 `latest.json` + SHA-256 自动更新状态机 |
| `crates/wisp-platform` | Windows 系统集成（`windows 0.101`）：应用与任务栏主题查询及 `RegNotifyChangeKeyValue` 事件监听、`HKCU\...\Run` 自启动、`ShellExecuteW` 打开链接/目录、非提权静默拉起安装程序 |
| `crates/wisp-sensors` | 安全 RAII 硬件采集引擎（`#![deny(unsafe_op_in_unsafe_fn)]`）：PDH CPU 使用率、DXGI + WDDM D3DKMT + PDH GPU Engine + 动态 NVML、可插拔 ACPI / HWiNFO SM2 / PawnIO CPU 温度链 |
| `crates/wisp-tray-art` | 2× 超采样 `tiny-skia` 程序化 RGBA 托盘图标渲染器（5 套动态风格） |
| `crates/wisp-app` | CPUI 0.4.3 桌面宿主（`cpui`、`cpui-desktop`）、自定义 `Painter` 弧形仪表与面积图、单实例与托盘生命周期、`cpui-test` 无头 UI 测试 |
| `xtask` | 安装包/便携包构建编排、`latest.json` 清单生成与确定性 SVG/CPUI 视觉资源管线 |
| `installer/wisp.iss` | Inno Setup 6 安装包脚本，支持自动更新静默握手参数（`/WISP_READY_FILE=`、`/WISP_PID=`、`/RELAUNCH`） |

</details>

---

## Star 趋势

<div align="center">

<a href="https://www.star-history.com/#1gcat/Wisp&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=1gcat/Wisp&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=1gcat/Wisp&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=1gcat/Wisp&type=Date" />
  </picture>
</a>

</div>

---

## 许可证

> [!IMPORTANT]
> **MIT + No Capture License（[`MITNC-1.1`](LICENSE)）**：本仓库全部源代码、文档、视觉资产与配置均受 **[MIT + No Capture License (`MITNC-1.1`)](LICENSE)**（`LicenseRef-MITNC-1.1`，源自 [the-shop/mitnc](https://github.com/the-shop/mitnc)）约束。所有非受排除方均可免费使用、修改与分发；对 [`LICENSE`](LICENSE) 第 2 节定义的受排除方（Excluded Party）保留全部可保留权利（含安全港条款、独立用户临时推理例外及 30 天公开可验证整改恢复机制）。

<div align="right">

[↑ 返回顶部](#top)

</div>
