<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import Layout from '../components/Layout.vue'

interface PinInfo {
  id: string
  kind: string
  summary: string
  width: number
  height: number
  visible: boolean
  clickThrough: boolean
}

interface SnipHistoryItem {
  id: number
  dataUrl: string
  width: number
  height: number
  createdAt: string
}

interface ClipboardReadResult {
  kind: 'image' | 'text' | 'color' | 'empty'
  content: string
}

interface SnipShortcuts {
  capture: string
  paste: string
  togglePins: string
  disableThrough: string
}

interface SnipPreferences {
  doubleClickClose: boolean
}

const pins = ref<PinInfo[]>([])
const history = ref<SnipHistoryItem[]>([])
const shortcuts = ref<SnipShortcuts>({
  capture: 'Ctrl+Q',
  paste: 'Ctrl+1',
  togglePins: 'Ctrl+2',
  disableThrough: 'Ctrl+3',
})
const prefs = ref<SnipPreferences>({
  doubleClickClose: true,
})
const recordingKey = ref<keyof SnipShortcuts | null>(null)
const statusMsg = ref('')
const capturing = ref(false)

let unlistenPins: UnlistenFn | null = null
let unlistenHistory: UnlistenFn | null = null

function notify(msg: string) {
  statusMsg.value = msg
  setTimeout(() => {
    if (statusMsg.value === msg) statusMsg.value = ''
  }, 2400)
}

async function refreshAll() {
  try {
    const [p, h, sc, pr] = await Promise.all([
      invoke<PinInfo[]>('snip_list_pins'),
      invoke<SnipHistoryItem[]>('snip_get_history'),
      invoke<SnipShortcuts>('snip_get_shortcuts'),
      invoke<SnipPreferences>('snip_get_preferences'),
    ])
    pins.value = p || []
    history.value = h || []
    if (sc) shortcuts.value = sc
    if (pr) prefs.value = pr
  } catch (e) {
    console.error('[SnipasteView] refreshAll failed:', e)
  }
}

async function toggleDoubleClickClose() {
  const next = { ...prefs.value, doubleClickClose: !prefs.value.doubleClickClose }
  try {
    const saved = await invoke<SnipPreferences>('snip_set_preferences', { prefs: next })
    prefs.value = saved
    notify(saved.doubleClickClose ? '已开启双击贴图关闭' : '已关闭双击贴图关闭')
  } catch (e: any) {
    notify(String(e))
  }
}

function formatKeyEvent(e: KeyboardEvent): string | null {
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return null
  const parts: string[] = []
  if (e.ctrlKey) parts.push('Ctrl')
  if (e.altKey) parts.push('Alt')
  if (e.shiftKey) parts.push('Shift')
  let k = e.key
  if (k === ' ') k = 'Space'
  else if (k.length === 1) k = k.toUpperCase()
  parts.push(k)
  return parts.join('+')
}

async function onShortcutKeyDown(field: keyof SnipShortcuts, e: KeyboardEvent) {
  e.preventDefault()
  e.stopPropagation()
  if (e.key === 'Escape') {
    recordingKey.value = null
    return
  }
  if (e.key === 'Backspace' || e.key === 'Delete') {
    await saveShortcuts({ ...shortcuts.value, [field]: '' })
    recordingKey.value = null
    return
  }
  const combo = formatKeyEvent(e)
  if (!combo) return
  recordingKey.value = null
  await saveShortcuts({ ...shortcuts.value, [field]: combo })
}

async function saveShortcuts(next: SnipShortcuts) {
  try {
    const saved = await invoke<SnipShortcuts>('snip_set_shortcuts', { shortcuts: next })
    shortcuts.value = saved
    notify('全局快捷键已更新并生效')
  } catch (e: any) {
    notify(String(e))
  }
}

async function resetShortcuts() {
  await saveShortcuts({
    capture: 'Ctrl+Q',
    paste: 'Ctrl+1',
    togglePins: 'Ctrl+2',
    disableThrough: 'Ctrl+3',
  })
}

async function startCapture() {
  if (capturing.value) return
  capturing.value = true
  try {
    await invoke('snip_start_capture')
  } catch (e: any) {
    notify('启动截图失败: ' + (e?.message || e))
  } finally {
    capturing.value = false
  }
}

async function pasteFromClipboard() {
  try {
    const res = await invoke<ClipboardReadResult>('snip_read_clipboard')
    if (res.kind === 'empty' || !res.content) {
      notify('剪贴板为空，请先复制图片、文本或颜色值')
      return
    }
    if (res.kind === 'image') {
      const img = new Image()
      img.onload = async () => {
        const maxW = 520
        const scale = img.width > maxW ? maxW / img.width : 1
        await invoke('snip_create_pin', {
          kind: 'image',
          content: res.content,
          width: Math.max(120, Math.round(img.width * scale)),
          height: Math.max(80, Math.round(img.height * scale)),
        })
        notify('已从剪贴板贴出图片')
      }
      img.src = res.content
    } else if (res.kind === 'color') {
      await invoke('snip_create_pin', {
        kind: 'color',
        content: res.content.trim(),
        width: 180,
        height: 120,
      })
      notify('已贴出色卡: ' + res.content.trim())
    } else {
      await invoke('snip_create_pin', {
        kind: 'text',
        content: res.content,
        width: 320,
        height: 180,
      })
      notify('已从剪贴板贴出文本')
    }
  } catch (e: any) {
    notify('贴图失败: ' + (e?.message || e))
  }
}

async function createWhiteboard() {
  try {
    await invoke('snip_create_pin', {
      kind: 'whiteboard',
      content: '',
      width: 480,
      height: 320,
    })
    notify('已新建白板（按 Space 开始涂鸦）')
  } catch (e: any) {
    notify('创建白板失败: ' + (e?.message || e))
  }
}

async function togglePinVisible(pin: PinInfo) {
  await invoke('snip_set_pin_visible', { id: pin.id, visible: !pin.visible })
}

async function togglePinThrough(pin: PinInfo) {
  await invoke('snip_set_pin_click_through', { id: pin.id, enabled: !pin.clickThrough })
}

async function closePin(id: string) {
  await invoke('snip_close_pin', { id })
}

async function toggleAllVisible(visible: boolean) {
  await invoke('snip_toggle_all_pins_visible', { visible })
}

async function disableAllThrough() {
  await invoke('snip_disable_all_click_through')
  notify('已解除所有贴图鼠标穿透')
}

async function closeAllPins() {
  await invoke('snip_close_all_pins')
}

async function pinFromHistory(item: SnipHistoryItem) {
  const maxW = 480
  const scale = item.width > maxW ? maxW / item.width : 1
  await invoke('snip_create_pin', {
    kind: 'image',
    content: item.dataUrl,
    width: Math.max(120, Math.round(item.width * scale)),
    height: Math.max(80, Math.round(item.height * scale)),
  })
}

async function clearHistory() {
  await invoke('snip_clear_history')
}

onMounted(async () => {
  await refreshAll()
  unlistenPins = await listen<PinInfo[]>('snip-pins-changed', (ev) => {
    pins.value = ev.payload || []
  })
  unlistenHistory = await listen<SnipHistoryItem[]>('snip-history-changed', (ev) => {
    history.value = ev.payload || []
  })
})

onUnmounted(() => {
  if (unlistenPins) unlistenPins()
  if (unlistenHistory) unlistenHistory()
})
</script>

<template>
  <Layout title="截图贴图 (Snipaste)" accent="snip">
    <div class="snip-page">
      <div class="action-grid">
        <button class="hero-btn primary" :disabled="capturing" @click="startCapture">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/>
            <line x1="20" y1="4" x2="8.12" y2="15.88"/>
            <line x1="14.47" y1="14.48" x2="20" y2="20"/>
            <line x1="8.12" y1="8.12" x2="12" y2="12"/>
          </svg>
          <span>{{ capturing ? '准备截图...' : '开始截图' }}</span>
        </button>

        <button class="hero-btn info" @click="pasteFromClipboard">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <path d="M16 4h2a2 2 0 012 2v14a2 2 0 01-2 2H6a2 2 0 01-2-2V6a2 2 0 012-2h2"/>
            <rect x="8" y="2" width="8" height="4" rx="1"/>
          </svg>
          <span>剪贴板贴图</span>
        </button>

        <button class="hero-btn neutral" @click="createWhiteboard">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <rect x="3" y="4" width="18" height="14" rx="2"/>
            <line x1="8" y1="21" x2="16" y2="21"/>
            <line x1="12" y1="18" x2="12" y2="21"/>
          </svg>
          <span>新建白板</span>
        </button>
      </div>

      <div v-if="statusMsg" class="status-banner">{{ statusMsg }}</div>

      <!-- 贴图管理 -->
      <section class="panel-section">
        <div class="section-head">
          <h3>桌面贴图 ({{ pins.length }})</h3>
          <div class="head-actions" v-if="pins.length > 0">
            <button class="mini-btn" @click="toggleAllVisible(true)">全部显示</button>
            <button class="mini-btn" @click="toggleAllVisible(false)">全部隐藏</button>
            <button class="mini-btn" @click="disableAllThrough">解除穿透</button>
            <button class="mini-btn danger" @click="closeAllPins">关闭全部</button>
          </div>
        </div>

        <div v-if="pins.length === 0" class="empty-hint">
          暂无桌面贴图。截图时按 Ctrl+T 或点击上方「剪贴板贴图」即可将图片、文本、色卡置顶贴在桌面上。
        </div>

        <div v-else class="pin-list">
          <div v-for="pin in pins" :key="pin.id" class="pin-row">
            <div class="pin-meta">
              <span class="pin-tag">{{ pin.kind }}</span>
              <span class="pin-name">{{ pin.summary }}</span>
            </div>
            <div class="pin-ops">
              <button class="mini-btn" :class="{ active: pin.visible }" @click="togglePinVisible(pin)">
                {{ pin.visible ? '显示中' : '已隐藏' }}
              </button>
              <button class="mini-btn" :class="{ active: pin.clickThrough }" @click="togglePinThrough(pin)">
                {{ pin.clickThrough ? '穿透中' : '鼠标穿透' }}
              </button>
              <button class="mini-btn danger" @click="closePin(pin.id)">关闭</button>
            </div>
          </div>
        </div>
      </section>

      <!-- 截图历史 -->
      <section class="panel-section">
        <div class="section-head">
          <h3>截图历史 ({{ history.length }})</h3>
          <button v-if="history.length > 0" class="mini-btn danger" @click="clearHistory">清空</button>
        </div>
        <div v-if="history.length === 0" class="empty-hint">
          截图后会自动缓存在此处；在截图状态下按 , / . 键也可直接回放历史画面。
        </div>
        <div v-else class="history-grid">
          <div
            v-for="item in history"
            :key="item.id"
            class="hist-card"
            title="点击重新贴图到桌面"
            @click="pinFromHistory(item)"
          >
            <img :src="item.dataUrl" alt="history" />
            <span class="hist-dim">{{ item.width }}×{{ item.height }}</span>
          </div>
        </div>
      </section>

      <!-- 全局快捷键自定义 -->
      <section class="panel-section">
        <div class="section-head">
          <h3>全局快捷键（点击录制，Backspace 清空）</h3>
          <button class="mini-btn" @click="resetShortcuts">恢复默认</button>
        </div>
        <div class="sc-config-grid">
          <div class="sc-row">
            <span>开始截图</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'capture' }"
              @click="recordingKey = 'capture'"
              @keydown="recordingKey === 'capture' && onShortcutKeyDown('capture', $event)"
              @blur="recordingKey === 'capture' && (recordingKey = null)"
            >
              {{ recordingKey === 'capture' ? '请按下快捷键...' : (shortcuts.capture || '未设置') }}
            </button>
          </div>
          <div class="sc-row">
            <span>剪贴板贴图</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'paste' }"
              @click="recordingKey = 'paste'"
              @keydown="recordingKey === 'paste' && onShortcutKeyDown('paste', $event)"
              @blur="recordingKey === 'paste' && (recordingKey = null)"
            >
              {{ recordingKey === 'paste' ? '请按下快捷键...' : (shortcuts.paste || '未设置') }}
            </button>
          </div>
          <div class="sc-row">
            <span>显隐全部贴图</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'togglePins' }"
              @click="recordingKey = 'togglePins'"
              @keydown="recordingKey === 'togglePins' && onShortcutKeyDown('togglePins', $event)"
              @blur="recordingKey === 'togglePins' && (recordingKey = null)"
            >
              {{ recordingKey === 'togglePins' ? '请按下快捷键...' : (shortcuts.togglePins || '未设置') }}
            </button>
          </div>
          <div class="sc-row">
            <span>解除鼠标穿透</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'disableThrough' }"
              @click="recordingKey = 'disableThrough'"
              @keydown="recordingKey === 'disableThrough' && onShortcutKeyDown('disableThrough', $event)"
              @blur="recordingKey === 'disableThrough' && (recordingKey = null)"
            >
              {{ recordingKey === 'disableThrough' ? '请按下快捷键...' : (shortcuts.disableThrough || '未设置') }}
            </button>
          </div>
        </div>
        <div class="pref-row">
          <span>双击贴图窗口直接关闭</span>
          <button
            class="mini-btn"
            :class="{ active: prefs.doubleClickClose }"
            @click="toggleDoubleClickClose"
          >
            {{ prefs.doubleClickClose ? '已开启' : '已关闭' }}
          </button>
        </div>
      </section>

      <!-- 快捷键速查 -->
      <section class="panel-section">
        <div class="section-head"><h3>核心快捷键说明</h3></div>
        <div class="shortcut-grid">
          <div><b>{{ shortcuts.capture || '未设置' }}</b> 开始截图</div>
          <div><b>{{ shortcuts.paste || '未设置' }}</b> 剪贴板贴图</div>
          <div><b>{{ shortcuts.togglePins || '未设置' }}</b> 显隐全部贴图</div>
          <div><b>{{ shortcuts.disableThrough || '未设置' }}</b> 解除鼠标穿透</div>
          <div><b>Tab</b> 切换检测窗口 / 直线与箭头</div>
          <div><b>C / Shift</b> 取色复制 / 切换 HEX·RGB</div>
          <div><b>WASD / 方向键</b> 1px 微调选区</div>
          <div><b>, / .</b> 截图态回放历史截图</div>
          <div><b>Ctrl+T / C / S</b> 贴图 / 复制 / 存桌面</div>
          <div><b>Ctrl+Z / Y</b> 标注撤销 / 重做</div>
          <div><b>贴图滚轮 / 1·2 / 3·4</b> 缩放 / 旋转 / 镜像</div>
          <div><b>贴图 Ctrl+滚轮 / Space</b> 透明度 / 工具栏</div>
        </div>
      </section>
    </div>
  </Layout>
</template>

<style scoped>
.snip-page {
  padding: 14px 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
  overflow-y: auto;
  height: 100%;
}
.action-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 10px;
}
.hero-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 11px 10px;
  border-radius: 10px;
  border: 1px solid rgba(255, 255, 255, 0.25);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: transform 0.15s, opacity 0.15s, box-shadow 0.15s;
}
.hero-btn:hover { transform: translateY(-1px); box-shadow: 0 6px 16px rgba(0,0,0,0.12); }
.hero-btn:disabled { opacity: 0.6; cursor: not-allowed; transform: none; }
.hero-btn.primary { background: linear-gradient(135deg, #2563eb, #0ea5e9); color: #fff; }
.hero-btn.info { background: linear-gradient(135deg, #0d9488, #10b981); color: #fff; }
.hero-btn.neutral { background: rgba(255, 255, 255, 0.72); color: #1e293b; border-color: rgba(15,23,42,0.12); }

.status-banner {
  padding: 7px 12px;
  border-radius: 8px;
  background: rgba(37, 99, 235, 0.12);
  color: #1d4ed8;
  font-size: 12px;
  font-weight: 500;
}

.panel-section {
  background: rgba(255, 255, 255, 0.56);
  border: 1px solid rgba(15, 23, 42, 0.08);
  border-radius: 10px;
  padding: 10px 12px;
}
.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.section-head h3 {
  font-size: 13px;
  font-weight: 600;
  color: #1e293b;
}
.head-actions { display: flex; gap: 5px; flex-wrap: wrap; }

.mini-btn {
  padding: 3px 8px;
  border-radius: 6px;
  border: 1px solid rgba(15, 23, 42, 0.12);
  background: rgba(255, 255, 255, 0.8);
  color: #334155;
  font-size: 11px;
  cursor: pointer;
}
.mini-btn:hover { background: rgba(59, 130, 246, 0.12); color: #1d4ed8; }
.mini-btn.active { background: #2563eb; color: #fff; border-color: #2563eb; }
.mini-btn.danger:hover { background: rgba(239, 68, 68, 0.14); color: #dc2626; border-color: rgba(239, 68, 68, 0.3); }

.empty-hint { font-size: 12px; color: #64748b; line-height: 1.5; }

.pin-list { display: flex; flex-direction: column; gap: 6px; }
.pin-row {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  padding: 6px 8px; border-radius: 7px;
  background: rgba(255, 255, 255, 0.72);
  border: 1px solid rgba(15, 23, 42, 0.06);
}
.pin-meta { display: flex; align-items: center; gap: 6px; min-width: 0; }
.pin-tag {
  font-size: 10px; text-transform: uppercase; padding: 1px 6px; border-radius: 4px;
  background: rgba(14, 165, 233, 0.15); color: #0284c7; font-weight: 600;
}
.pin-name { font-size: 12px; color: #1e293b; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pin-ops { display: flex; gap: 4px; flex-shrink: 0; }

.history-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
}
.hist-card {
  position: relative;
  border-radius: 6px;
  overflow: hidden;
  border: 1px solid rgba(15, 23, 42, 0.1);
  background: #0f172a;
  aspect-ratio: 16 / 10;
  cursor: pointer;
}
.hist-card img { width: 100%; height: 100%; object-fit: cover; display: block; }
.hist-dim {
  position: absolute; right: 4px; bottom: 4px;
  padding: 1px 5px; border-radius: 4px;
  background: rgba(0, 0, 0, 0.65); color: #fff; font-size: 10px;
}

.shortcut-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 6px 12px;
  font-size: 11px;
  color: #475569;
}
.shortcut-grid b { color: #0f172a; }

.sc-config-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 8px 14px;
}
.sc-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: #334155;
}
.sc-input {
  min-width: 112px;
  padding: 4px 8px;
  border-radius: 6px;
  border: 1px solid rgba(15, 23, 42, 0.16);
  background: rgba(255, 255, 255, 0.88);
  color: #0f172a;
  font-family: Consolas, monospace;
  font-size: 11px;
  font-weight: 600;
  text-align: center;
  cursor: pointer;
}
.sc-input:hover { border-color: #2563eb; }
.sc-input.recording {
  border-color: #2563eb;
  background: rgba(37, 99, 235, 0.1);
  color: #1d4ed8;
}
.pref-row {
  margin-top: 10px;
  padding-top: 8px;
  border-top: 1px solid rgba(15, 23, 42, 0.08);
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
  color: #334155;
}
</style>
