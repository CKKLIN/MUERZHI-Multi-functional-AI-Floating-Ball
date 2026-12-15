# Snipaste 技术架构与底层实现分析文档（实现文件）

> 本文档深入剖析 **Snipaste** 在 Windows 平台下的核心技术栈、系统 API 调用机制、图形渲染管线与交互控制原理，并结合本仓库（**MUERZHI / Tauri 2 + Rust + WebView2**）给出可落地的工程映射参考。

---

## 1. 整体技术架构

Snipaste 采用 **「C++ + Qt 跨平台框架 + 深度原生操作系统 API」** 的混合架构：

```
┌───────────────────────────────────────────────────────────┐
│                    UI 与交互控制层 (Qt)                     │
│  QWindow/QWidget 无边框窗体 · QPainter 矢量/图像渲染 · 事件循环 │
├───────────────────────────────────────────────────────────┤
│                    核心业务引擎 (C++)                       │
│  截图状态机 · 标注图元栈 · 剪贴板解析 · 贴图管理器 · CLI/配置   │
├───────────────────────────────────────────────────────────┤
│              OS 原生能力抽象层 (Windows APIs)               │
│  GDI / DXGI 采帧 · DWM 边界 · UI Automation · Z-Order/穿透 │
└───────────────────────────────────────────────────────────┘
```

- **为什么用 Qt**：提供轻量级的无边框透明窗口抽象、高效率事件循环、跨屏幕字体/富文本排版、硬件加速 `QPainter` 渲染以及内置图像/GIF 解码器。
- **为什么深度依赖 Win32 API**：跨平台框架无法直接解决 Windows 异构 DPI 坐标映射、DWM 隐形阴影裁剪、现代应用 UI 控件树探测、`WS_EX_TRANSPARENT` 鼠标穿透和全局低级钩子等问题，必须下沉到原生 API。

---

## 2. 屏幕捕获与“画面冻结”实现

### 2.1 虚拟桌面坐标获取
触发 `F1` 截图时，程序首先需要覆盖所有显示器的完整区域（虚拟屏幕，Virtual Screen）：
- 调用 `GetSystemMetrics(SM_XVIRTUALSCREEN)`、`SM_YVIRTUALSCREEN`、`SM_CXVIRTUALSCREEN`、`SM_CYVIRTUALSCREEN` 获取所有显示器拼接后的边界矩形（主屏左上角为 `(0,0)`，副屏在左侧或上方时坐标可为负值）。
- 同时枚举所有显示器（`EnumDisplayMonitors` + `GetMonitorInfoW`）记录每块屏幕的物理边界与独立缩放比。

### 2.2 屏幕图像抓取（GDI BitBlt vs DXGI）
- **GDI 路径**：通过 `GetDC(NULL)` 获取桌面 DC，创建兼容位图 `CreateCompatibleBitmap`，执行 `BitBlt(..., SRCCOPY | CAPTUREBLT)` 将显存画面拷贝到内存位图，再通过 `GetDIBits` 提取 BGRA 像素数据。
  - *优点*：同步返回当前屏幕可见帧，在静态桌面下无等帧延迟。
  - *注意*：32bpp 位图 Alpha 通道通常为 `0`，构造图像时必须强制将 Alpha 置 `255` 或按 RGB24 处理，否则显示为全透明。
- **DXGI Desktop Duplication 路径**：在支持硬件加速的高刷场景下作为补充通道，但需要注意静置桌面首帧未更新或超时时的降级回退。

### 2.3 画面冻结机制
为防止截屏遮罩窗弹出时自身或底下的动态视频干扰选区：
1. 在创建任何截图 UI 窗口**之前**，先完成整张虚拟桌面底图的抓取。
2. 创建一个覆盖虚拟屏幕的**无边框置顶全屏窗口**（`WS_EX_TOPMOST | WS_EX_TOOLWINDOW`，避免出现在任务栏和 Alt+Tab）。
3. 将抓取到的静态底图直接绘制为该窗口的背景，再叠加半透明暗色遮罩（未选中区域），从而实现「屏幕冻结」的视觉效果。

### 2.4 多屏异构 DPI（Per-Monitor DPI Awareness）
- 进程清单（Manifest）或启动时调用 `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`。
- 内部选区计算、底图存储、输出裁剪全部统一在**物理像素坐标系**下进行；仅在绘制 UI 控件（工具条、文字输入框）时按当前所在显示器的 `GetDpiForMonitor` 缩放比换算逻辑像素，杜绝 4K + 1080P 混用时的模糊或选区偏移。

---

## 3. 智能窗口与 UI 元素检测实现

截图移动鼠标时自动吸附窗口和内部按钮，依赖两套机制协同工作：

### 3.1 窗口级探测（Win32 + DWM）
1. 获取光标物理坐标 `GetCursorPos(&pt)`。
2. 调用 `WindowFromPoint(pt)` / `ChildWindowFromPointEx` 获取光标下的目标窗口句柄 `HWND`。
3. **过滤清单**：跳过截图遮罩窗自身（可通过 `WS_EX_TRANSPARENT` 或遍历窗口 Z-Order `EnumWindows` 排除本进程 `PID` 的窗口）、桌面背景（`Progman` / `WorkerW`）及隐藏/不可见窗口（`IsWindowVisible`、Cloaked 检查 `DWMWA_CLOAKED`）。
4. **精确可见边界**：Windows 10/11 的 `GetWindowRect` 包含不可见的透明拖拽阴影（通常四周多出 7px），必须改用：
   ```cpp
   RECT rect;
   DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &rect, sizeof(rect));
   ```
   从而消除阴影误差，实现像素级贴合。

### 3.2 控件级探测（Microsoft UI Automation）
对于现代应用（WPF、UWP、Electron、Qt、浏览器内控件）内部没有独立 `HWND` 的按钮、文本框：
1. 初始化 COM 与 `IUIAutomation` 接口（`CoCreateInstance(CLSID_CUIAutomation, ...)`）。
2. 调用 `IUIAutomation::ElementFromPoint(pt, &pElement)` 获取光标下最深层的 UI 元素。
3. 读取 `pElement->get_CurrentBoundingRectangle(&rect)` 获取该控件在屏幕上的精确物理矩形。
4. **层级切换（`Tab` 键）**：使用 `IUIAutomationTreeWalker`（`ControlViewWalker`）向上获取父节点（`GetParentElement`）或向下遍历子节点，维护当前悬停点的候选矩形栈，用户按 `Tab` 时在栈内循环切换高亮框。
5. **性能优化**：UIA 跨进程 COM 调用较耗时（数毫秒到数十毫秒），通常在鼠标移动时做节流/防抖（或后台线程异步探测 + 截图进入瞬间预热/按 `HWND` 缓存控件树），防止界面卡顿。

---

## 4. 贴图窗口（Floating Pin Window）实现

### 4.1 独立无边框置顶窗与 Z-Order
- 每张贴图是一个独立的无边框顶层窗口（Qt `Qt::FramelessWindowHint | Qt::WindowStaysOnTopHint | Qt::Tool`）。
- 底层通过 `SetWindowPos(hwnd, HWND_TOPMOST, ...)` 维持置顶层级；多张贴图之间通过内部管理器维护 Z-Order 列表，点击某张贴图时将其 `SetWindowPos` 置于 `HWND_TOPMOST` 队列顶端。

### 4.2 多源内容统一管线
按下 `F3` 时读取系统剪贴板（`OpenClipboard` / `QMimeData`），按优先级分发解析为统一的渲染对象：
- **位图 / 文件路径**：解码为 `QPixmap` / `QImage`；若为 `.gif`，使用 `QMovie` 按帧定时器驱动重绘，并支持暂停/单帧步进（`1`/`2`）和调整帧间隔倍率（`+`/`-`）。
- **颜色文本**：正则匹配 `#RRGGBB`、`rgb(...)` 等格式，生成指定尺寸的纯色块 + 居中反色文本标签。
- **纯文本 / HTML**：利用富文本排版引擎（如 `QTextDocument`）在内存离屏绘制为带透明背景或卡片底色的位图/矢量缓存，确保缩放、旋转、调节透明度时与普通图片行为完全一致。

### 4.3 几何变换与阴影渲染
- **变换矩阵**：缩放、旋转（90° 步进或任意角度）、水平/垂直镜像均通过维护窗口级变换状态，在 `paintEvent` 中使用 `QPainter::setTransform` 配合双线性/平滑插值渲染（`SmoothPixmapTransform`），不破坏原始图像数据。
- **缩略图模式**：保留原始图像引用与还原尺寸，仅切换窗口目标尺寸为固定小框并按居中/等比裁剪绘制。
- **外阴影与圆角**：窗口实际尺寸比图像尺寸四周多留出 `padding`（透明区域），通过 `WS_EX_LAYERED` + `UpdateLayeredWindow`（或 Qt `WA_TranslucentBackground`）在透明边距内绘制高斯模糊投影，视觉上自然悬浮于桌面。

---

## 5. 鼠标穿透与穿透态恢复

### 5.1 穿透原理（Win32 扩展样式）
开启鼠标穿透时，修改贴图窗口的扩展样式：
```cpp
LONG_PTR exStyle = GetWindowLongPtr(hwnd, GWL_EXSTYLE);
// 开启穿透：加入 WS_EX_LAYERED 与 WS_EX_TRANSPARENT
SetWindowLongPtr(hwnd, GWL_EXSTYLE, exStyle | WS_EX_LAYERED | WS_EX_TRANSPARENT);
```
- `WS_EX_TRANSPARENT` 使 Windows 窗口管理器在执行 `WM_NCHITTEST`（命中测试）时直接跳过该窗口，所有鼠标点击、移动、滚轮消息均穿透至 Z-Order 下方的目标窗口。
- 透明度调节可同步通过 `SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA)` 或窗口整体 Opacity 实现。

### 5.2 穿透态的反向解除
由于窗口已无法接收任何鼠标事件，解除穿透必须依赖窗口外的输入通道：
- **全局热键（`RegisterHotKey`）**：注册全局切换快捷键，触发时遍历处于穿透态的贴图（或光标所在矩形命中的贴图），移除 `WS_EX_TRANSPARENT` 样式恢复交互。
- **系统托盘菜单**：通过托盘菜单项一键关闭所有贴图的穿透状态。

---

## 6. 标注引擎与图形处理实现

### 6.1 三层分层画布模型
1. **底层（Base Image）**：原始截图或贴图图像（只读）。
2. **像素涂抹层（Pixel Effect Layer）**：专门承载马赛克、高斯模糊与橡皮擦结果。
   - **马赛克实现**：将底层图像按块大小 $N \times N$ 降采样（取块内左上角像素或均值）生成马赛克底图，用户涂抹时通过路径掩码（Mask）将马赛克底图混合显示。
   - **高斯模糊实现**：对底层图像（或涂抹包围盒区域）预计算一次二维分离高斯卷积（Horizontal + Vertical Pass），涂抹时同样按画笔路径 Alpha 混合，保证拖动涂抹时 60fps 流畅度。
   - **橡皮擦**：在路径掩码或独立涂抹层上执行 `CompositionMode_Clear` 擦除。
3. **矢量图元层（Vector Shape Layer）**：矩形、椭圆、箭头、直线、铅笔、马克笔、文字均抽象为继承自 `ShapeItem` 的矢量对象，存储几何控制点、线宽、颜色与旋转角。
   - 支持命中测试（Hit-Test），点击已绘制图形可显示控制句柄，支持拖拽位移、缩放与文本重新编辑。

### 6.2 撤销 / 重做（Undo / Redo）
- 采用 **Command 模式**维护操作栈（`AddShapeCommand`、`ModifyShapeCommand`、`DeleteShapeCommand`、`BrushStrokeCommand`）。
- 每次绘制或修改压入 Undo 栈并清空 Redo 栈；`Ctrl+Z` 弹出并调用 `undo()`，`Ctrl+Y` 调用 `redo()`。

---

## 7. 放大镜、历史回放与 CLI 机制

### 7.1 放大镜与取色
- 截取光标周围小块区域（如 $15 \times 15$ 物理像素），使用 **最近邻插值（Nearest Neighbor）** 放大显示（禁止双线性平滑，否则无法看清单个像素边界），中心绘制 1 像素宽的十字准星框，直接读取中心点 `(R, G, B)` 值格式化输出。

### 7.2 历史记录环形缓冲
- 内存中维护定长队列（默认上限可配置），每条历史记录保存原始底图引用（或压缩缓存）、选区矩形与矢量标注对象列表，按 `,` / `.` 切换时直接重建截图状态机与选区。

### 7.3 命令行单实例转发
- 启动时创建全局命名互斥量（`CreateMutexW`）检测是否已有 Snipaste 常驻进程。
- 若已存在且带有 CLI 参数，通过本地命名管道（Named Pipe）或 `QLocalSocket` 将 `argv` 序列化发送给主进程执行，随后当前辅助进程退出（若带 `--block` 参数，则等待主进程回传完成信号后再退出）。

---

## 8. 与本项目（MUERZHI / Tauri 2 + Rust + WebView2）的参考映射

若需在本仓库现有架构中复刻或扩展 Snipaste 级截图/贴图能力，可直接复用并扩展以下现有模块：

| Snipaste 能力 | 本项目现有基建 | 扩展实现建议 |
| :--- | :--- | :--- |
| **屏幕抓图 & 多屏冻结** | `src-tauri/src/modules/recording/grab.rs`（已有 GDI `BitBlt` 与 alpha=255 修正） | 复用 `grab.rs` 抓全虚拟桌面/各屏底图，注入无边框透明全屏选区窗作为冻结底图 |
| **窗口/UI 元素检测** | `src-tauri/src/modules/windows/region.rs` | 引入 `windows` crate 的 `WindowFromPoint`、`DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` 与 `IUIAutomation` 探测，通过 Tauri Command 推送高亮矩形给选区前端 |
| **置顶悬浮贴图窗** | `floating_ball.rs` / `ai_island.rs`（无边框透明窗体管理） | 使用 `WebviewWindowBuilder` 创建多实例贴图窗，`set_always_on_top(true)` + `decorations(false)` + `transparent(true)` |
| **鼠标穿透** | `ai_island.rs`（已有 `set_ignore_cursor_events` 封装） | 直接调用 Tauri `window.set_ignore_cursor_events(true)`（底层即设置 `WS_EX_TRANSPARENT`），配合 `tauri-plugin-global-shortcut` 解除穿透 |
| **画笔/标注引擎** | 前端 Vue / Canvas（注：`annotation.html` 曾移除，可按独立标注层重建） | 在截图选区/贴图编辑前端用 HTML5 Canvas 双层渲染（矢量图元层 + 马赛克/模糊离屏 Canvas）实现非破坏性标注与 Undo/Redo |
| **系统托盘与配置** | `tray_menu.rs`、`settings.rs` | 扩展托盘菜单项（截图/贴图/分组切换/穿透恢复）及持久化 JSON 配置 |
