<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import Layout from '../components/Layout.vue'
import { t } from '../stores/i18n'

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
  saveMode: 'default' | 'ask'
  saveDir: string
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
  saveMode: 'default',
  saveDir: '',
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

async function savePreferences(next: SnipPreferences, toast?: string) {
  try {
    const saved = await invoke<SnipPreferences>('snip_set_preferences', { prefs: next })
    prefs.value = saved
    if (toast) notify(toast)
  } catch (e: any) {
    notify(String(e))
  }
}

async function toggleDoubleClickClose() {
  const next = { ...prefs.value, doubleClickClose: !prefs.value.doubleClickClose }
  await savePreferences(
    next,
    next.doubleClickClose ? t('snip.toastDoubleClickOn') : t('snip.toastDoubleClickOff'),
  )
}

async function setSaveMode(mode: 'default' | 'ask') {
  if (prefs.value.saveMode === mode) return
  const next = { ...prefs.value, saveMode: mode }
  await savePreferences(
    next,
    mode === 'ask' ? t('snip.toastSaveAsk') : t('snip.toastSaveDefault'),
  )
}

async function pickSaveDir() {
  try {
    const dir = await invoke<string | null>('snip_pick_save_dir')
    if (!dir) return
    await savePreferences(
      { ...prefs.value, saveMode: 'default', saveDir: dir },
      t('snip.toastSaveDirUpdated'),
    )
  } catch (e: any) {
    notify(String(e))
  }
}

async function resetSaveDir() {
  await savePreferences({ ...prefs.value, saveDir: '' }, t('snip.toastSaveDirReset'))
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
    notify(t('snip.toastShortcutsSaved'))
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
    notify(t('snip.toastStartFailed', { err: e?.message || String(e) }))
  } finally {
    capturing.value = false
  }
}

async function pasteFromClipboard() {
  try {
    const res = await invoke<ClipboardReadResult>('snip_read_clipboard')
    if (res.kind === 'empty' || !res.content) {
      notify(t('snip.toastClipboardEmpty'))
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
        notify(t('snip.toastPastedImage'))
      }
      img.src = res.content
    } else if (res.kind === 'color') {
      await invoke('snip_create_pin', {
        kind: 'color',
        content: res.content.trim(),
        width: 180,
        height: 120,
      })
      notify(t('snip.toastPastedColor', { val: res.content.trim() }))
    } else {
      await invoke('snip_create_pin', {
        kind: 'text',
        content: res.content,
        width: 320,
        height: 180,
      })
      notify(t('snip.toastPastedText'))
    }
  } catch (e: any) {
    notify(t('snip.toastPasteFailed', { err: e?.message || String(e) }))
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
    notify(t('snip.toastWhiteboardCreated'))
  } catch (e: any) {
    notify(t('snip.toastWhiteboardFailed', { err: e?.message || String(e) }))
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
  notify(t('snip.toastThroughDisabled'))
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
  <Layout :title="t('snip.title')" accent="snip">
    <div class="snip-page">
      <div class="action-grid">
        <button class="hero-btn primary" :disabled="capturing" @click="startCapture">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/>
            <line x1="20" y1="4" x2="8.12" y2="15.88"/>
            <line x1="14.47" y1="14.48" x2="20" y2="20"/>
            <line x1="8.12" y1="8.12" x2="12" y2="12"/>
          </svg>
          <span>{{ capturing ? t('snip.capturing') : t('snip.startCapture') }}</span>
        </button>

        <button class="hero-btn info" @click="pasteFromClipboard">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <path d="M16 4h2a2 2 0 012 2v14a2 2 0 01-2 2H6a2 2 0 01-2-2V6a2 2 0 012-2h2"/>
            <rect x="8" y="2" width="8" height="4" rx="1"/>
          </svg>
          <span>{{ t('snip.pastePin') }}</span>
        </button>

        <button class="hero-btn neutral" @click="createWhiteboard">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
            <rect x="3" y="4" width="18" height="14" rx="2"/>
            <line x1="8" y1="21" x2="16" y2="21"/>
            <line x1="12" y1="18" x2="12" y2="21"/>
          </svg>
          <span>{{ t('snip.newWhiteboard') }}</span>
        </button>
      </div>

      <div v-if="statusMsg" class="status-banner">{{ statusMsg }}</div>

      <!-- 贴图管理 -->
      <section class="panel-section">
        <div class="section-head">
          <h3>{{ t('snip.pinsTitle', { n: pins.length }) }}</h3>
          <div class="head-actions" v-if="pins.length > 0">
            <button class="mini-btn" @click="toggleAllVisible(true)">{{ t('snip.showAll') }}</button>
            <button class="mini-btn" @click="toggleAllVisible(false)">{{ t('snip.hideAll') }}</button>
            <button class="mini-btn" @click="disableAllThrough">{{ t('snip.disableAllThrough') }}</button>
            <button class="mini-btn danger" @click="closeAllPins">{{ t('snip.closeAll') }}</button>
          </div>
        </div>

        <div v-if="pins.length === 0" class="empty-hint">
          {{ t('snip.pinsEmpty') }}
        </div>

        <div v-else class="pin-list">
          <div v-for="pin in pins" :key="pin.id" class="pin-row">
            <div class="pin-meta">
              <span class="pin-tag">{{ pin.kind }}</span>
              <span class="pin-name">{{ pin.summary }}</span>
            </div>
            <div class="pin-ops">
              <button class="mini-btn" :class="{ active: pin.visible }" @click="togglePinVisible(pin)">
                {{ pin.visible ? t('snip.visibleOn') : t('snip.visibleOff') }}
              </button>
              <button class="mini-btn" :class="{ active: pin.clickThrough }" @click="togglePinThrough(pin)">
                {{ pin.clickThrough ? t('snip.throughOn') : t('snip.throughOff') }}
              </button>
              <button class="mini-btn danger" @click="closePin(pin.id)">{{ t('snip.close') }}</button>
            </div>
          </div>
        </div>
      </section>

      <!-- 截图历史 -->
      <section class="panel-section">
        <div class="section-head">
          <h3>{{ t('snip.historyTitle', { n: history.length }) }}</h3>
          <button v-if="history.length > 0" class="mini-btn danger" @click="clearHistory">{{ t('snip.clear') }}</button>
        </div>
        <div v-if="history.length === 0" class="empty-hint">
          {{ t('snip.historyEmpty') }}
        </div>
        <div v-else class="history-grid">
          <div
            v-for="item in history"
            :key="item.id"
            class="hist-card"
            v-tip="t('snip.historyCardTip')"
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
          <h3>{{ t('snip.shortcutsTitle') }}</h3>
          <button class="mini-btn" @click="resetShortcuts">{{ t('snip.resetDefault') }}</button>
        </div>
        <div class="sc-config-grid">
          <div class="sc-row">
            <span>{{ t('snip.scCapture') }}</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'capture' }"
              @click="recordingKey = 'capture'"
              @keydown="recordingKey === 'capture' && onShortcutKeyDown('capture', $event)"
              @blur="recordingKey === 'capture' && (recordingKey = null)"
            >
              {{ recordingKey === 'capture' ? t('snip.pressKey') : (shortcuts.capture || t('snip.unset')) }}
            </button>
          </div>
          <div class="sc-row">
            <span>{{ t('snip.scPaste') }}</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'paste' }"
              @click="recordingKey = 'paste'"
              @keydown="recordingKey === 'paste' && onShortcutKeyDown('paste', $event)"
              @blur="recordingKey === 'paste' && (recordingKey = null)"
            >
              {{ recordingKey === 'paste' ? t('snip.pressKey') : (shortcuts.paste || t('snip.unset')) }}
            </button>
          </div>
          <div class="sc-row">
            <span>{{ t('snip.scTogglePins') }}</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'togglePins' }"
              @click="recordingKey = 'togglePins'"
              @keydown="recordingKey === 'togglePins' && onShortcutKeyDown('togglePins', $event)"
              @blur="recordingKey === 'togglePins' && (recordingKey = null)"
            >
              {{ recordingKey === 'togglePins' ? t('snip.pressKey') : (shortcuts.togglePins || t('snip.unset')) }}
            </button>
          </div>
          <div class="sc-row">
            <span>{{ t('snip.scDisableThrough') }}</span>
            <button
              class="sc-input"
              :class="{ recording: recordingKey === 'disableThrough' }"
              @click="recordingKey = 'disableThrough'"
              @keydown="recordingKey === 'disableThrough' && onShortcutKeyDown('disableThrough', $event)"
              @blur="recordingKey === 'disableThrough' && (recordingKey = null)"
            >
              {{ recordingKey === 'disableThrough' ? t('snip.pressKey') : (shortcuts.disableThrough || t('snip.unset')) }}
            </button>
          </div>
        </div>
        <div class="pref-row">
          <span>{{ t('snip.doubleClickClose') }}</span>
          <button
            class="mini-btn"
            :class="{ active: prefs.doubleClickClose }"
            @click="toggleDoubleClickClose"
          >
            {{ prefs.doubleClickClose ? t('snip.enabled') : t('snip.disabled') }}
          </button>
        </div>
        <div class="pref-row">
          <span>{{ t('snip.saveMode') }}</span>
          <div class="pref-actions">
            <button
              class="mini-btn"
              :class="{ active: prefs.saveMode !== 'ask' }"
              @click="setSaveMode('default')"
            >
              {{ t('snip.saveModeDefault') }}
            </button>
            <button
              class="mini-btn"
              :class="{ active: prefs.saveMode === 'ask' }"
              @click="setSaveMode('ask')"
            >
              {{ t('snip.saveModeAsk') }}
            </button>
          </div>
        </div>
        <div v-if="prefs.saveMode !== 'ask'" class="pref-row pref-path-row">
          <span class="pref-path-text" :title="prefs.saveDir || t('snip.systemDesktop')">
            {{ t('snip.defaultDirLabel', { dir: prefs.saveDir || t('snip.systemDesktopDefault') }) }}
          </span>
          <div class="pref-actions">
            <button class="mini-btn" @click="pickSaveDir">{{ t('snip.pickDir') }}</button>
            <button v-if="prefs.saveDir" class="mini-btn" @click="resetSaveDir">{{ t('snip.resetDesktop') }}</button>
          </div>
        </div>
      </section>

      <!-- 快捷键速查 -->
      <section class="panel-section">
        <div class="section-head"><h3>{{ t('snip.guideTitle') }}</h3></div>
        <div class="shortcut-grid">
          <div><b>{{ shortcuts.capture || t('snip.unset') }}</b> {{ t('snip.scCapture') }}</div>
          <div><b>{{ shortcuts.paste || t('snip.unset') }}</b> {{ t('snip.scPaste') }}</div>
          <div><b>{{ shortcuts.togglePins || t('snip.unset') }}</b> {{ t('snip.scTogglePins') }}</div>
          <div><b>{{ shortcuts.disableThrough || t('snip.unset') }}</b> {{ t('snip.scDisableThrough') }}</div>
          <div><b>Tab</b> {{ t('snip.guideTab') }}</div>
          <div><b>C / Shift</b> {{ t('snip.guideColor') }}</div>
          <div><b>{{ t('snip.guideMoveKey') }}</b> {{ t('snip.guideMove') }}</div>
          <div><b>, / .</b> {{ t('snip.guideReplay') }}</div>
          <div><b>Ctrl+T / C / S</b> {{ t('snip.guideActions') }}</div>
          <div><b>Ctrl+Z / Y</b> {{ t('snip.guideUndo') }}</div>
          <div><b>{{ t('snip.guidePinTransformKey') }}</b> {{ t('snip.guidePinTransform') }}</div>
          <div><b>{{ t('snip.guidePinToolsKey') }}</b> {{ t('snip.guidePinTools') }}</div>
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
  padding: 11px 12px;
  border-radius: 10px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-top-color: rgba(255, 255, 255, 0.88);
  border-left-color: rgba(255, 255, 255, 0.88);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  box-shadow: var(--bevel-shadow);
  transition: transform 0.18s var(--bevel-ease), box-shadow 0.18s var(--bevel-ease), filter 0.18s var(--bevel-ease), opacity 0.18s;
}
.hero-btn:hover:not(:disabled) {
  transform: translate(-1px, -1px);
  box-shadow: var(--bevel-shadow-hover);
}
.hero-btn:active:not(:disabled) {
  transform: translate(0.5px, 0.5px);
  box-shadow: var(--bevel-shadow-active);
}
.hero-btn:disabled { opacity: 0.6; cursor: not-allowed; transform: none; }

.hero-btn.primary {
  background: var(--surface-accent-grad, linear-gradient(135deg, #56B8EE 0%, #2D9CDB 100%));
  color: #fff;
  border-color: rgba(19, 108, 163, 0.36);
  border-top-color: rgba(255, 255, 255, 0.42);
  border-left-color: rgba(255, 255, 255, 0.42);
  box-shadow:
    3px 3px 9px rgba(45, 156, 219, 0.28),
    inset 1px 1px 2px rgba(255, 255, 255, 0.42),
    inset -1px -1px 0 rgba(0, 0, 0, 0.12);
}
.hero-btn.primary:hover:not(:disabled) {
  filter: brightness(1.06);
  box-shadow:
    4px 4px 14px rgba(45, 156, 219, 0.42),
    inset 1px 1px 2px rgba(255, 255, 255, 0.5),
    inset -1px -1px 0 rgba(0, 0, 0, 0.1);
}
.hero-btn.primary:active:not(:disabled) {
  filter: brightness(0.94);
  box-shadow:
    inset 2px 2px 6px rgba(13, 71, 108, 0.38),
    inset -1px -1px 1px rgba(255, 255, 255, 0.25);
}

.hero-btn.info {
  background: linear-gradient(135deg, #34D399 0%, #0D9488 100%);
  color: #fff;
  border-color: rgba(13, 148, 136, 0.36);
  border-top-color: rgba(255, 255, 255, 0.42);
  border-left-color: rgba(255, 255, 255, 0.42);
  box-shadow:
    3px 3px 9px rgba(13, 148, 136, 0.26),
    inset 1px 1px 2px rgba(255, 255, 255, 0.42),
    inset -1px -1px 0 rgba(0, 0, 0, 0.12);
}
.hero-btn.info:hover:not(:disabled) {
  filter: brightness(1.06);
  box-shadow:
    4px 4px 14px rgba(13, 148, 136, 0.4),
    inset 1px 1px 2px rgba(255, 255, 255, 0.5),
    inset -1px -1px 0 rgba(0, 0, 0, 0.1);
}
.hero-btn.info:active:not(:disabled) {
  filter: brightness(0.94);
  box-shadow:
    inset 2px 2px 6px rgba(6, 78, 59, 0.38),
    inset -1px -1px 1px rgba(255, 255, 255, 0.25);
}

.hero-btn.neutral {
  background: var(--surface-grad);
  color: #1e293b;
}
.hero-btn.neutral:hover:not(:disabled) {
  background: var(--surface-grad-hover);
}
.hero-btn.neutral:active:not(:disabled) {
  background: var(--surface-grad-active);
}

.status-banner {
  padding: 7px 12px;
  border-radius: 9px;
  background: var(--surface-accent-bg, rgba(45, 156, 219, 0.13));
  border: 1px solid rgba(45, 156, 219, 0.24);
  box-shadow: inset 1px 1px 3px rgba(45, 156, 219, 0.12), inset -1px -1px 0 rgba(255, 255, 255, 0.55);
  color: #0369a1;
  font-size: 12px;
  font-weight: 500;
}

.panel-section {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.82) 0%, rgba(235, 243, 250, 0.72) 100%);
  border: 1px solid rgba(15, 23, 42, 0.08);
  border-top-color: rgba(255, 255, 255, 0.92);
  border-left-color: rgba(255, 255, 255, 0.92);
  border-radius: 12px;
  padding: 11px 13px;
  box-shadow: var(--bevel-shadow);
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
.head-actions { display: flex; gap: 6px; flex-wrap: wrap; }

.mini-btn {
  padding: 4px 9px;
  border-radius: 7px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.9);
  background: var(--surface-grad);
  color: #334155;
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  box-shadow:
    2px 2px 5px rgba(0, 0, 0, 0.08),
    inset 1px 1px 1px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
  transition: transform 0.16s var(--bevel-ease), box-shadow 0.16s var(--bevel-ease), background 0.16s, color 0.16s;
}
.mini-btn:hover {
  transform: translate(-1px, -1px);
  background: var(--surface-grad-hover);
  color: #0284c7;
  box-shadow: var(--bevel-shadow-hover);
}
.mini-btn:active {
  transform: translate(0.5px, 0.5px);
  background: var(--surface-grad-active);
  box-shadow: var(--bevel-shadow-active);
}
.mini-btn.active {
  background: var(--surface-accent-grad, linear-gradient(135deg, #56B8EE 0%, #2D9CDB 100%));
  color: #fff;
  border-color: rgba(19, 108, 163, 0.38);
  border-top-color: rgba(255, 255, 255, 0.42);
  border-left-color: rgba(255, 255, 255, 0.42);
  box-shadow:
    2px 2px 7px rgba(45, 156, 219, 0.3),
    inset 1px 1px 1px rgba(255, 255, 255, 0.4),
    inset -1px -1px 0 rgba(0, 0, 0, 0.12);
}
.mini-btn.active:hover {
  color: #fff;
  filter: brightness(1.06);
}
.mini-btn.danger:hover {
  background: linear-gradient(135deg, #fff5f5 0%, #fee2e2 100%);
  color: #dc2626;
  border-color: rgba(239, 68, 68, 0.3);
}

.empty-hint { font-size: 12px; color: #64748b; line-height: 1.5; }

.pin-list { display: flex; flex-direction: column; gap: 6px; }
.pin-row {
  display: flex; align-items: center; justify-content: space-between; gap: 8px;
  padding: 7px 9px; border-radius: 8px;
  background: var(--surface-grad);
  border: 1px solid rgba(15, 23, 42, 0.06);
  border-top-color: rgba(255, 255, 255, 0.92);
  border-left-color: rgba(255, 255, 255, 0.92);
  box-shadow:
    2px 2px 6px rgba(0, 0, 0, 0.06),
    inset 1px 1px 2px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
}
.pin-meta { display: flex; align-items: center; gap: 6px; min-width: 0; }
.pin-tag {
  font-size: 10px; text-transform: uppercase; padding: 1px 6px; border-radius: 5px;
  background: rgba(45, 156, 219, 0.14); color: #0284c7; font-weight: 600;
  box-shadow: inset 1px 1px 1px rgba(255, 255, 255, 0.65);
}
.pin-name { font-size: 12px; color: #1e293b; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pin-ops { display: flex; gap: 5px; flex-shrink: 0; }

.history-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 8px;
}
.hist-card {
  position: relative;
  border-radius: 8px;
  overflow: hidden;
  border: 1px solid rgba(15, 23, 42, 0.1);
  border-top-color: rgba(255, 255, 255, 0.85);
  border-left-color: rgba(255, 255, 255, 0.85);
  background: #0f172a;
  aspect-ratio: 16 / 10;
  cursor: pointer;
  box-shadow: var(--bevel-shadow);
  transition: transform 0.16s var(--bevel-ease), box-shadow 0.16s var(--bevel-ease), border-color 0.16s;
}
.hist-card:hover {
  transform: translate(-1px, -1px);
  border-color: rgba(45, 156, 219, 0.55);
  box-shadow: var(--bevel-shadow-hover);
}
.hist-card:active {
  transform: translate(0.5px, 0.5px);
  box-shadow: var(--bevel-shadow-active);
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
  padding: 4px 9px;
  border-radius: 7px;
  border: 1px solid rgba(15, 23, 42, 0.12);
  border-top-color: rgba(255, 255, 255, 0.92);
  border-left-color: rgba(255, 255, 255, 0.92);
  background: var(--surface-grad);
  color: #0f172a;
  font-family: Consolas, monospace;
  font-size: 11px;
  font-weight: 600;
  text-align: center;
  cursor: pointer;
  box-shadow:
    2px 2px 5px rgba(0, 0, 0, 0.08),
    inset 1px 1px 1px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
  transition: transform 0.16s var(--bevel-ease), box-shadow 0.16s var(--bevel-ease), border-color 0.16s;
}
.sc-input:hover {
  transform: translate(-1px, -1px);
  border-color: #2D9CDB;
  box-shadow: var(--bevel-shadow-hover);
}
.sc-input.recording {
  transform: translate(0.5px, 0.5px);
  border-color: #2D9CDB;
  background: rgba(45, 156, 219, 0.14);
  color: #0369a1;
  box-shadow: var(--bevel-shadow-active);
}
.pref-row {
  margin-top: 10px;
  padding-top: 8px;
  border-top: 1px solid rgba(15, 23, 42, 0.08);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: #334155;
}
.pref-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}
.pref-path-row {
  margin-top: 8px;
  padding-top: 8px;
}
.pref-path-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11.5px;
  color: #475569;
}
</style>

<!-- 液态磨砂玻璃主题（非 scoped，确保 html[data-theme="glass"] 100% 命中） -->
<style>
html[data-theme="glass"] .snip-page {
  background: transparent !important;
}

html[data-theme="glass"] .snip-page .panel-section {
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.54) 0%,
    rgba(255, 255, 255, 0.3) 100%
  );
  backdrop-filter: blur(28px) saturate(200%);
  -webkit-backdrop-filter: blur(28px) saturate(200%);
  border: 1px solid rgba(255, 255, 255, 0.72);
  border-top-color: rgba(255, 255, 255, 0.95);
  border-left-color: rgba(255, 255, 255, 0.88);
  border-radius: 14px;
  box-shadow:
    0 8px 28px rgba(45, 40, 90, 0.08),
    0 2px 6px rgba(45, 40, 90, 0.04),
    inset 0 1.5px 1px rgba(255, 255, 255, 0.95),
    inset 0 -1px 1px rgba(255, 255, 255, 0.32);
}

html[data-theme="glass"] .snip-page .hero-btn.neutral,
html[data-theme="glass"] .snip-page .mini-btn,
html[data-theme="glass"] .snip-page .sc-input {
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.68) 0%,
    rgba(255, 255, 255, 0.42) 100%
  );
  backdrop-filter: blur(16px) saturate(180%);
  -webkit-backdrop-filter: blur(16px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.8);
  border-top-color: rgba(255, 255, 255, 0.95);
  border-left-color: rgba(255, 255, 255, 0.9);
  box-shadow:
    0 3px 10px rgba(31, 38, 68, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.92);
}

html[data-theme="glass"] .snip-page .hero-btn.neutral:hover:not(:disabled),
html[data-theme="glass"] .snip-page .mini-btn:hover,
html[data-theme="glass"] .snip-page .sc-input:hover {
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.86) 0%,
    rgba(255, 255, 255, 0.6) 100%
  );
  transform: translateY(-1px);
  box-shadow:
    0 6px 16px rgba(31, 38, 68, 0.09),
    inset 0 1px 0 rgba(255, 255, 255, 0.98);
}

html[data-theme="glass"] .snip-page .hero-btn.neutral:active:not(:disabled),
html[data-theme="glass"] .snip-page .mini-btn:active {
  transform: scale(0.98);
  box-shadow: inset 0 1px 3px rgba(31, 38, 68, 0.12);
}

html[data-theme="glass"] .snip-page .hero-btn.primary,
html[data-theme="glass"] .snip-page .mini-btn.active {
  background: var(--surface-accent-grad, linear-gradient(135deg, #56B8EE 0%, #2D9CDB 100%));
  border-color: rgba(255, 255, 255, 0.48);
  border-top-color: rgba(255, 255, 255, 0.65);
  color: #fff;
  box-shadow:
    0 4px 14px rgba(45, 156, 219, 0.34),
    inset 0 1px 1px rgba(255, 255, 255, 0.52);
}

html[data-theme="glass"] .snip-page .hero-btn.info {
  background: linear-gradient(135deg, rgba(52, 211, 153, 0.92) 0%, rgba(13, 148, 136, 0.92) 100%);
  backdrop-filter: blur(12px);
  -webkit-backdrop-filter: blur(12px);
  border-color: rgba(255, 255, 255, 0.48);
  border-top-color: rgba(255, 255, 255, 0.65);
  color: #fff;
  box-shadow:
    0 4px 14px rgba(13, 148, 136, 0.3),
    inset 0 1px 1px rgba(255, 255, 255, 0.52);
}

html[data-theme="glass"] .snip-page .mini-btn.danger:hover {
  background: linear-gradient(145deg, rgba(254, 226, 226, 0.88) 0%, rgba(254, 202, 202, 0.68) 100%);
  color: #dc2626;
  border-color: rgba(239, 68, 68, 0.38);
}

html[data-theme="glass"] .snip-page .sc-input.recording {
  background: rgba(45, 156, 219, 0.16);
  border-color: #2D9CDB;
  color: #0369a1;
  box-shadow:
    0 0 0 3px rgba(45, 156, 219, 0.16),
    inset 0 1px 2px rgba(31, 38, 68, 0.08);
}

html[data-theme="glass"] .snip-page .pin-row {
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.62) 0%,
    rgba(255, 255, 255, 0.36) 100%
  );
  backdrop-filter: blur(18px) saturate(180%);
  -webkit-backdrop-filter: blur(18px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.78);
  border-top-color: rgba(255, 255, 255, 0.92);
  box-shadow:
    0 3px 10px rgba(45, 40, 90, 0.05),
    inset 0 1px 0 rgba(255, 255, 255, 0.9);
}

html[data-theme="glass"] .snip-page .status-banner {
  background: rgba(45, 156, 219, 0.14);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  border: 1px solid rgba(255, 255, 255, 0.65);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.75);
}

html[data-theme="glass"] .snip-page .hist-card {
  border: 1px solid rgba(255, 255, 255, 0.8);
  box-shadow:
    0 4px 14px rgba(31, 38, 68, 0.08),
    inset 0 1px 0 rgba(255, 255, 255, 0.85);
}

html[data-theme="glass"] .snip-page .pref-row {
  border-top-color: rgba(130, 138, 170, 0.16);
}
</style>
