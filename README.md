<div align="center">

# MUERZHI 万能 AI 悬浮球
### MUERZHI Multi-functional AI Floating Ball

**以悬浮球为统一入口的 Windows 桌面极客级生产力工具**  
**屏幕录制 · 截图贴图 (Snipaste) · AI 助手悬浮岛 · 待办便签 · 自定义工具箱 · 悬浮球设置**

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

## 📖 项目简介

**MUERZHI 万能 AI 悬浮球** 是一款专为 Windows 打造的轻量高效常驻桌面工具。

它打破传统桌面小工具分散、笨重、高内存占用的弊端，采用 **Tauri 2 (Rust 原生内核) + Vue 3** 架构，冷启动毫秒级响应，支持**液态磨砂玻璃 (Liquid Glass)** 与 **经典 3D 斜切** 双主题即时切换。通过一个支持自定义圆角与贴边半圆吸附的**桌面悬浮球**，统一调度六大核心生产力模块：

- 🎥 **高清屏幕录制**：底层 Windows Graphics Capture 帧泵 + MediaFoundation 硬件编码直出 MP4，内置裁剪版 FFmpeg，支持摄像头画中画与音画无损对齐。
- ✂️ **截图贴图 (Snipaste)**：跨全虚拟桌面并行抓屏、Win32/UIA 智能元素吸附、自由标注/打码/取色/橡皮擦、桌面置顶贴图与离线 WinRT OCR 悬停取字。
- 🤖 **AI 助手悬浮岛**：深度打通 **Claude Code**、**Google Antigravity** 与 **ZCode (智谱 AI)** 三大 CLI 智能体，状态感知、就地权限审批、问题答复与选择性自动放行。
- 📝 **待办便签与贴屏备忘**：Apple 极简质感设计，Quill 富文本混排，到期强提醒与屏幕边缘吸附贴屏便签。
- 🧰 **自定义 HTML 工具箱**：内置常驻**防撤回助手**与**图片与视频批量压缩工具**，同时支持零配置热加载本地 HTML 小工具，多窗口独立并发运行。
- ⚙️ **个性化悬浮球与现代托盘**：支持 `0%–50%` 悬浮球圆角调节与自适应内弧菜单、贴边半圆平滑外圆过渡、右击 3 秒纯旋转交互、高密度毛玻璃托盘菜单与中英双语热切换。

---

## 🖼️ 界面预览

<table>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/录屏.png" alt="屏幕录制" width="100%" /><br/>
      <b>🎥 高清屏幕录制</b>（珊瑚粉主题）
    </td>
    <td align="center" width="50%">
      <img src="src/assets/截图贴图.png" alt="截图贴图" width="100%" /><br/>
      <b>✂️ 截图贴图 (Snipaste)</b>（清透天蓝主题）
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/ai助手.png" alt="AI 助手" width="100%" /><br/>
      <b>🤖 AI 助手悬浮岛与集成</b>（薄荷翡翠主题）
    </td>
    <td align="center" width="50%">
      <img src="src/assets/待办便签.png" alt="待办便签" width="100%" /><br/>
      <b>📝 待办便签与贴屏备忘</b>（矢车菊蓝主题）
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="src/assets/自定义工具箱.png" alt="自定义工具箱" width="100%" /><br/>
      <b>🧰 自定义 HTML 工具箱</b>（内置防撤回 / 批量压缩）
    </td>
    <td align="center" width="50%">
      <img src="src/assets/设置.png" alt="设置" width="100%" /><br/>
      <b>⚙️ 悬浮球外观与系统设置</b>（双主题 / 圆角 / 语言）
    </td>
  </tr>
</table>

---

## ✨ 核心功能总览

| 模块 | 核心能力 | 技术亮点 |
|---|---|---|
| **🎥 专业屏幕录制** | 全屏 / 跨屏智能区域录制，摄像头画中画，麦克风/系统声混录 | WGC 底层采集 + MF 硬件直编 MP4；定速补帧机制；录制中麦克风/摄像头动态开关 |
| **✂️ 截图贴图 (Snipaste)** | 跨屏选区、智能元素吸附、丰富标注、桌面多开贴图、离线 OCR 取字 | 跨屏零动画弹出；8 向自由拉伸与文字等比缩放；取色器/打码/橡皮擦同层合成；WinRT OCR |
| **🤖 AI 助手悬浮岛** | 实时感知 Claude Code / Antigravity / ZCode；权限就地审批与问题答复 | 原生 Lifecycle Hooks 自动接线；胶囊态/横条态切换；固定透明穿透画布 |
| **📝 待办与贴屏便签** | 待办 / 自由备忘 / 到期提醒 / 钉在边缘贴屏常驻，悬浮球角标感知 | Apple 极简风格；Quill 图文富文本（统一 `app_data_dir`）；LRU 纯文本缓存；一键复制排版正文 |
| **🧰 自定义工具箱** | 内置防撤回助手 & 音视频批处理；自由热加载单文件/目录 HTML 工具 | `include_str!` 内嵌打包；独立 WebView2 沙箱；层叠偏移防遮挡 |
| **🖥️ 现代托盘菜单** | 高密度紧凑排版，动态二级菜单（工具箱直达与小工具快启、悬浮球控制） | 原生微型透明窗口；平齐垂直对齐；动态边界防溢出；无缝鼠标搭桥 |
| **⚙️ 悬浮球本体** | `0%–50%` 圆角滑块、贴边半圆外圆过渡、右击 3 秒旋转、双主题热切换 | 原生异形透明置顶窗；自适应内弧花瓣菜单；近边展开自动内移；全局快捷键与自动更新 |

---

## 🔍 深度功能特性

### 🎥 专业屏幕录制 (Screen Recording)

采用 Rust 原生实现的高性能视频捕获管线，安装包内置精简剪裁版 `ffmpeg.exe`，无需用户配置任何额外运行环境。

- **两种捕获场景**：
  - **全屏录制**：支持多显示器快速切换，高分辨率高刷屏满帧捕捉。
  - **跨屏智能选区**：拖拽任意矩形框选或智能吸附窗口/界面元素，自动进行物理像素与逻辑像素高 DPI 精准换算，支持副屏唤醒抗黑帧探测。
- **硬核底层采集与补帧**：
  - 基于 Windows Graphics Capture (WGC) 脏区捕获，直接送入 MediaFoundation 硬件编码器直出 H.264 MP4。
  - **独创定速补帧（Pacing）机制**：针对静止桌面 WGC 停止投帧的特性，独立 Pacing 线程以恒定时间戳推帧，彻底解决静止画面丢帧及音画时间轴漂移。
- **WASAPI 双路无损混音**：
  - 麦克风输入与系统环回声（Loopback）独立采集成 48kHz/16bit 立体声，录制期零混音 CPU 消耗，停止后由 FFmpeg `amix/aresample` 无损混流。
  - **录制中动态开关/热插拔**：录制中随时开关麦克风与摄像头，底层精准记录时间轴并在静音段自动填充零分贝静音波形，成品严格音画对齐。
- **摄像头画中画 (PiP)**：
  - 独立透明悬浮窗实时预览，WebView2 底层分块自录 WebM，停止后由 FFmpeg 精准重编码 overlay 压入主画面，帧率严格钉死输出。
- **原生辅助窗防摄录**：
  - 选区边框、操作工具栏、摄像头预览窗均配置 `WDA_EXCLUDEFROMCAPTURE` 保护，用户桌面可见但绝不会被录进成片。
- **后期工坊与流式回放**：
  - 支持精准视频裁剪、高质量 GIF 导出（内置纯 Rust `gif` + `png` 帧编码回退）、自定义 `local-video://` 原生流式协议（HTTP Range 秒开拖拽）。
  - 录屏与截图成品统一按 `MUERZHI_YYYYMMDD_ss_SSS` 规范命名。

---

### ✂️ 截图贴图 (Snipaste)

复刻并深度打磨的高效截图与桌面置顶贴图工作流：

- **跨全虚拟桌面并行抓屏**：
  - 启动截图时并行抓取全部显示器画面并禁用 DWM 缩放动画，底图解码首帧就绪后零白屏无缝显示。
  - 结合 Win32 / DWM 与 UI Automation 实时探测窗口、面板与按钮边界，支持 `Tab` 轮切嵌套元素。
- **强大顺滑的标注与取色系统**：
  - **丰富图元**：矩形、椭圆、箭头、直线（`Shift` 正交吸附）、画笔、马克笔、文字（自动撑开、提交零跳动）。
  - **未失焦即时微调**：画完图形或提交文字后在未失焦前直接拖动移动或拉伸（线框支持 8 方向自由拉大拉小，文字支持 4 角点等比放大缩小字号）。
  - **同层打码与橡皮擦**：马赛克、高斯模糊与橡皮擦均按时间序合成，支持对已绘制线框/文字直接打码或用橡皮擦局部擦除且不伤底图，附带实时笔刷半径预览圈。
  - **截图取色器**：放大镜实时查看 `HEX / RGB`（`C` 复制，`Shift` 切格式），标注样式条内置滴管取色器，直接从截图或贴图吸取任意颜色进行标注。
- **桌面置顶贴图与离线 OCR**：
  - 支持将截图、剪贴板文本、色卡或新建白板置顶贴在桌面（`Ctrl+T` / `Ctrl+1`），滚轮缩放、`Ctrl+滚轮` 调透明度、支持缩略图模式、鼠标穿透（`Ctrl+3`）与双击关闭。
  - **离线 WinRT `Media.Ocr`**：贴图自动识别文字，鼠标悬停点击整行复制或自由划选局部文字复制。
  - **独立贴图右键菜单与标注工具栏**：贴图尺寸再小也不会裁剪菜单或工具栏；支持配置「保存至默认目录 / 每次选择路径」，截图完成后自动同步写入系统剪贴板。

---

### 🤖 AI 助手悬浮岛 (Agent Floating Island)

深度接入终端智能体生命周期，把原本藏在终端深处的 AI 工作状态直观呈现在桌面上：

- **深度支持三大主流 CLI 智能体**：
  - **Anthropic Claude Code** (`~/.claude`)
  - **Google Antigravity** (`~/.gemini`)
  - **智谱 AI ZCode** (`~/.zcode`)
  - 识别并展示各智能体专属 **品牌 Logo Badge** 与主题标识。
- **无感自动接线 (Lifecycle Hooks)**：
  - 设置界面一键为对应 CLI 安装/卸载专用 Hook 脚本，本地轻量 HTTP 通信（127.0.0.1 智能端口探测），零侵入、零多余配置，卸载应用时自动清理注入的 Hooks。
- **多会话状态实时感知**：
  - 悬浮岛动态光环呼吸反馈：`思考中 (Thinking)`、`工作中 (Working)`、`等待审批 (Notification)`、`任务完成 (Done)`、`报错 (Error)`、`空闲 (Idle)`。
- **权限就地审批与问题答复**：
  - 当智能体请求执行敏感命令、读写文件或向用户提问时，悬浮岛弹出半透明毛玻璃卡片，支持就地点击 **允许 / 拒绝**、回答多选/自由输入，或开启全局/会话级选择性自动放行。
- **极简外观与穿透技术**：
  - 支持**经典圆角胶囊**与**极简扁平横条（Island Flat）**双外观形态自由切换，固定透明穿透画布彻底消除窗口形变残影。

---

### 📝 待办便签与贴屏备忘 (Todo & Sticky Notes)

专为日常碎片化灵感记录与任务追踪设计的桌面随手记：

- **Apple 风格极简分段控件**：一键平滑切换「全部」、「待办 (Todo)」、「备忘 (Memo)」。
- **Quill 深度调优富文本编辑**：
  - 支持粗体、高亮、有序/无序列表、图文混排；编辑模式与查看模式排版缩进完全一致，支持仅复制格式完整正文。
  - 统一读写 `app_data_dir()`，开发态与正式安装版数据完全互通；列表级 LRU 纯文本缓存优化，流畅不卡顿。
- **多维度优先级与贴屏常驻**：
  - 紧急 / 高 / 中 / 低四阶色彩卡片，悬浮球角标与到期呼吸红光联动提醒；核心待办一键钉在屏幕边缘半透明常驻。

---

### 🧰 自定义 HTML 小工具箱 (Custom HTML Toolbox)

将内置常驻实用工具与任意 Web / HTML 小工具无缝集成为原生桌面应用：

- **开箱即用的内置工具**：
  - **防撤回助手（常驻）**：内置桌面防撤回实用助手。
  - **图片与视频批量压缩工具**：随安装包内嵌打包，支持离线批量处理图片与视频体积。
- **无限工具扩充与热加载**：
  - 支持向用户数据目录（`%APPDATA%/com.muerzhi.aiball/tools`）放入任意独立 `.html` 单文件或包含 `index.html` 的目录，零编译、零重启实时热扫描加载。
- **独立多窗口并发运行**：
  - 每个工具以独立 WebView2 窗口承载，支持多开并发、顶部安全区拖拽与智能层叠偏移排布。
- **原生文件读写桥接**：
  - 工具页可通过 `postMessage` 桥接调用系统原生单文件 / 多文件选择对话框与本地文件写回，突破沙箱 iframe 的本地文件访问限制。

---

### ⚙️ 悬浮球、双主题与现代托盘

- **圆角自定义与自适应内弧菜单**：设置中支持 `0%–50%` 滑块实时调节悬浮球圆角（从纯圆到圆角矩形），调节时自动展开悬浮球并使内弧花瓣菜单与间隔同步自适应形变。
- **贴边半圆平滑吸附**：靠近屏幕边缘时平滑动态过渡为紧凑贴边半圆（带外圆弧线顺滑衔接），贴边展开自动向内偏移确保菜单完整入屏、收起自动复位。
- **右击 3 秒旋转动效**：右击悬浮球触发 3 秒流畅旋转动效，交互轻盈。
- **双主题与双语热切换**：支持 **液态磨砂玻璃** 与 **经典 3D 斜切** 全局主题切换，以及简体中文 / English 实时热切换。
- **现代化紧凑托盘菜单**：原生微型透明窗口，高密度排版、动态二级工具箱子菜单与无缝鼠标搭桥；内置 GitHub / Gitee 双通道版本检测与启动静默更新。

---

## 🧱 架构与技术栈

```
┌──────────────────────────────────────────────────────────────┐
│                     MUERZHI Floating Ball                    │
│   (Vue 3.5 + Pinia + TypeScript 6.0 + Vite 8.x + Hash Router)│
└──────────────┬────────────────────────────────┬──────────────┘
               │                                │
       IPC (tauri::invoke)              IPC (tauri::emit/listen)
               │                                │
┌──────────────▼────────────────────────────────▼──────────────┐
│                    Tauri 2 (Rust 后端)                        │
├───────────────────┬──────────────────────────┬───────────────┤
│  🎥 录制管线       │  ✂️ 截图贴图 (Snipaste)  │  🤖 Agent 集成 │
│  - WGC FramePump  │  - 多屏并行抓屏 & DWM    │  - Axum Server│
│  - MF H.264 MP4   │  - Win32/UIA 智能吸附    │  - Multi-SM   │
│  - WASAPI Audio   │  - WinRT Media.Ocr 离线  │  - Claude /   │
│  - 内置 FFmpeg    │  - 多实例贴图 & 剪贴板   │    AGY / ZCode│
├───────────────────┴──────────────────────────┴───────────────┤
│  🧰 内置与自定义工具箱 (modules::tools) & 现代紧凑托盘菜单     │
├──────────────────────────────────────────────────────────────┤
│  🪟 原生手写 HTML 窗口体系 (public/windows/*.html)           │
│  - 悬浮球 · 托盘菜单 · AI 岛 · 截图遮罩/贴图 · 录制浮窗       │
└──────────────────────────────────────────────────────────────┘
```

| 层次 | 技术选型 | 职能说明 |
|---|---|---|
| **桌面框架** | **Tauri 2 (Rust)** | 高性能系统级调度、多窗口编排、低资源开销、零 Electron 冗余 |
| **主界面前端** | **Vue 3.5 + Pinia + TypeScript** | 模块化控制面板（录屏、截图贴图、AI 设置、待办便签、工具箱、设置） |
| **原生手写窗口** | **HTML5 + CSS3 + 纯 JS** | 无打包开销的轻量静态页（悬浮球、托盘、AI 岛、截图/贴图画布等），经 `window.__TAURI__` 与 Rust 实时通信 |
| **屏幕录制** | **Windows Graphics Capture + MF** | Direct3D 表面硬件捕获 + MediaFoundation 硬件直编 H.264 MP4 + 定速补帧 |
| **截图与 OCR** | **Win32 / UIA + WinRT `Media.Ocr`** | 全虚拟桌面并行抓屏、智能控件吸附、离线文字识别与系统剪贴板图像/文本读写 |
| **音频与媒体** | **WASAPI + 精简版 FFmpeg (~8MB)** | 麦克风与系统环回独立无损双路采集，FFmpeg 无损 Concat、Amix 混流、PiP Overlay 及 Rust GIF 回退 |
| **Agent 服务** | **Axum 异步 Web 框架** | 本地 `127.0.0.1` 端口通信，多会话状态机驱动，挂起式权限审批 |
| **构建分发** | **Vite 8 + Tauri Bundler** | 快速构建输出标准 Windows NSIS x64 安装包（含自动更新签名） |

---

## 🚀 下载与安装

### 普通用户

1. 前往本仓库的 [Releases](../../releases) 页面。
2. 下载最新版本的 `MUERZHI_x.x.x_x64-setup.exe`。
3. 双击安装（支持自定义安装路径，自动创建桌面与开始菜单快捷方式）。
4. 启动后，悬浮球将出现在桌面：
   - **左键单击**：展开自适应花瓣功能菜单。
   - **右键单击**：触发 3 秒旋转动效。
   - **默认截图快捷键**：`Ctrl+Q` 开始截图，`Ctrl+1` 剪贴板贴图，`Ctrl+2` 显隐全部贴图，`Ctrl+3` 解除鼠标穿透（可在「截图贴图」面板自由修改）。

---

## 💻 开发者指南

### 环境要求

- **操作系统**：Windows 10 / 11 (x64)
- **Node.js**：≥ 20.x （推荐使用 LTS 版本）
- **包管理器**：npm
- **Rust 工具链**：Rust ≥ 1.77（MSVC 工具链），需安装 Visual Studio C++ 生成工具以及 Windows 10/11 SDK

### 快速开始

```bash
# 1. 克隆本仓库
git clone https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball.git
cd MUERZHI-Multi-functional-AI-Floating-Ball

# 2. 安装前端依赖（已在 .npmrc 中配置 npmmirror 国内镜像）
npm install

# 3. 启动开发模式（Vite 前端 dev server + Rust 后端 cargo run 双向热重载）
npm run dev
```

> **提示**：  
> - `npm run dev:web`：仅启动 Vite 纯前端服务（方便独立调试页面与样式组件）。  
> - `npm run dev:fast`：跳过完整检查的快速开发模式。

### 打包构建 (NSIS 安装包)

```bash
# 编译前端并生成 NSIS x64 安装包
npm run build
```

打包成功后，安装包产物将输出在：  
`src-tauri/target/release/bundle/nsis/MUERZHI_x.x.x_x64-setup.exe`

> 打包过程会自动将裁剪版 `ffmpeg.exe`、Logo 图标、内置批处理压缩工具以及三大智能体 Hook 脚本封装至安装包资源中，开箱即用。

### 自动化测试与校验

```bash
# 前端类型检查
npx vue-tsc --noEmit

# Rust 模块单测（61 项全量覆盖：i18n / 设置 / 待办 / Agent 状态机 / 编码器探测 / 音频 WAV 校验等）
cd src-tauri && cargo test --test unit
```

> **注意**：Windows 平台的单元测试必须指定显式目标 `--test unit`。若直接运行 `cargo test --lib` 会因缺少 `comctl32 v6 manifest` 报 `STATUS_ENTRYPOINT_NOT_FOUND` 错误。

真机冒烟测试（需在真实 Windows 桌面环境下执行）：

```bash
cd src-tauri && cargo test --test unit -- --ignored --nocapture
```

---

## 📱 移动端配套工作台（MUERZHI 工作台）

搭配 Android 客户端 **[MUERZHI 工作台](https://github.com/CKKLIN/MUERZHI-Workbench)**（[Gitee 镜像](https://gitee.com/ckklin/MUERZHI-Workbench)），可在手机端通过公网安全连接本机桌面服务：

- **远程 AI 审批**：手机端实时接收 Claude Code / Antigravity / ZCode 的权限审批与提问弹窗，支持远程「允许 / 始终允许 / 拒绝」及回复。
- **待办双向同步**：手机端随时增删改、完成或置顶贴屏待办/备忘录，实时同步刷新桌面待办与贴屏便签。
- **手机实时投屏与反控**：免 USB 走公网/局域网将手机屏幕 H.264 硬编推流至电脑端独立毛玻璃投屏窗口（WebCodecs 硬解），支持鼠标拖拽点击、滚轮滑动、底部导航栏与文字输入反控。
- **电脑系统音频与任务通知**：支持 48kHz IMA ADPCM 低延迟音频推流至手机收听，并通过 SSE 实时推送工具箱任务通知。
- **设置窗口一键启动**：在悬浮球 **设置 → 远程工作台服务器** 中一键启停服务、打开投屏窗口、查看/复制/重置 `Bearer Token`，并内置 `cloudflared` 公网穿透托管（自动提取公网地址，支持一键安装组件）。

---

## ❓ 常见问题排查 (FAQ)

<details>
<summary><b>Q: 屏幕录制时摄像头预览窗口一直是黑屏？</b></summary>
A: 本应用摄像头预览走 WebView2 容器，首次调用系统摄像头可能需要权限。MUERZHI 内部已通过 <code>PermissionRequested</code> 底层放行摄像头与麦克风。如果仍黑屏，请确认 Windows「系统设置 → 隐私和安全性 → 摄像头」中已允许桌面应用访问摄像头设备。
</details>

<details>
<summary><b>Q: 在副屏上进行区域录制或截图，如何确保坐标与画面准确？</b></summary>
A: MUERZHI 对多显示器混合 DPI 环境的物理像素与逻辑像素做了统一换算；区域录制和截图贴图均支持跨屏框选，且针对刚唤醒的副显示器内置了 GDI 唤醒重试探测。若副屏完全处于系统息屏/关闭状态，系统底层返回黑帧属于正常硬件状态。
</details>

<details>
<summary><b>Q: 贴图上的文字如何直接复制，标注和打码怎么使用？</b></summary>
A: 图片贴图生成后会自动调用离线 Windows WinRT OCR 引擎识别文字，直接点击文字行可复制整行，拖动划选可复制局部文本；按 <code>Space</code> 或右键选择「显示工具栏」即可进入标注模式，支持画完直接拖动位置或拉伸大小（文字四角等比缩放字号）、取色器吸色，以及使用马赛克/高斯模糊和橡皮擦。
</details>

<details>
<summary><b>Q: AI 助手悬浮岛没有显示我正在运行的 Claude / Antigravity / ZCode 会话？</b></summary>

A: 请打开悬浮球的「AI助手」窗口，检查对应智能体的集成开关是否已开启（安装 Hook）。启动智能体 CLI 工具时，Hook 脚本会自动与本地 60000 端口服务握手。如果终端中刚启动会话，可稍微等待 2-3 秒或触发一次对话，状态将即时同步至悬浮岛。
</details>

---

## 📄 开源许可与致谢

- 本项目基于 [Apache License 2.0](LICENSE) 协议开源。
- 感谢 [Tauri](https://tauri.app/) 团队提供优秀的跨平台 Rust 应用框架。
- 感谢 [FFmpeg](https://ffmpeg.org/) 项目对音视频处理基础库的卓越贡献。
- 感谢开源社区所有提供灵感与反馈的开发者！

<div align="center">

**MUERZHI 万能 AI 悬浮球** —— 让桌面交互重归轻盈与强大。  
欢迎提交 [Issues](../../issues) 反馈建议或发起贡献！

[回到顶部 ↑](#muerzhi-万能-ai-悬浮球)

</div>
