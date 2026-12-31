<script setup lang="ts">
// src/views/ToolRunnerView.vue
// 自定义工具多标签运行宿主窗口：所有从工具箱打开的小工具共用本窗口，统一样式与 Layout
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import Layout from '../components/Layout.vue'
import AntiRevokeTool from '../components/AntiRevokeTool.vue'
import type { CustomToolItem } from '../env.d.ts'

interface ToolTab {
  id: string
  name: string
  icon?: string | null
  relativePath: string
  toolUrl: string
  isBuiltin?: boolean
  refreshKey: number
  mountSeq: number
  rawTool: CustomToolItem
}

const tabs = ref<ToolTab[]>([])
const activeTabId = ref<string>('')
const tabsScrollRef = ref<HTMLElement | null>(null)
const isMainRunner = getCurrentWebviewWindow().label === 'tool-runner'
let removeListener: (() => void) | null = null
let nextMountSeq = 1

// 标签拖拽 / 拖出独立窗口状态
const draggingTabId = ref<string>('')
const dragGhost = ref<{
  visible: boolean
  x: number
  y: number
  willDetach: boolean
  name: string
  icon?: string | null
}>({
  visible: false,
  x: 0,
  y: 0,
  willDetach: false,
  name: '',
  icon: null,
})
let dragCtx: {
  tab: ToolTab
  startX: number
  startY: number
  moved: boolean
  pointerId: number
  captureEl: HTMLElement | null
} | null = null

const activeTab = computed(() => tabs.value.find((t) => t.id === activeTabId.value))
// iframe 挂载顺序与拖拽重排的标签顺序解耦：标签横向拖换位置时不会移动 DOM 中的 <iframe>，避免重载工具页面
const iframeTabs = computed(() => [...tabs.value].sort((a, b) => a.mountSeq - b.mountSeq))

function computeToolUrl(tool: CustomToolItem): string {
  if (tool.toolUrl && (tool.toolUrl.startsWith('http://') || tool.toolUrl.startsWith('https://'))) {
    return tool.toolUrl
  }
  const clean = tool.relativePath.replace(/\\/g, '/')
  const encoded = clean
    .split('/')
    .map((s) => encodeURIComponent(s))
    .join('/')
  return `http://127.0.0.1:60000/custom-tool/${encoded}`
}

function addOrSwitchTab(tool: CustomToolItem) {
  if (!tool || !tool.id) return
  const existing = tabs.value.find((t) => t.id === tool.id)
  if (existing) {
    activeTabId.value = existing.id
  } else {
    const newTab: ToolTab = {
      id: tool.id,
      name: tool.name || tool.fileName,
      icon: tool.icon,
      relativePath: tool.relativePath,
      toolUrl: tool.relativePath === 'builtin://anti-revoke' ? '' : computeToolUrl(tool),
      isBuiltin: !!tool.isBuiltin,
      refreshKey: Date.now(),
      mountSeq: nextMountSeq++,
      rawTool: { ...tool },
    }
    tabs.value.push(newTab)
    activeTabId.value = newTab.id
  }
  updateWindowTitle()
}

function switchTab(id: string) {
  activeTabId.value = id
  updateWindowTitle()
}

function closeTab(id: string, e?: MouseEvent) {
  if (e) e.stopPropagation()
  const idx = tabs.value.findIndex((t) => t.id === id)
  if (idx < 0) return

  const isCurrent = activeTabId.value === id
  tabs.value.splice(idx, 1)

  if (isCurrent) {
    if (tabs.value.length > 0) {
      const nextIdx = Math.min(idx, tabs.value.length - 1)
      activeTabId.value = tabs.value[nextIdx].id
    } else {
      activeTabId.value = ''
    }
  }
  updateWindowTitle()
}

function refreshCurrentTab() {
  if (!activeTab.value) return
  if (activeTab.value.relativePath === 'builtin://anti-revoke') {
    activeTab.value.refreshKey = Date.now()
    return
  }
  const iframe = document.getElementById(`iframe-${activeTab.value.id}`) as HTMLIFrameElement | null
  if (iframe) {
    const src = iframe.src
    iframe.src = ''
    nextTick(() => {
      iframe.src = src
    })
  }
}

async function openInBrowser() {
  if (!activeTab.value) return
  try {
    await window.muerzhiAPI.openCustomToolInBrowser(activeTab.value.relativePath)
  } catch (e) {
    console.error('openInBrowser error:', e)
  }
}

async function openToolsWindow() {
  try {
    await window.muerzhiAPI.showToolsWindow()
  } catch (e) {
    console.error('openToolsWindow error:', e)
  }
}

function updateWindowTitle() {
  if (activeTab.value) {
    document.title = `${activeTab.value.name} - 小工具`
  } else {
    document.title = '工具箱'
  }
}

async function consumePendingToolTabs() {
  try {
    const pending = await window.muerzhiAPI?.takePendingToolTabs?.()
    if (Array.isArray(pending) && pending.length > 0) {
      for (const tool of pending) {
        if (tool && tool.id) {
          addOrSwitchTab(tool)
        }
      }
      return
    }
    if (!window.muerzhiAPI?.takePendingToolTabs) {
      const initialTool = await window.muerzhiAPI?.getInitialToolTab?.()
      if (initialTool && initialTool.id) {
        addOrSwitchTab(initialTool)
      }
    }
  } catch (e) {
    console.error('consumePendingToolTabs failed:', e)
  }
}

const handleWindowFocus = async () => {
  if (!isMainRunner) return
  await consumePendingToolTabs()
}

function cleanupTabDrag() {
  if (dragCtx?.captureEl) {
    try {
      if (dragCtx.captureEl.hasPointerCapture(dragCtx.pointerId)) {
        dragCtx.captureEl.releasePointerCapture(dragCtx.pointerId)
      }
    } catch {}
  }
  dragCtx = null
  draggingTabId.value = ''
  dragGhost.value.visible = false
  dragGhost.value.willDetach = false
  window.removeEventListener('pointermove', onTabPointerMove)
  window.removeEventListener('pointerup', onTabPointerUp)
  window.removeEventListener('pointercancel', cleanupTabDrag)
  window.removeEventListener('blur', cleanupTabDrag)
}

function onTabPointerDown(tab: ToolTab, e: PointerEvent) {
  if (e.button !== 0) return
  if ((e.target as HTMLElement)?.closest('.tab-close-btn')) return
  e.preventDefault()
  e.stopPropagation()
  cleanupTabDrag()
  const captureEl = tabsScrollRef.value
  if (captureEl) {
    try {
      captureEl.setPointerCapture(e.pointerId)
    } catch {}
  }
  dragCtx = {
    tab,
    startX: e.clientX,
    startY: e.clientY,
    moved: false,
    pointerId: e.pointerId,
    captureEl,
  }
  window.addEventListener('pointermove', onTabPointerMove)
  window.addEventListener('pointerup', onTabPointerUp)
  window.addEventListener('pointercancel', cleanupTabDrag)
  window.addEventListener('blur', cleanupTabDrag)
}

function onTabPointerMove(e: PointerEvent) {
  if (!dragCtx || e.pointerId !== dragCtx.pointerId) return
  if ((e.buttons & 1) === 0) {
    cleanupTabDrag()
    return
  }
  const dx = e.clientX - dragCtx.startX
  const dy = e.clientY - dragCtx.startY
  if (!dragCtx.moved && Math.hypot(dx, dy) < 6) return

  if (!dragCtx.moved) {
    dragCtx.moved = true
    draggingTabId.value = dragCtx.tab.id
    switchTab(dragCtx.tab.id)
  }

  const rect = tabsScrollRef.value?.getBoundingClientRect()
  const canDetach = tabs.value.length > 1
  const willDetach =
    canDetach &&
    (!rect ||
      e.clientY > rect.bottom + 20 ||
      e.clientY < rect.top - 16 ||
      e.clientX < rect.left - 24 ||
      e.clientX > rect.right + 24)

  dragGhost.value = {
    visible: true,
    x: e.clientX,
    y: e.clientY,
    willDetach,
    name: dragCtx.tab.name,
    icon: dragCtx.tab.icon,
  }

  // 在标签栏内横向拖动时支持排序
  if (!willDetach && rect) {
    const tabEls = Array.from(document.querySelectorAll('.runner-tab[data-tab-id]')) as HTMLElement[]
    const fromIdx = tabs.value.findIndex((t) => t.id === dragCtx!.tab.id)
    for (const el of tabEls) {
      const targetId = el.dataset.tabId
      if (!targetId || targetId === dragCtx.tab.id) continue
      const r = el.getBoundingClientRect()
      if (e.clientX >= r.left && e.clientX <= r.right) {
        const toIdx = tabs.value.findIndex((t) => t.id === targetId)
        if (fromIdx >= 0 && toIdx >= 0 && fromIdx !== toIdx) {
          const [movedItem] = tabs.value.splice(fromIdx, 1)
          tabs.value.splice(toIdx, 0, movedItem)
        }
        break
      }
    }
  }
}

async function onTabPointerUp(e: PointerEvent) {
  if (!dragCtx || e.pointerId !== dragCtx.pointerId) return
  const ctx = dragCtx
  const shouldDetach = ctx.moved && dragGhost.value.willDetach && tabs.value.length > 1
  cleanupTabDrag()

  if (shouldDetach) {
    const toolPayload = ctx.tab.rawTool
    closeTab(ctx.tab.id)
    // 等待 Vue 提交标签销毁与剩余标签页重绘，再触发后端创建新窗
    await nextTick()
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
    try {
      await window.muerzhiAPI.detachToolTab(toolPayload, e.screenX, e.screenY)
    } catch (err) {
      console.error('detachToolTab failed:', err)
      addOrSwitchTab(toolPayload)
    }
    return
  }

  if (!ctx.moved) {
    switchTab(ctx.tab.id)
  }
}

function isKnownToolIframeWindow(win: MessageEventSource | null): win is Window {
  if (!win) return false
  for (const tab of tabs.value) {
    if (tab.relativePath === 'builtin://anti-revoke') continue
    const iframe = document.getElementById(`iframe-${tab.id}`) as HTMLIFrameElement | null
    if (iframe && iframe.contentWindow === win) {
      return true
    }
  }
  return false
}

const handleIframeMessage = async (event: MessageEvent) => {
  const data = event.data
  if (!data || typeof data !== 'object' || typeof data.type !== 'string') return
  if (!data.type.startsWith('muerzhi-tool-')) return
  if (!isKnownToolIframeWindow(event.source)) return

  const targetWin = event.source
  const targetOrigin = event.origin && event.origin !== 'null' ? event.origin : '*'
  const requestId = data.requestId

  if (data.type === 'muerzhi-tool-ping') {
    targetWin.postMessage(
      { type: 'muerzhi-tool-pong', requestId, capabilities: ['pick-file', 'write-file'] },
      targetOrigin
    )
    return
  }

  if (data.type === 'muerzhi-tool-pick-file') {
    try {
      const extensions = Array.isArray(data.extensions) ? data.extensions : undefined
      if (data.multiple) {
        const files = await window.muerzhiAPI.pickToolLocalFiles(extensions)
        targetWin.postMessage(
          {
            type: 'muerzhi-tool-pick-file-result',
            requestId,
            ok: true,
            files,
            file: files[0] ?? null,
          },
          targetOrigin
        )
      } else {
        const file = await window.muerzhiAPI.pickToolLocalFile(extensions)
        targetWin.postMessage(
          {
            type: 'muerzhi-tool-pick-file-result',
            requestId,
            ok: true,
            file,
            files: file ? [file] : [],
          },
          targetOrigin
        )
      }
    } catch (e: any) {
      targetWin.postMessage(
        { type: 'muerzhi-tool-pick-file-result', requestId, ok: false, error: e?.message || String(e) },
        targetOrigin
      )
    }
    return
  }

  if (data.type === 'muerzhi-tool-write-file') {
    try {
      await window.muerzhiAPI.writeToolLocalFile(String(data.path || ''), String(data.content ?? ''))
      targetWin.postMessage(
        { type: 'muerzhi-tool-write-file-result', requestId, ok: true },
        targetOrigin
      )
    } catch (e: any) {
      targetWin.postMessage(
        { type: 'muerzhi-tool-write-file-result', requestId, ok: false, error: e?.message || String(e) },
        targetOrigin
      )
    }
  }
}

onMounted(async () => {
  // 1. 仅主多标签窗口监听新打开标签事件（独立拖出窗口保持隔离）
  if (isMainRunner && window.muerzhiAPI?.onOpenToolTab) {
    removeListener = window.muerzhiAPI.onOpenToolTab((tool: CustomToolItem) => {
      if (tool) {
        addOrSwitchTab(tool)
        window.muerzhiAPI?.ackToolTab?.(tool.id).catch(() => {})
      }
    })
  }

  // 2. 窗口重获焦点时检测是否有尚未消费的新工具请求
  if (isMainRunner) {
    window.addEventListener('focus', handleWindowFocus)
  }
  window.addEventListener('message', handleIframeMessage)

  // 3. 检查是否有首次启动传来的待打开工具
  await consumePendingToolTabs()
})

onUnmounted(() => {
  cleanupTabDrag()
  if (removeListener) {
    removeListener()
    removeListener = null
  }
  if (isMainRunner) {
    window.removeEventListener('focus', handleWindowFocus)
  }
  window.removeEventListener('message', handleIframeMessage)
})
</script>

<template>
  <Layout title="小工具" accent="tools">
    <!-- 顶栏中部：多标签切换栏 -->
    <template #center>
      <div
        ref="tabsScrollRef"
        class="tabs-scroll-area"
        :data-tauri-drag-region="draggingTabId ? 'false' : ''"
        :style="{ '-webkit-app-region': draggingTabId ? 'no-drag' : 'drag' }"
      >
        <div
          class="tabs-container"
          :data-tauri-drag-region="draggingTabId ? 'false' : ''"
          :style="{ '-webkit-app-region': draggingTabId ? 'no-drag' : 'drag' }"
        >
          <div
            v-for="tab in tabs"
            :key="tab.id"
            :data-tab-id="tab.id"
            class="runner-tab"
            :class="{ active: tab.id === activeTabId, dragging: tab.id === draggingTabId }"
            @pointerdown="onTabPointerDown(tab, $event)"
            @mousedown.stop
            :title="tabs.length > 1 ? `${tab.name}（拖出标签页可打开新窗口）` : tab.name"
            style="-webkit-app-region: no-drag"
          >
            <!-- 图标 -->
            <span v-if="tab.icon" class="tab-icon-emoji">{{ tab.icon }}</span>
            <svg v-else class="tab-icon-svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <polyline points="16 18 22 12 16 6"></polyline>
              <polyline points="8 6 2 12 8 18"></polyline>
            </svg>

            <!-- 标题 -->
            <span class="tab-title">{{ tab.name }}</span>

            <!-- 关闭按钮 -->
            <button
              class="tab-close-btn"
              @click.stop="closeTab(tab.id, $event)"
              title="关闭标签"
            >
              <svg width="8" height="8" viewBox="0 0 10 10">
                <line x1="1" y1="1" x2="9" y2="9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
                <line x1="9" y1="1" x2="1" y2="9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
              </svg>
            </button>
          </div>
        </div>
      </div>
    </template>

    <!-- 顶栏右侧辅助操作按钮 -->
    <template #actions>
      <div class="tool-controls" style="-webkit-app-region: no-drag">
        <button
          class="tool-btn"
          title="刷新当前工具"
          :disabled="!activeTab"
          @click="refreshCurrentTab"
        >
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21.5 2v6h-6M21.34 15.57a10 10 0 1 1-.57-8.38l5.67-5.67"/>
          </svg>
        </button>
        <button
          class="tool-btn"
          title="在默认浏览器中打开"
          :disabled="!activeTab || activeTab.isBuiltin"
          @click="openInBrowser"
        >
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="10"></circle>
            <line x1="2" y1="12" x2="22" y2="12"></line>
            <path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"></path>
          </svg>
        </button>
        <button
          class="tool-btn highlight"
          title="打开工具箱面板"
          @click="openToolsWindow"
        >
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
          </svg>
          <span class="btn-text">工具箱</span>
        </button>
      </div>
    </template>

    <!-- 窗口主体内容区 -->
    <div class="runner-content">
      <!-- 空状态 -->
      <div v-if="tabs.length === 0" class="runner-empty">
        <div class="empty-icon-circle">
          <svg width="36" height="36" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <polyline points="16 18 22 12 16 6"></polyline>
            <polyline points="8 6 2 12 8 18"></polyline>
          </svg>
        </div>
        <h3 class="empty-title">当前没有打开的工具</h3>
        <p class="empty-desc">在工具箱中点击任意工具卡片，即可在此多标签页中同时运行与随时切换</p>
        <button class="empty-action-btn" @click="openToolsWindow">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
          </svg>
          前往工具箱
        </button>
      </div>

      <!-- 多工具保活容器（v-show 保证切换时不销毁 DOM、不丢用户输入状态；渲染顺序固定防止排序重排重载 iframe） -->
      <div v-else class="iframes-wrapper" :class="{ 'is-dragging-tab': !!draggingTabId }">
        <template v-for="tab in iframeTabs" :key="tab.id">
          <AntiRevokeTool
            v-if="tab.relativePath === 'builtin://anti-revoke'"
            :key="`${tab.id}-${tab.refreshKey}`"
            v-show="tab.id === activeTabId"
            class="tool-frame"
          />
          <iframe
            v-else
            :id="`iframe-${tab.id}`"
            v-show="tab.id === activeTabId"
            :src="tab.toolUrl"
            class="tool-frame"
            allow="camera; microphone; display-capture; clipboard-read; clipboard-write; autoplay; fullscreen"
          />
        </template>
      </div>
    </div>

    <!-- 拖拽标签时的浮动预览胶囊 -->
    <div
      v-if="dragGhost.visible"
      class="tab-drag-ghost"
      :class="{ detach: dragGhost.willDetach }"
      :style="{ left: `${dragGhost.x + 12}px`, top: `${dragGhost.y + 12}px` }"
    >
      <span v-if="dragGhost.icon" class="ghost-icon">{{ dragGhost.icon }}</span>
      <span class="ghost-name">{{ dragGhost.name }}</span>
      <span v-if="dragGhost.willDetach" class="ghost-badge">松手打开新窗口</span>
    </div>
  </Layout>
</template>

<style scoped>
/* 标签滑动区 */
.tabs-scroll-area {
  flex: 1;
  min-width: 0;
  height: 100%;
  overflow-x: auto;
  overflow-y: hidden;
  display: flex;
  align-items: flex-end;
}
.tabs-scroll-area::-webkit-scrollbar {
  display: none;
}

.tabs-container {
  display: flex;
  align-items: flex-end;
  gap: 3px;
  height: 100%;
  padding-bottom: 0px;
}

/* 单个 Tab 标签：与顶栏无缝契合的高级现代标签 */
.runner-tab {
  height: 27px;
  max-width: 160px;
  min-width: 90px;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 0 8px 0 10px;
  background: rgba(255, 255, 255, 0.45);
  border-radius: 6px 6px 0 0;
  border: 1px solid transparent;
  border-bottom: none;
  cursor: pointer;
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 500;
  transition: all 0.15s ease;
  position: relative;
  user-select: none;
  touch-action: none;
}

.runner-tab:hover {
  background: rgba(255, 255, 255, 0.8);
  color: var(--text-primary);
}

.runner-tab.dragging {
  opacity: 0.42;
}

.iframes-wrapper.is-dragging-tab .tool-frame {
  pointer-events: none;
}

.tab-drag-ghost {
  position: fixed;
  z-index: 9999;
  pointer-events: none;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.94);
  border: 1px solid var(--border);
  box-shadow: 0 8px 22px rgba(15, 23, 42, 0.16);
  backdrop-filter: blur(12px);
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-primary);
  white-space: nowrap;
}

.tab-drag-ghost.detach {
  border-color: var(--accent);
  box-shadow: 0 10px 26px var(--surface-accent-glow);
}

.ghost-badge {
  font-size: 10px;
  font-weight: 600;
  padding: 1px 6px;
  border-radius: 999px;
  background: var(--accent);
  color: #ffffff;
}

.runner-tab.active {
  background: var(--bg-surface, #ffffff);
  color: var(--accent);
  font-weight: 600;
  border-color: var(--border);
  border-bottom: 1px solid var(--bg-surface, #ffffff);
  margin-bottom: -1px;
  box-shadow: 0 -1px 3px rgba(0, 0, 0, 0.03);
}

.runner-tab.active::after {
  content: '';
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  background: var(--accent);
  border-radius: 6px 6px 0 0;
}

.tab-icon-emoji {
  font-size: 13px;
  line-height: 1;
}

.tab-icon-svg {
  width: 12px;
  height: 12px;
  color: var(--accent);
  flex-shrink: 0;
}

.tab-title {
  flex: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.tab-close-btn {
  width: 15px;
  height: 15px;
  border-radius: 3px;
  border: none;
  background: transparent;
  color: var(--text-muted);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  opacity: 0.6;
  transition: all 0.15s ease;
  flex-shrink: 0;
}

.tab-close-btn:hover {
  background: rgba(0, 0, 0, 0.08);
  color: #d33;
  opacity: 1;
}

/* 顶栏右侧辅助操作按钮组 */
.tool-controls {
  display: flex;
  align-items: center;
  gap: 4px;
}

.tool-btn {
  height: 22px;
  padding: 0 6px;
  border-radius: 5px;
  border: 1px solid var(--border);
  background: var(--bg-surface);
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  gap: 3px;
  cursor: pointer;
  font-size: 11px;
  font-weight: 500;
  transition: all 0.15s ease;
}

.tool-btn:hover:not(:disabled) {
  background: #ffffff;
  color: var(--text-primary);
  border-color: var(--border-light);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.05);
}

.tool-btn:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.tool-btn.highlight {
  background: var(--accent-bg);
  border-color: rgba(162, 123, 92, 0.25);
  color: var(--accent);
  font-weight: 600;
}

.tool-btn.highlight:hover {
  background: rgba(162, 123, 92, 0.2);
  border-color: var(--accent);
}

.btn-text {
  font-size: 11px;
}

/* 主体容器 */
.runner-content {
  flex: 1;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg-surface, #ffffff);
  position: relative;
}

.iframes-wrapper {
  width: 100%;
  height: 100%;
  position: relative;
}

.tool-frame {
  width: 100%;
  height: 100%;
  border: none;
  background: #ffffff;
  position: absolute;
  top: 0;
  left: 0;
}

/* 空状态 */
.runner-empty {
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 40px 20px;
  text-align: center;
  background: var(--bg-surface, #ffffff);
}

.empty-icon-circle {
  width: 64px;
  height: 64px;
  border-radius: 50%;
  background: var(--accent-bg);
  display: flex;
  align-items: center;
  justify-content: center;
  margin-bottom: 14px;
}

.empty-title {
  font-size: 15px;
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 6px;
}

.empty-desc {
  font-size: 12px;
  color: var(--text-secondary);
  max-width: 280px;
  line-height: 1.6;
  margin-bottom: 20px;
}

.empty-action-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 16px;
  background: var(--accent);
  color: #ffffff;
  border: none;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.18s ease;
  box-shadow: 0 2px 6px rgba(162, 123, 92, 0.25);
}

.empty-action-btn:hover {
  background: var(--accent-hover);
  transform: translateY(-1px);
  box-shadow: 0 4px 10px rgba(162, 123, 92, 0.35);
}
</style>

<!-- 自定义工具箱整体配色：温暖莫兰迪落日暖木色调，保持与工具箱完全统一 -->
<style>
:root {
  --bg-primary: #f5f5f7;
  --bg-secondary: #efeff1;
  --bg-surface: #ffffff;
  --bg-hover: #e8e8ed;
  --bg-input: #f5f5f7;
  --text-primary: #1d1d1f;
  --text-secondary: #56565c;
  --text-muted: #8d8d93;
  --accent: #7D9B38;           /* 抹茶橄榄 */
  --accent-hover: #A2BF5C;
  --accent-bg: rgba(125, 155, 56, 0.13);
  --surface-accent: #7D9B38;
  --surface-accent-grad: linear-gradient(135deg, #A2BF5C 0%, #7D9B38 100%);
  --surface-accent-glow: rgba(125, 155, 56, 0.32);
  --surface-accent-bg: rgba(125, 155, 56, 0.13);
  --border: #eaeaef;
  --border-light: #d4d4d9;
}
</style>
