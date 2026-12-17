<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { LogicalPosition, LogicalSize } from '@tauri-apps/api/dpi'
import { t } from '../stores/i18n'
import { getTheme } from '../stores/theme'

const props = withDefaults(
  defineProps<{
    title?: string
    glass?: boolean
    accent?: 'record' | 'snip' | 'ai' | 'todo' | 'tools' | 'settings'
  }>(),
  {
    title: 'MUERZHI',
    glass: undefined,
    accent: 'record',
  }
)

const isGlass = computed(() =>
  props.glass !== undefined ? props.glass : getTheme() === 'glass'
)

const isMaximized = ref(false)
let appWindow: ReturnType<typeof getCurrentWebviewWindow> | null = null

function minimize() { window.muerzhiAPI.minimizeWindow() }
async function maximize() {
  window.muerzhiAPI.maximizeWindow()
  setTimeout(updateMaximizedState, 120)
}
function close() { window.muerzhiAPI.closeWindow() }

function onTitlebarMouseDown(e: MouseEvent) {
  if (e.button !== 0) return
  const target = e.target as HTMLElement | null
  if (target?.closest('button, input, select, textarea, .no-drag, [style*="no-drag"]')) {
    return
  }
  window.muerzhiAPI?.startDragging?.()
}

type ResizeDir = 'North' | 'South' | 'East' | 'West' | 'NorthEast' | 'NorthWest' | 'SouthEast' | 'SouthWest'

const MIN_WIN_W = 320
const MIN_WIN_H = 260
let cleanupResize: (() => void) | null = null

async function startResize(dir: ResizeDir, e: MouseEvent) {
  if (e.button !== 0 || isMaximized.value || !appWindow) return
  if (cleanupResize) cleanupResize()

  try {
    const [scale, physPos, physSize] = await Promise.all([
      appWindow.scaleFactor(),
      appWindow.outerPosition(),
      appWindow.outerSize(),
    ])
    const startPos = physPos.toLogical(scale)
    const startSize = physSize.toLogical(scale)
    const startX = e.screenX
    const startY = e.screenY

    const hasN = dir.includes('North')
    const hasS = dir.includes('South')
    const hasW = dir.includes('West')
    const hasE = dir.includes('East')

    let rafId = 0
    let latestEv: MouseEvent | null = null
    let applying = false

    const applyFrame = async () => {
      rafId = 0
      if (!latestEv || !appWindow || applying) return
      const ev = latestEv
      applying = true
      try {
        const dx = ev.screenX - startX
        const dy = ev.screenY - startY

        let nextX = startPos.x
        let nextY = startPos.y
        let nextW = startSize.width
        let nextH = startSize.height

        if (hasE) {
          nextW = Math.max(MIN_WIN_W, Math.round(startSize.width + dx))
        }
        if (hasS) {
          nextH = Math.max(MIN_WIN_H, Math.round(startSize.height + dy))
        }
        if (hasW) {
          const w = Math.max(MIN_WIN_W, Math.round(startSize.width - dx))
          nextX = Math.round(startPos.x + (startSize.width - w))
          nextW = w
        }
        if (hasN) {
          const h = Math.max(MIN_WIN_H, Math.round(startSize.height - dy))
          nextY = Math.round(startPos.y + (startSize.height - h))
          nextH = h
        }

        if (hasW || hasN) {
          await appWindow.setPosition(new LogicalPosition(nextX, nextY))
        }
        await appWindow.setSize(new LogicalSize(nextW, nextH))
      } catch {
        // 忽略拖拽过程中的瞬时 IPC 错误
      } finally {
        applying = false
      }
    }

    const onMove = (ev: MouseEvent) => {
      latestEv = ev
      if (!rafId) {
        rafId = requestAnimationFrame(applyFrame)
      }
    }

    const stop = () => {
      if (rafId) {
        cancelAnimationFrame(rafId)
        rafId = 0
      }
      window.removeEventListener('mousemove', onMove, true)
      window.removeEventListener('mouseup', stop, true)
      window.removeEventListener('blur', stop)
      cleanupResize = null
    }

    cleanupResize = stop
    window.addEventListener('mousemove', onMove, true)
    window.addEventListener('mouseup', stop, true)
    window.addEventListener('blur', stop)
  } catch {
    // 非桌面环境或不可缩放时静默跳过
  }
}

async function updateMaximizedState() {
  try {
    if (appWindow) {
      isMaximized.value = await appWindow.isMaximized()
    }
  } catch {}
}

onMounted(async () => {
  try {
    appWindow = getCurrentWebviewWindow()
    await updateMaximizedState()
    const unlisten = await appWindow.onResized(async () => {
      await updateMaximizedState()
    })
    onUnmounted(() => {
      unlisten()
      if (cleanupResize) cleanupResize()
    })
  } catch {}
})
</script>

<template>
  <div class="layout" :class="[{ 'is-maximized': isMaximized, 'is-glass': isGlass }, `accent-${accent}`]">
    <div
      class="titlebar"
      style="-webkit-app-region: drag"
      data-tauri-drag-region
      @mousedown="onTitlebarMouseDown"
    >
      <div class="titlebar-brand" style="-webkit-app-region: drag" data-tauri-drag-region>
        <img class="titlebar-logo" src="/logo.png" alt="Logo" />
        <span class="titlebar-title">{{ title }}</span>
      </div>

      <div v-if="$slots.center" class="titlebar-center" style="-webkit-app-region: drag" data-tauri-drag-region>
        <slot name="center" />
      </div>

      <div class="titlebar-controls" style="-webkit-app-region: no-drag">
        <div v-if="$slots.actions" class="titlebar-actions">
          <slot name="actions" />
        </div>
        <button style="-webkit-app-region: no-drag" class="titlebar-btn" @click="minimize" v-tip.below="t('win.minimize')">
          <svg width="10" height="10" viewBox="0 0 10 10"><line x1="0" y1="5" x2="10" y2="5" stroke="currentColor" stroke-width="1.5"/></svg>
        </button>
        <button style="-webkit-app-region: no-drag" class="titlebar-btn" @click="maximize" v-tip.below="t('win.maximize')">
          <svg width="10" height="10" viewBox="0 0 10 10"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>
        </button>
        <button style="-webkit-app-region: no-drag" class="titlebar-btn close" @click="close" v-tip.below="t('common.close')">
          <svg width="10" height="10" viewBox="0 0 10 10"><line x1="0" y1="0" x2="10" y2="10" stroke="currentColor" stroke-width="1.5"/><line x1="10" y1="0" x2="0" y2="10" stroke="currentColor" stroke-width="1.5"/></svg>
        </button>
      </div>
    </div>
    <div class="layout-body layout-content">
      <slot />
    </div>
    <!-- 边缘缩放热区：替代 Win32 WS_THICKFRAME，避免系统在顶部画 1px 直线边框 -->
    <template v-if="!isMaximized">
      <div class="resize-edge resize-n" @mousedown.stop="startResize('North', $event)" />
      <div class="resize-edge resize-s" @mousedown.stop="startResize('South', $event)" />
      <div class="resize-edge resize-w" @mousedown.stop="startResize('West', $event)" />
      <div class="resize-edge resize-e" @mousedown.stop="startResize('East', $event)" />
      <div class="resize-corner resize-nw" @mousedown.stop="startResize('NorthWest', $event)" />
      <div class="resize-corner resize-ne" @mousedown.stop="startResize('NorthEast', $event)" />
      <div class="resize-corner resize-sw" @mousedown.stop="startResize('SouthWest', $event)" />
      <div class="resize-corner resize-se" @mousedown.stop="startResize('SouthEast', $event)" />
    </template>
  </div>
</template>

<style scoped>
.layout {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100%;
  width: 100%;
  overflow: hidden;
  border-radius: 12px;
  clip-path: inset(0 round 12px);
  border: 1px solid var(--border);
  box-sizing: border-box;
  background: var(--bg-primary);
  
  transition: border-radius 0.15s ease;
}

.layout.is-maximized {
  border-radius: 0;
  clip-path: none;
  border: none;
  box-shadow: none;
}

/* 液态磨砂玻璃窗口模式：背景与光斑跟随各窗口专属 --glass-* 主题色 */
.layout.is-glass {
  position: relative;
  border-radius: 14px;
  clip-path: inset(0 round 14px);
  border: 1px solid rgba(255, 255, 255, 0.8);
  background: var(--glass-canvas-bg, linear-gradient(155deg, #eef1f9 0%, #e5e8f4 50%, #ece7f6 100%));
  box-shadow:
    inset 0 1px 1px rgba(255, 255, 255, 0.95),
    inset 0 -1px 1px rgba(255, 255, 255, 0.45);
}

/* 底层液态光斑：穿过上方磨砂玻璃卡片形成朦胧折射质感 */
.layout.is-glass::before,
.layout.is-glass::after {
  content: '';
  position: absolute;
  border-radius: 50%;
  pointer-events: none;
  z-index: 0;
  filter: blur(30px);
}

.layout.is-glass::before {
  width: 62%;
  height: 62%;
  min-width: 240px;
  min-height: 240px;
  top: 12px;
  left: -10%;
  background: var(--glass-orb-1, radial-gradient(circle, rgba(147, 112, 240, 0.42) 0%, transparent 70%));
}

.layout.is-glass::after {
  width: 66%;
  height: 66%;
  min-width: 260px;
  min-height: 260px;
  bottom: -10%;
  right: -10%;
  background: var(--glass-orb-2, radial-gradient(circle, rgba(86, 178, 248, 0.38) 0%, transparent 70%));
}

/* 录屏窗口：珊瑚粉 */
.layout.is-glass.accent-record {
  --glass-canvas-bg: linear-gradient(155deg, #faf0f3 0%, #f5e6eb 50%, #f9edf1 100%);
  --glass-orb-1: radial-gradient(circle, rgba(223, 100, 120, 0.38) 0%, rgba(242, 136, 153, 0.14) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(242, 136, 153, 0.36) 0%, rgba(251, 182, 196, 0.14) 58%, transparent 100%);
}

/* AI 窗口：薄荷翡翠 */
.layout.is-glass.accent-ai {
  --glass-canvas-bg: linear-gradient(155deg, #eef8f5 0%, #e3f2ed 50%, #ecf6f3 100%);
  --glass-orb-1: radial-gradient(circle, rgba(47, 166, 140, 0.36) 0%, rgba(84, 196, 172, 0.14) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(84, 196, 172, 0.36) 0%, rgba(110, 222, 200, 0.14) 58%, transparent 100%);
}

/* 待办窗口：矢车菊蓝 */
.layout.is-glass.accent-todo {
  --glass-canvas-bg: linear-gradient(155deg, #eef2fc 0%, #e4eaf8 50%, #edf1fb 100%);
  --glass-orb-1: radial-gradient(circle, rgba(86, 124, 224, 0.36) 0%, rgba(123, 155, 240, 0.14) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(123, 155, 240, 0.36) 0%, rgba(147, 197, 253, 0.14) 58%, transparent 100%);
}

/* 工具箱窗口：抹茶橄榄 */
.layout.accent-tools {
  --accent: #7D9B38;
  --surface-accent: #7D9B38;
  --surface-accent-grad: linear-gradient(135deg, #A2BF5C 0%, #7D9B38 100%);
  --surface-accent-glow: rgba(125, 155, 56, 0.32);
  --surface-accent-bg: rgba(125, 155, 56, 0.13);
}
.layout.is-glass.accent-tools {
  --glass-canvas-bg: linear-gradient(155deg, #f4f8ec 0%, #e9f1da 50%, #f1f6e7 100%);
  --glass-orb-1: radial-gradient(circle, rgba(125, 155, 56, 0.4) 0%, rgba(162, 191, 92, 0.16) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(162, 191, 92, 0.34) 0%, rgba(196, 222, 134, 0.14) 58%, transparent 100%);
}

/* 设置窗口：海盐灰蓝 */
.layout.accent-settings {
  --accent: #527494;
  --surface-accent: #527494;
  --surface-accent-grad: linear-gradient(135deg, #779AB9 0%, #527494 100%);
  --surface-accent-glow: rgba(82, 116, 148, 0.32);
  --surface-accent-bg: rgba(82, 116, 148, 0.13);
}
.layout.is-glass.accent-settings {
  --glass-canvas-bg: linear-gradient(155deg, #eff4f8 0%, #e4ecf3 50%, #edf3f7 100%);
  --glass-orb-1: radial-gradient(circle, rgba(82, 116, 148, 0.38) 0%, rgba(119, 154, 185, 0.14) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(119, 154, 185, 0.34) 0%, rgba(162, 192, 218, 0.14) 58%, transparent 100%);
}

/* 截图贴图窗口：清透天蓝（与悬浮球 snip 花瓣 #2D9CDB 对齐） */
.layout.is-glass.accent-snip {
  --accent: #2D9CDB;
  --surface-accent: #2D9CDB;
  --surface-accent-grad: linear-gradient(135deg, #56B8EE 0%, #2D9CDB 100%);
  --surface-accent-glow: rgba(45, 156, 219, 0.32);
  --surface-accent-bg: rgba(45, 156, 219, 0.13);
  --glass-canvas-bg: linear-gradient(155deg, #edf7fd 0%, #e1f1fb 50%, #ebf5fc 100%);
  --glass-orb-1: radial-gradient(circle, rgba(45, 156, 219, 0.36) 0%, rgba(103, 194, 245, 0.14) 58%, transparent 100%);
  --glass-orb-2: radial-gradient(circle, rgba(56, 189, 248, 0.34) 0%, rgba(147, 219, 252, 0.14) 58%, transparent 100%);
}

.layout.is-glass.is-maximized {
  border-radius: 0;
  clip-path: none;
  border: none;
}

.layout.is-glass .titlebar {
  height: 36px;
  background: rgba(255, 255, 255, 0.32);
  border-bottom: 1px solid rgba(255, 255, 255, 0.48);
  padding: 0 6px 0 14px;
}

.layout.is-glass .titlebar-logo {
  width: 18px;
  height: 18px;
  border-radius: 5px;
}

.layout.is-glass .titlebar-title {
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: 0.4px;
  color: rgba(30, 32, 48, 0.85);
}

.layout.is-glass .titlebar-btn {
  width: 28px;
  height: 26px;
  border-radius: 7px;
  color: rgba(45, 48, 68, 0.65);
  transition: background 0.18s ease, color 0.18s ease, transform 0.15s ease;
}

.layout.is-glass .titlebar-btn:hover {
  background: rgba(255, 255, 255, 0.55);
  color: rgba(24, 26, 40, 0.95);
}

.layout.is-glass .titlebar-btn.close:hover {
  background: rgba(235, 87, 107, 0.85);
  color: #fff;
}

.layout.is-glass .layout-body {
  position: relative;
  z-index: 1;
}

.titlebar {
  height: var(--titlebar-height);
  background: var(--bg-hover);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 0 0 12px;
  border-bottom: 1px solid var(--border);
  
  flex-shrink: 0;
}



.titlebar-brand {
  display: flex;
  align-items: center;
  user-select: none;
  flex-shrink: 0;
}

.titlebar-logo {
  width: 20px;
  height: 20px;
  border-radius: 4px;
  flex-shrink: 0;
}

.titlebar-title {
  font-size: 13px;
  color: var(--text-primary);
  letter-spacing: 2px;
  margin-left: 6px;
}

.titlebar-center {
  flex: 1;
  min-width: 0;
  height: 100%;
  display: flex;
  align-items: flex-end;
  margin: 0 8px;
}

.titlebar-controls {
  display: flex;
  align-items: center;
  flex-shrink: 0;
}

.titlebar-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-right: 6px;
}

.titlebar-btn {
  width: 32px;
  height: var(--titlebar-height);
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  transition: background var(--transition);
}

.titlebar-btn:hover {
  background: var(--bg-hover);
}





.titlebar-btn.close:hover {
  background: var(--accent);
  color: white;
}

.layout-body,
.layout-content {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.resize-edge,
.resize-corner {
  position: absolute;
  z-index: 999;
  -webkit-app-region: no-drag;
}
.resize-n { top: 0; left: 8px; right: 8px; height: 4px; cursor: n-resize; }
.resize-s { bottom: 0; left: 8px; right: 8px; height: 4px; cursor: s-resize; }
.resize-w { left: 0; top: 8px; bottom: 8px; width: 4px; cursor: w-resize; }
.resize-e { right: 0; top: 8px; bottom: 8px; width: 4px; cursor: e-resize; }
.resize-nw { top: 0; left: 0; width: 8px; height: 8px; cursor: nw-resize; }
.resize-ne { top: 0; right: 0; width: 8px; height: 8px; cursor: ne-resize; }
.resize-sw { bottom: 0; left: 0; width: 8px; height: 8px; cursor: sw-resize; }
.resize-se { bottom: 0; right: 0; width: 8px; height: 8px; cursor: se-resize; }
</style>
