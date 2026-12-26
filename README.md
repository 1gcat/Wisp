<a id="top"></a>

<div align="center">

<img src="assets/logo.svg" width="96" height="96" alt="Wisp logo" />

<h1>Wisp</h1>

<p><strong>Lightweight, native Windows hardware monitor built with Rust 1.101 and <a href="https://crates.io/crates/cpui">CPUI</a> — no WebView required.</strong></p>

<p>
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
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
  <a href="#installation"><img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?style=flat" alt="Platform Windows" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MITNC--1.1-D93025?style=flat" alt="License: MITNC-1.1" /></a>
</p>

<p>
  <a href="#features">Features</a> ·
  <a href="#theme-showcase">Theme Showcase</a> ·
  <a href="#dynamic-tray-styles">Tray Styles</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#sensor-architecture">Sensors</a> ·
  <a href="#building-from-source">Build</a> ·
  <a href="#star-history">Star History</a> ·
  <a href="#license">License</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/demo-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/demo-light.png" />
  <img src="docs/images/demo-dark.png" alt="Wisp Hardware Monitor preview" width="880" />
</picture>

</div>

<br />

**Wisp** is a lightweight, native hardware monitor for Windows 10 and 11 that tracks CPU and GPU temperature and utilization in real time. Written in Rust with [CPUI](https://crates.io/crates/cpui), it renders its interface purely on the CPU without WebView, Electron, or a GPU rendering context. Hardware telemetry relies primarily on official Microsoft Windows APIs, avoiding bundled legacy kernel drivers.

> **Why "Wisp"?** A *wisp* is a thin curl of smoke or mist. A hardware monitor should never become a burden on the system it measures — Wisp uses roughly 28 MB of memory at idle and stops drawing frames once minimized to the Windows system tray, staying out of the way in the background.

---

## Features

- **Pure-CPU Native Interface** — Built with immediate-mode Rust software rendering (`cpui 0.4` + `cpui-desktop`) and no GPU context (~28 MB idle memory footprint), featuring 270° arc gauges and live 60-second dual-series area charts.
- **Official-First Windows Telemetry** — Prioritizes official Microsoft Windows APIs (PDH `% Processor Utility`, DXGI hardware adapter enumeration, WDDM `D3DKMTQueryAdapterInfo`, and PDH `GPU Engine`) alongside official vendor user-mode libraries such as `nvml.dll`, with zero bundled vulnerable kernel drivers (never `WinRing0`).
- **5 High-DPI Dynamic Tray Icon Styles** — 2× supersampled anti-aliased RGBA procedural icons (*Wisp Flame*, *Thermal Ring*, *Dual Bars*, *Digital Duo*, *Minimal Orb*) reacting across 5 thermal stages and CPU/GPU utilization levels, with automatic Windows taskbar contrast adaptation.
- **Bilingual & System-Native Theming** — Built-in **English** and **简体中文** (follows OS locale by default) plus **Light** (*Alabaster Mist*), **Dark** (*Obsidian Mist*), and **Follow System** modes, driven by event-based Windows registry notifications (`RegNotifyChangeKeyValue`) without polling.
- **Installed & Portable Editions** — Installed builds store config and rolling logs in `%USERPROFILE%\.Wisp`; Portable builds keep all data right beside `Wisp.exe`.
- **Verified Auto-Updater** — Checks static HTTPS `latest.json` on startup (toggleable). Installed builds support streaming download + SHA-256 verification + silent Inno Setup handoff; Portable builds jump directly to the new release download.

---

## Theme Showcase

Wisp includes two built-in palettes — **Obsidian Mist** (Dark) and **Alabaster Mist** (Light) — with manual switching and automatic Windows theme synchronization:

<table>
  <tr>
    <td align="center" width="50%">
      <strong>Dark Mode · Obsidian Mist</strong><br /><br />
      <img src="docs/images/demo-dark.png" alt="Wisp Dark Mode Showcase" />
    </td>
    <td align="center" width="50%">
      <strong>Light Mode · Alabaster Mist</strong><br /><br />
      <img src="docs/images/demo-light.png" alt="Wisp Light Mode Showcase" />
    </td>
  </tr>
</table>

---

## Dynamic Tray Styles

Preview any thermal stage live in the **Tray & Style** tab or switch styles directly from the system tray context menu. Every style adapts across five thermal stages (**Cool → Normal → Warm → Hot → Critical**) and CPU/GPU utilization:

<div align="center">
  <img src="docs/images/tray-styles.png" alt="Wisp 5 Dynamic Tray Icon Styles across 5 Thermal Stages" width="880" />
</div>

| Style | Description |
| :--- | :--- |
| **Wisp Flame** | Dual flame-shaped ribbons (CPU left, GPU right); height reflects load, color follows thermal stages, and a top spark indicator appears at Warm and above. |
| **Thermal Ring** | Concentric 270° arc gauges (outer CPU, inner GPU) with a central dot reflecting the peak thermal stage. |
| **Dual Bars** | High-contrast split vertical bars with bright top highlights — sharp and legible even on 100% DPI 16 px taskbars. |
| **Digital Duo** | Pixel-aligned dual-row live numeric display (CPU top, GPU bottom) with thermal-stage color bars on the left. |
| **Minimal Orb** | Minimalist split orb (CPU left, GPU right) whose color tracks thermal stages while its radius and inner dot expand with load. |

---

## Installation

Download the latest Windows package from [GitHub Releases](https://github.com/1gcat/Wisp/releases/latest):

| Edition | Artifact | Data Directory | Update Experience |
| :--- | :--- | :--- | :--- |
| **Installed** (`x64` / `arm64`) | `Wisp-<version>-windows-<arch>-setup.exe` | `%USERPROFILE%\.Wisp\` | One-click download, SHA-256 verification, silent Inno Setup install & relaunch |
| **Portable** (`x64` / `arm64`) | `Wisp-<version>-windows-<arch>-portable.zip` | Same directory as `Wisp.exe` | Notifies new version & opens direct release download link |

---

## Sensor Architecture

Wisp prioritizes security, HVCI / Windows Defender compatibility, and Microsoft official Windows APIs:

| Metric | Primary Source (Zero-Driver, Unprivileged) | Optional Extended Providers |
| :--- | :--- | :--- |
| **CPU Utilization** | Microsoft PDH `\Processor Information(_Total)\% Processor Utility` (matches Task Manager) + `GetSystemTimes` fallback | — |
| **GPU Usage & Temp** | Microsoft DXGI + WDDM `D3DKMTQueryAdapterInfo(KMTQAITYPE_ADAPTERPERFDATA)` + PDH `\GPU Engine(*)\Utilization Percentage` + official user-mode `nvml.dll` | Automatically deduplicates virtual/indirect display adapters |
| **CPU Temperature** | Microsoft PDH `\Thermal Zone Information(*)\High Precision Temperature` with automatic static-ACPI desktop placeholder detection | **HWiNFO Shared Memory** (`Global\HWiNFO_SENS_SM2`, read-only zero-driver) & **PawnIO** signed driver detection (`winget install namazso.PawnIO`) |

> [!TIP]
> Microsoft does not expose an official user-mode Win32 API for desktop CPU die/package MSR temperatures (which is why Windows Task Manager only shows GPU temperature). On desktop motherboards where ACPI reports a fixed zone value (e.g., `27.8°C`), Wisp transparently labels the source as **ACPI (Static)** and lets you enable **HWiNFO Shared Memory** or **PawnIO** in **Sensors & Updates**.

---

## Building from Source

### Prerequisites

- **Rust 1.101.0+** (`x86_64-pc-windows-msvc` or `aarch64-pc-windows-msvc`)
- **Inno Setup 6** (`iscc` on `PATH`, optional — only needed for building `.exe` installers)

### Commands

```powershell
git clone https://github.com/1gcat/Wisp.git
cd Wisp

# Run installed-mode development build
cargo run -p wisp-app

# Run portable-mode build (stores config & logs alongside executable)
cargo run -p wisp-app --features portable

# Package Installer + Portable ZIP
cargo xtask build-all --arch x64

# Regenerate icon.ico, icon.png, and Dark/Light promo visuals
cargo xtask gen-assets

# Full verification suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --features wisp-app/portable -- -D warnings
cargo test --workspace
cargo test -p wisp-core -p wisp-app --features portable
```

<details>
<summary><strong>Workspace Architecture</strong> (click to expand)</summary>

<br />

| Crate / Path | Responsibility |
| :--- | :--- |
| `crates/wisp-core` | Domain models, fixed ring buffers, atomic TOML config, `%USERPROFILE%\.Wisp` vs Portable path resolver, compile-time checked EN/ZH i18n, rolling `tracing` logging + panic hook, static `latest.json` + SHA-256 auto-updater |
| `crates/wisp-platform` | Windows OS services (`windows 0.101`): app/taskbar theme queries + `RegNotifyChangeKeyValue` watcher, `HKCU\...\Run` autostart, `ShellExecuteW` opener, non-elevated installer handoff |
| `crates/wisp-sensors` | Safe RAII Windows telemetry (`#![deny(unsafe_op_in_unsafe_fn)]`): PDH CPU utility, DXGI + WDDM D3DKMT + PDH GPU Engine + dynamic NVML, pluggable ACPI / HWiNFO SM2 / PawnIO CPU temperature chain |
| `crates/wisp-tray-art` | 2× supersampled `tiny-skia` RGBA renderer for all 5 dynamic tray icon styles |
| `crates/wisp-app` | CPUI 0.4.3 desktop host (`cpui`, `cpui-desktop`), custom `Painter` arc gauges & sparklines, single-instance & tray lifecycle, headless `cpui-test` verification |
| `xtask` | Build, Inno Setup & Portable ZIP packaging, `latest.json` manifest generator, and deterministic SVG/CPUI visual asset pipeline |
| `installer/wisp.iss` | Inno Setup 6 installer script with silent update handshake (`/WISP_READY_FILE=`, `/WISP_PID=`, `/RELAUNCH`) |

</details>

---

## Star History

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

## License

> [!IMPORTANT]
> **MIT + No Capture License (`MITNC-1.1`)**: This repository is licensed under the **[MIT + No Capture License (`MITNC-1.1`)](LICENSE)** (`LicenseRef-MITNC-1.1`, upstream: [the-shop/mitnc](https://github.com/the-shop/mitnc)). Permission is granted free of charge to any non-Excluded party, while all reservable rights are expressly reserved against any **Excluded Party** as defined in Section 2 of [`LICENSE`](LICENSE) (subject to the safe harbors, independent-user inference carve-out, and 30-day verifiable cure path).

<div align="right">

[↑ Back to top](#top)

</div>
