<a id="top"></a>

<div align="center">

<img src="assets/logo.svg" width="96" height="96" alt="Wisp Logo" />

<h1>Wisp（微芒 · 灵息）</h1>

<p><strong>如缕轻盈、原生零 WebView 的 Windows 硬件监控工具 — 基于 Rust 1.101 与 <a href="https://crates.io/crates/cpui">CPUI</a> 打造。</strong></p>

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

> **为何命名为 “Wisp”？** *Wisp* 意为「一缕轻烟、微芒、灵息」。硬件监控工具本身绝不应成为系统资源的负担——Wisp 采用纯 CPU 渲染的 **CPUI** 原生界面框架（零 WebView、零 Electron、不创建多余 GPU 上下文），常驻系统托盘静默运行时几乎零开销。

---

## 核心特性

- **零 GPU 占用的原生 CPUI 界面** — 基于纯 Rust 即时模式软件渲染引擎（`cpui 0.4` + `cpui-desktop`），空闲内存约 28 MB，内置 270° 精密热力弧形表盘与 60 秒双曲线实时面积图。
- **微软官方优先的 Windows 硬件采集** — 严格采用微软官方 Win32 API（PDH `% Processor Utility`、DXGI 硬件适配器枚举、WDDM `D3DKMTQueryAdapterInfo`、PDH `GPU Engine` 与显卡官方用户态 `nvml.dll`），绝不捆绑易被 Defender 拦截的高危旧驱动（如 `WinRing0`）。
- **5 套高精度动态托盘图标风格** — 2× 超采样抗锯齿程序化 RGBA 绘制（*灵息微芒*、*双环温仪*、*双柱仪*、*数显双读*、*极简灵珠*），随 CPU / GPU 温度 5 阶段与负载强度平滑演变，并自动适配 Windows 深/浅任务栏对比度。
- **内置双语与原生态主题** — 内置**英文**与**简体中文**（默认跟随系统语言），支持**浅色（雪岚白）**、**深色（墨霭黑）**与**跟随系统**，通过 `RegNotifyChangeKeyValue` 零轮询监听系统主题实时切换。
- **安装版与便携版双发行形态** — 安装版将配置与日志存放于 `%USERPROFILE%\.Wisp`；便携版将所有用户数据保存在程序根目录，解压即用、不留残留。
- **安全可靠的自动更新机制** — 默认启动时静默检查 GitHub Releases 静态 `latest.json`（可在设置中关闭）。安装版支持进度条流式下载、SHA-256 强校验与 Inno Setup 静默安装重启一条龙；便携版一键跳转新版下载地址。

---

## 深浅色主题展示

Wisp 原创设计了 **墨霭黑（Obsidian Mist）** 与 **雪岚白（Alabaster Mist）** 两套配色体系，支持一键切换或跟随 Windows 主题自动过渡：

<table>
  <tr>
    <td align="center" width="50%">
      <strong>深色模式 · 墨霭黑</strong><br /><br />
      <img src="docs/images/demo-dark.png" alt="Wisp 深色模式宣传图" />
    </td>
    <td align="center" width="50%">
      <strong>浅色模式 · 雪岚白</strong><br /><br />
      <img src="docs/images/demo-light.png" alt="Wisp 浅色模式宣传图" />
    </td>
  </tr>
</table>

---

## 动态托盘风格

可在「**托盘与外观**」画廊中实时预览任意热阶效果，或在系统托盘右键菜单一键切换 5 套高精度图标风格，图标会随 **清凉 → 正常 → 偏暖 → 高温 → 过热** 五阶段及 CPU/GPU 使用率动态变化：

<div align="center">
  <img src="docs/images/tray-styles.png" alt="Wisp 5 套动态托盘图标风格 5 阶段展示" width="880" />
</div>

| 风格 | 设计说明 |
| :--- | :--- |
| **灵息微芒（Wisp Flame）** | 品牌标志性双流光丝带（左 CPU、右 GPU），丝带高度映射负载，色温渐变映射热阶，偏暖及以上时顶部绽放微光火花。 |
| **双环温仪（Thermal Ring）** | 瑞士表盘式同心双 270° 弧形仪（外环 CPU、内环 GPU），中心点同步映射峰值热阶。 |
| **双柱仪（Dual Bars）** | 高对比左右分栏垂直负载柱与亮白峰值顶帽，即便在 100% 缩放 16 px 任务栏上也一眼清晰。 |
| **数显双读（Digital Duo）** | 像素级对齐的双行实时数值徽章（上 CPU、下 GPU），左侧附带热阶色条。 |
| **极简灵珠（Minimal Orb）** | 低打扰禅意双半圆呼吸光球，空闲时静谧柔和，高负载高温时自然明亮扩张。 |

---

## 下载安装

前往 [GitHub Releases](https://github.com/1gcat/Wisp/releases/latest) 下载对应架构的最新发行包：

| 版本形态 | 发行包 | 配置与日志路径 | 更新体验 |
| :--- | :--- | :--- | :--- |
| **安装版**（`x64` / `arm64`） | `Wisp-<版本>-windows-<架构>-setup.exe` | `%USERPROFILE%\.Wisp\` | 支持应用内流式下载、SHA-256 校验、静默覆盖安装并自动重启 |
| **便携版**（`x64` / `arm64`） | `Wisp-<版本>-windows-<架构>-portable.zip` | `Wisp.exe` 同级目录 | 检测到新版后提供更新说明与一键跳转下载链接 |

---

## 传感器采集架构

Wisp 严格遵循安全合规与微软官方 API 优先原则：

| 指标 | 默认零驱动方案（免管理员权限） | 可选安全扩展源 |
| :--- | :--- | :--- |
| **CPU 使用率** | 微软官方 PDH `\Processor Information(_Total)\% Processor Utility`（与任务管理器口径一致），并自动回退 `GetSystemTimes` | — |
| **GPU 温度与使用率** | 微软 DXGI 适配器枚举 + WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` + PDH `\GPU Engine(*)\Utilization Percentage` + 显卡官方随驱动分发的 `nvml.dll` | 自动过滤并去重虚拟显示/间接显示适配器 |
| **CPU 温度** | 微软官方 PDH `\Thermal Zone Information(*)\High Precision Temperature`，内置台式机静态占位值自动识别 | **HWiNFO 共享内存**（`Global\HWiNFO_SENS_SM2`，只读免驱动）与现代签名 **PawnIO** 驱动探测（`winget install namazso.PawnIO`） |

> [!TIP]
> 微软尚未在 Windows 中提供官方用户态 API 直接读取桌面端 CPU 核心/封装 MSR 温度（这也是 Windows 任务管理器只显示 GPU 温度的原因）。当检测到台式机主板 ACPI 返回固定占位值（如恒定 `27.8°C`）时，Wisp 会透明标注为 **ACPI（静态占位）**，并引导你在「**传感器与更新**」页按需启用 **HWiNFO 共享内存** 或安装官方签名 **PawnIO** 驱动。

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

# 重新生成 icon.ico、icon.png 与深/浅色宣传图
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
| `crates/wisp-core` | 领域模型、定长历史环形缓冲、原子落盘 TOML 配置、安装/便携路径解析、编译期校验双语 i18n、按日轮转 `tracing` 日志与 panic 钩子、静态 `latest.json` + SHA-256 自动更新状态机 |
| `crates/wisp-platform` | Windows 系统集成（`windows 0.101`）：应用与任务栏主题查询及 `RegNotifyChangeKeyValue` 零轮询监听、`HKCU\...\Run` 自启动、`ShellExecuteW` 打开链接/目录、非提权安装器静默交接 |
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
