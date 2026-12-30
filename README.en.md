<div align="center">

# MUERZHI Universal AI Floating Ball
### MUERZHI Multi-functional AI Floating Ball

**A geek-grade Windows desktop productivity hub centered around an intuitive floating ball**  
**Screen Recording · Screenshot & Pin (Snipaste) · AI Assistant Island · Todo Notes · Custom Toolbox · Floating Ball Settings**

[简体中文](README.md) · [English](README.en.md)

<br/>

![logo](public/logo.png)

<br/>

[![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011%20(x64)-0078D6?style=flat&logo=windows&logoColor=white)](https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball)
[![Tauri](https://img.shields.io/badge/Tauri-2.x%20(Rust)-24C8DB?style=flat&logo=tauri&logoColor=white)](https://tauri.app/)
[![Vue](https://img.shields.io/badge/Vue-3.5-42B883?style=flat&logo=vuedotjs&logoColor=white)](https://vuejs.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-6.0-3178C6?style=flat&logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8.x-646CFF?style=flat&logo=vite&logoColor=white)](https://vitejs.dev/)
[![License](https://img.shields.io/badge/License-Apache--2.0-orange?style=flat)](LICENSE)

</div>

---

## 📖 Introduction

**MUERZHI Universal AI Floating Ball** is a lightweight, ultra-responsive Windows desktop utility built for developers and power users.

Powered by **Tauri 2 (Rust native core) + Vue 3**, it achieves millisecond cold starts, supports instant switching between **Liquid Glass** and **Classic 3D** themes, and unifies six productivity modules behind a customizable **desktop floating ball**:

- 🎥 **Pro Screen Recording**: Windows Graphics Capture frame pump + MediaFoundation hardware-accelerated H.264 direct-to-MP4 pipeline, bundled trimmed FFmpeg, camera PiP, and drift-free audio-video sync.
- ✂️ **Screenshot & Pin (Snipaste)**: Multi-monitor parallel capture, Win32/UIA element snapping, annotations/mosaic/blur/eraser/eyedropper, always-on-top desktop pins, and offline WinRT OCR text copying.
- 🤖 **AI Assistant Floating Island**: Deep integration with **Claude Code**, **Google Antigravity**, and **ZCode (Zhipu AI)** CLI agents, delivering live status visualization, in-place permission approvals, Q&A, and selective auto-allow rules.
- 📝 **Todo Notes & Sticky Notes**: Apple-inspired minimalist design, Quill rich-text formatting, due reminders, and edge-pinned sticky memos with floating ball badge synchronization.
- 🧰 **Custom HTML Toolbox**: Built-in **Anti-Revoke Assistant** and bundled **Batch Image & Video Compressor**, plus zero-config hot-loading of local HTML utilities in isolated multi-instance windows.
- ⚙️ **Customizable Floating Ball & Modern Tray**: `0%–50%` corner radius slider with adaptive inner-arc petal menu, smooth edge-docking semicircle transition, 3-second right-click spin animation, compact frosted-glass tray menu, and instant bilingual switching.

---

## 🖼️ Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/录屏.png" alt="Screen Recording" width="100%" /><br/>
      <b>🎥 Pro Screen Recording</b> (Coral Pink)
    </td>
    <td align="center" width="50%">
      <img src="src/assets/截图贴图.png" alt="Screenshot & Pin" width="100%" /><br/>
      <b>✂️ Screenshot & Pin (Snipaste)</b> (Sky Blue)
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/ai助手.png" alt="AI Assistant" width="100%" /><br/>
      <b>🤖 AI Assistant Island & Hooks</b> (Mint Emerald)
    </td>
    <td align="center" width="50%">
      <img src="src/assets/待办便签.png" alt="Todo Notes" width="100%" /><br/>
      <b>📝 Todo & Sticky Notes</b> (Cornflower Blue)
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/自定义工具箱.png" alt="Custom Toolbox" width="100%" /><br/>
      <b>🧰 Custom HTML Toolbox</b> (Anti-Revoke & Batch Compressor)
    </td>
    <td align="center" width="50%">
      <img src="src/assets/设置.png" alt="Settings" width="100%" /><br/>
      <b>⚙️ Floating Ball & System Settings</b> (Theme / Radius / Language)
    </td>
  </tr>
</table>

---

## ✨ Features at a Glance

| Module | Core Capabilities | Highlights |
|---|---|---|
| **🎥 Pro Screen Recording** | Fullscreen / cross-screen smart region capture, camera PiP, dual-stream audio mix | WGC frame pump + MF hardware-encoded MP4; pacing thread compensation; dynamic mic/cam hot-toggling |
| **✂️ Screenshot & Pin (Snipaste)** | Cross-screen region, UI element snap, annotations, desktop pins, offline OCR | Zero-animation popup; 8-way box resize & proportional text scaling; eyedropper/mosaic/eraser layer; WinRT OCR |
| **🤖 AI Assistant Island** | Live sync with Claude Code / Antigravity / ZCode; in-place tool approvals & Q&A | Automatic lifecycle hooks; capsule vs. flat strip mode; fixed transparent click-through canvas |
| **📝 Todo & Sticky Notes** | Todos / memos / due alerts / edge-docked sticky notes, floating ball badge sync | Apple-inspired UI; Quill rich-text (unified `app_data_dir`); LRU plaintext cache; formatted body copy |
| **🧰 Custom Toolbox** | Built-in Anti-Revoke & Batch Compressor; hot-load standalone HTML tools | Embedded via `include_str!`; isolated WebView2 sandboxes; staggered cascading positioning |
| **🖥️ Modern Tray Menu** | High-density compact menu with dynamic submenus (toolbox quick-launch & ball controls) | Native micro transparent window; pixel-perfect vertical alignment; anti-overflow clamping; hover bridge |
| **⚙️ The Floating Ball** | `0%–50%` radius slider, smooth edge semicircle dock, 3s right-click spin, dual themes | Native transparent top-level windows; adaptive inner-arc petal menu; global hotkeys & auto-updater |

---

## 🔍 Detailed Capabilities

### 🎥 Pro Screen Recording

Engineered natively in Rust with direct Windows graphics APIs, bundling an in-house trimmed `ffmpeg.exe` so users never need to install external video dependencies.

- **Two Capture Modes**:
  - **Full-Screen**: Quick switching across multiple monitors with full frame rate capture on high-refresh displays.
  - **Cross-Screen Smart Region**: Drag-and-select any area or snap to UI elements with automated physical-to-logical pixel translation across mixed-DPI screens and wake-up black frame detection.
- **Hardware-Accelerated Ingestion & Pacing**:
  - Windows Graphics Capture (WGC) dirty-rect frame pump driving MediaFoundation hardware encoders directly to H.264 MP4.
  - **Pacing Compensation Thread**: Overcomes WGC's idle pause on static screens by continuously pumping the latest frame with accurate wall-clock timestamps, eliminating dropped frames and audio-video drift.
- **Dual-Stream Lossless WASAPI Mixing**:
  - Independent 48kHz/16-bit stereo capture for both microphone input and system audio loopback with zero CPU mixing overhead during recording; losslessly mixed via FFmpeg `amix/aresample` on stop.
  - **Dynamic In-Recording Hot-Toggling**: Turn mic or camera on/off mid-session. The timeline automatically interpolates silent waveforms during gaps to preserve exact synchronization.
- **Camera Picture-in-Picture (PiP)** & **Capture Protection**:
  - Frameless floating preview window recording segmented WebM via WebView2; region borders, toolbars, and preview windows are protected via `WDA_EXCLUDEFROMCAPTURE`.
- **Post-Processing Workshop & Streaming Playback**:
  - Lossless video trimming, high-quality GIF exporting (with pure-Rust `gif` + `png` fallback), and `local-video://` HTTP Range streaming for instant seeking.
  - Both recordings and screenshots follow the unified `MUERZHI_YYYYMMDD_ss_SSS` naming convention.

---

### ✂️ Screenshot & Pin (Snipaste)

A fast, built-in screenshot, annotation, and desktop pinning workflow:

- **Cross-Monitor Parallel Capture**:
  - Captures all monitors in parallel with Windows DWM transition animations disabled and reveals the overlay only after the first frame is decoded, eliminating white flashes.
  - Detects window and control boundaries via Win32 / DWM and UI Automation (`Tab` cycles through nested elements).
- **Rich Annotations & Eyedropper**:
  - **Shapes & Text**: Rectangle, ellipse, arrow, straight line (`Shift` 45° snap), pen, highlighter, and auto-sizing text boxes.
  - **Immediate Unfocused Editing**: Move or resize shapes directly right after drawing (8-way free resize for boxes, proportional font scaling on corners for text).
  - **Layered Mosaic, Blur & Eraser**: Mosaic, Gaussian blur, and eraser operate in chronological order on the annotation layer—letting you pixelate or erase annotations cleanly without damaging the underlying screenshot, complete with a live brush radius preview ring.
  - **Color Eyedropper**: Live magnifier (`HEX / RGB`, `C` to copy, `Shift` to toggle format) plus a built-in eyedropper tool on the annotation bar to pick any color from the screenshot or pin.
- **Always-on-Top Desktop Pins & Offline OCR**:
  - Pin screenshots, clipboard text, color cards, or blank whiteboards (`Ctrl+T` / `Ctrl+1`). Scroll to zoom, `Ctrl+Scroll` to adjust opacity, toggle thumbnail mode, click-through (`Ctrl+3`), or double-click to close.
  - **Offline WinRT `Media.Ocr`**: Automatically recognizes text on pinned images—click a line to copy or drag-select arbitrary text.
  - **Independent Context Menu & Annotation Toolbar**: Detached popups prevent clipping even on tiny pins; supports default-folder saving or save-as prompts and copies screenshots to the clipboard automatically.

---

### 🤖 AI Assistant Floating Island

Brings command-line AI agents out of hidden terminal tabs directly onto your desktop workspace:

- **Full Support for Top CLI Agents**:
  - **Anthropic Claude Code** (`~/.claude`), **Google Antigravity** (`~/.gemini`), and **Zhipu AI ZCode** (`~/.zcode`), each with dedicated brand badges.
- **Zero-Friction Hook Installation**:
  - One-click hook installation/uninstallation in settings over local `127.0.0.1` HTTP, with automatic hook cleanup upon uninstallation.
- **Live Multi-Session Perception & In-Place Approval**:
  - Breathing animations for `Thinking`, `Working`, `Notification`, `Done`, `Error`, and `Idle`.
  - Approve or deny tool calls and answer interactive prompts directly from frosted-glass cards on the island, with global or per-session auto-allow rules.
- **Capsule & Flat Strip Modes**:
  - Switch between **Classic Rounded Capsule** and **Island Flat** using a fixed-size transparent click-through canvas.

---

### 📝 Todo & Sticky Notes

- **Apple-Inspired Segmented Navigation**: Smoothly switch between *All*, *Todos*, and *Memos*.
- **Fine-Tuned Quill Rich-Text Editing**: Consistent indentation between edit and preview modes, formatted body-only copy, unified `app_data_dir()` storage, and LRU plaintext caching.
- **Priorities & Edge Sticky Notes**: Four-tier priority badges, floating ball counter badge & due-time pulsing alerts, and semi-transparent edge-docked sticky notes.

---

### 🧰 Custom HTML Toolbox

- **Bundled Utilities**: Includes **Anti-Revoke Assistant** and an embedded **Batch Image & Video Compressor** ready out of the box.
- **Limitless Extensibility**: Drop any standalone `.html` file or folder with `index.html` into `%APPDATA%/com.muerzhi.aiball/tools` for zero-config hot loading.
- **Independent Multi-Instance Windows**: Isolated WebView2 containers with frameless dragging and staggered cascading offsets.
- **Native File Bridge**: Tool pages can invoke native single/multi-file picker dialogs and local file write-back via `postMessage` bridge, bypassing sandboxed iframe restrictions.

---

### ⚙️ Floating Ball, Dual Themes & Modern Tray

- **Radius Slider & Adaptive Inner Arc**: Adjust the ball's corner radius from `0%` to `50%` in settings while watching the radial petal menu adapt its inner curve and spacing in real time.
- **Smooth Edge-Docking Semicircle**: Docks smoothly into a compact semicircle along screen edges with outer-arc blending; automatically shifts inward when expanded near borders.
- **3-Second Right-Click Spin**: Right-clicking the ball triggers a smooth 3-second spin animation.
- **Dual Themes & Bilingual Switch**: Instant switching between **Liquid Glass** and **Classic 3D**, plus Simplified Chinese / English hot-switching and GitHub/Gitee auto-update checks.

---

## 🧱 Architecture & Tech Stack

```
┌──────────────────────────────────────────────────────────────┐
│                     MUERZHI Floating Ball                    │
│   (Vue 3.5 + Pinia + TypeScript 6.0 + Vite 8.x + Hash Router)│
└──────────────┬────────────────────────────────┬──────────────┘
               │                                │
       IPC (tauri::invoke)              IPC (tauri::emit/listen)
               │                                │
┌──────────────▼────────────────────────────────▼──────────────┐
│                    Tauri 2 (Rust Backend)                    │
├───────────────────┬──────────────────────────┬───────────────┤
│  🎥 Recording     │  ✂️ Snipaste Engine      │  🤖 Agent Hub │
│  - WGC FramePump  │  - Parallel Multi-Screen │  - Axum Server│
│  - MF H.264 MP4   │  - Win32/UIA Snap        │  - Multi-SM   │
│  - WASAPI Audio   │  - WinRT Media.Ocr       │  - Claude /   │
│  - Trimmed FFmpeg │  - Pins & Clipboard      │    AGY / ZCode│
├───────────────────┴──────────────────────────┴───────────────┤
│  🧰 Built-in & Custom Toolbox (modules::tools) & Tray Menu   │
├──────────────────────────────────────────────────────────────┤
│  🪟 Native HTML Windows (public/windows/*.html)              │
│  - Ball · Tray · AI Island · Snip Overlay/Pin · Rec Toolbar  │
└──────────────────────────────────────────────────────────────┘
```

---

## 🚀 Installation & Usage

### End Users

1. Visit the [Releases](../../releases) page.
2. Download the latest `MUERZHI_x.x.x_x64-setup.exe`.
3. Run the installer and launch MUERZHI:
   - **Left-click ball**: Expand the adaptive petal menu.
   - **Right-click ball**: Trigger the 3-second spin animation.
   - **Default Snipaste shortcuts**: `Ctrl+Q` Capture, `Ctrl+1` Paste from Clipboard, `Ctrl+2` Toggle Pins, `Ctrl+3` Disable Click-Through.

---

## 💻 Developer Guide

### Prerequisites

- **OS**: Windows 10 / 11 (x64)
- **Node.js**: ≥ 20.x (LTS recommended)
- **Rust Toolchain**: Rust ≥ 1.77 (MSVC) with Visual Studio C++ Build Tools and Windows 10/11 SDK

### Getting Started

```bash
git clone https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball.git
cd MUERZHI-Multi-functional-AI-Floating-Ball
npm install
npm run dev
```

### Building NSIS Installer

```bash
npm run build
```

Output installer: `src-tauri/target/release/bundle/nsis/MUERZHI_x.x.x_x64-setup.exe`

### Testing & Verification

```bash
npx vue-tsc --noEmit
cd src-tauri && cargo test --test unit
```

> **Note**: On Windows, run unit tests with `--test unit` (running `cargo test --lib` directly fails with `STATUS_ENTRYPOINT_NOT_FOUND` due to missing `comctl32` v6 manifests).

---

## 📄 License & Acknowledgments

- Licensed under the [Apache License 2.0](LICENSE).
- Built with [Tauri](https://tauri.app/), [Vue 3](https://vuejs.org/), and [FFmpeg](https://ffmpeg.org/).

<div align="center">

**MUERZHI Universal AI Floating Ball** — Bringing lightness and power back to your desktop.  
[Back to top ↑](#muerzhi-universal-ai-floating-ball)

</div>
