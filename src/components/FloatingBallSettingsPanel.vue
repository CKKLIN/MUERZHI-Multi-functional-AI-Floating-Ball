// src/components/FloatingBallSettingsPanel.vue
// 悬浮球专属设置面板 —— 复用 AiSettingsPanel 的 CSS 变量与 .settings-group/.setting-row/.toggle-btn 结构
<script setup lang="ts">
import { ref, onMounted } from 'vue'
import type { BallMenuKey, FloatingBallSettings, AppLocale } from '../env.d.ts'
import { t } from '../stores/i18n'

const visible = ref(true)
const alwaysOnTop = ref(true)
const openAtLogin = ref(false)
const locale = ref<AppLocale>('zh')
const menuItems = ref<Record<BallMenuKey, boolean>>({
  record: true, ai: true, todo: true, tools: true, settings: true,
})
const loading = ref(true)

/** 悬浮球菜单开关清单（key 与主进程 MENU_CATALOG / 设置 menuItems 一致）；label 走 i18n */
const BALL_MENUS: { key: BallMenuKey; labelKey: string }[] = [
  { key: 'record', labelKey: 'ball.menu.record' },
  { key: 'ai', labelKey: 'ball.menu.ai' },
  { key: 'todo', labelKey: 'ball.menu.todo' },
  { key: 'tools', labelKey: 'ball.menu.tools' },
  { key: 'settings', labelKey: 'ball.menu.settings' },
]

async function loadSettings() {
  try {
    const s = await window.muerzhiAPI.getFloatingBallSettings()
    visible.value = s.visible
    alwaysOnTop.value = s.alwaysOnTop
    openAtLogin.value = s.openAtLogin
    locale.value = s.locale ?? 'zh'
    menuItems.value = s.menuItems
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] loadSettings error:', e)
  }
  loading.value = false
}

// 切换语言：经悬浮球设置落盘（locale 是全局偏好唯一真源）+ 主进程广播，各窗口 store 即时切换
async function setLocale(l: AppLocale) {
  if (l === locale.value) return
  const prev = locale.value
  locale.value = l
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ locale: l })
    locale.value = s.locale
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] setLocale error:', e)
    locale.value = prev
  }
}

// 切换显示/隐藏：乐观更新，失败回滚
async function toggleVisible() {
  const prev = visible.value
  visible.value = !prev
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ visible: visible.value })
    visible.value = s.visible
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] toggleVisible error:', e)
    visible.value = prev
  }
}

async function toggleAlwaysOnTop() {
  const prev = alwaysOnTop.value
  alwaysOnTop.value = !prev
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ alwaysOnTop: alwaysOnTop.value })
    alwaysOnTop.value = s.alwaysOnTop
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] toggleAlwaysOnTop error:', e)
    alwaysOnTop.value = prev
  }
}

async function toggleOpenAtLogin() {
  const prev = openAtLogin.value
  openAtLogin.value = !prev
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ openAtLogin: openAtLogin.value })
    openAtLogin.value = s.openAtLogin
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] toggleOpenAtLogin error:', e)
    openAtLogin.value = prev
  }
}

// 切换某个菜单项显隐：乐观更新 + 失败回滚。
// 注意：传 spread 后的纯对象副本，不能直接传 menuItems.value——它是 Vue 的 reactive Proxy，
// 走 ipcRenderer 结构化克隆会报 "An object could not be cloned"，IPC reject 导致按钮回滚（看似点了没反应）。
async function toggleMenuItem(key: BallMenuKey) {
  const prev = { ...menuItems.value }
  menuItems.value = { ...menuItems.value, [key]: !menuItems.value[key] }
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ menuItems: { ...menuItems.value } })
    menuItems.value = s.menuItems
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] toggleMenuItem error:', e)
    menuItems.value = prev
  }
}

async function resetPosition() {
  try {
    await window.muerzhiAPI.resetFloatingBallPosition()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] resetPosition error:', e)
  }
}

// 关于卡：整卡可点，跳转 GitHub 仓库主页（经 open-external 走系统浏览器）
const REPO_URL = 'https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball'

function openRepo() {
  window.muerzhiAPI.openExternal(REPO_URL).catch((e) => {
    console.error('[FloatingBallSettingsPanel] openRepo error:', e)
  })
}

onMounted(loadSettings)
</script>

<template>
  <div class="fb-settings-panel">
    <div class="settings-body">
      <div class="settings-group">
        <div class="group-header">{{ t('settings.group.ball') }}</div>
        <div class="settings-section">
          <div class="setting-row">
            <div class="row-text">
              <div class="row-label">{{ t('settings.ball.show') }}</div>
              <div class="row-desc">{{ t('settings.ball.showDesc') }}</div>
            </div>
            <button class="toggle-btn" :class="{ on: visible }" @click="toggleVisible">
              <span class="toggle-knob"></span>
            </button>
          </div>
          <div class="setting-row">
            <div class="row-text">
              <div class="row-label">{{ t('settings.ball.alwaysOnTop') }}</div>
              <div class="row-desc">{{ t('settings.ball.alwaysOnTopDesc') }}</div>
            </div>
            <button class="toggle-btn" :class="{ on: alwaysOnTop }" @click="toggleAlwaysOnTop">
              <span class="toggle-knob"></span>
            </button>
          </div>
          <div class="setting-row">
            <div class="row-text">
              <div class="row-label">{{ t('settings.ball.resetPos') }}</div>
              <div class="row-desc">{{ t('settings.ball.resetPosDesc') }}</div>
            </div>
            <button class="reset-btn" @click="resetPosition">{{ t('common.reset') }}</button>
          </div>
        </div>
      </div>

      <div class="settings-group">
        <div class="group-header">{{ t('settings.group.menu') }}</div>
        <div class="settings-section">
          <div class="menu-chips">
            <button
              v-for="m in BALL_MENUS"
              :key="m.key"
              class="menu-chip"
              :class="[{ on: menuItems[m.key] }, 'menu-chip-' + m.key]"
              @click="toggleMenuItem(m.key)"
            >
              {{ t(m.labelKey) }}
            </button>
          </div>
        </div>
      </div>

      <div class="settings-group">
        <div class="group-header">{{ t('settings.group.language') }}</div>
        <div class="settings-section">
          <div class="setting-row">
            <div class="row-text">
              <div class="row-label">{{ t('settings.language.label') }}</div>
              <div class="row-desc">{{ t('settings.language.desc') }}</div>
            </div>
            <div class="lang-switcher">
              <button
                class="lang-btn"
                :class="{ on: locale === 'zh' }"
                @click="setLocale('zh')"
              >中</button>
              <button
                class="lang-btn"
                :class="{ on: locale === 'en' }"
                @click="setLocale('en')"
              >EN</button>
            </div>
          </div>
        </div>
      </div>

      <div class="settings-group">
        <div class="group-header">{{ t('settings.group.system') }}</div>
        <div class="settings-section">
          <div class="setting-row">
            <div class="row-text">
              <div class="row-label">{{ t('settings.system.openAtLogin') }}</div>
              <div class="row-desc">{{ t('settings.system.openAtLoginDesc') }}</div>
            </div>
            <button class="toggle-btn" :class="{ on: openAtLogin }" @click="toggleOpenAtLogin">
              <span class="toggle-knob"></span>
            </button>
          </div>
        </div>
      </div>

      <div class="settings-group">
        <div class="group-header">{{ t('settings.group.about') }}</div>
        <div class="settings-section">
          <div class="about-card" @click="openRepo" v-tip="REPO_URL">
            <div class="about-github">
              <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
                <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/>
              </svg>
            </div>
            <div class="row-text">
              <div class="row-label">{{ t('settings.about.appName') }}</div>
              <div class="row-desc">{{ t('settings.about.desc') }}</div>
              <div class="row-desc author-line">{{ t('settings.about.author') }}</div>
            </div>
            <span class="about-link">{{ t('settings.about.github') }} ↗</span>
          </div>
        </div>
      </div>

      <div class="settings-group" v-if="loading">
        <div class="loading-row">
          <span class="loading-dot"></span>
          <span>{{ t('common.loading') }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 悬浮球专属设置面板
   主题色取悬浮球自身的品牌靛蓝（floating-ball.ts 的 #4a6cf7 / #4e5cd4）。
   3D 立体感参考「录屏窗口」的 RecordingControls.vue，统一手法：
   135deg 斜切渐变（左上受光）+ 方向性描边（上/左亮、下/右暗）+
   左上内高光 + 右下内阴影 + 外投影；
   hover 向左上浮起 translate(-1px,-1px)，按下向右下凹陷 translate(1px,1px)+inset。 */
.fb-settings-panel {
  /* 悬浮球设置主题色 = 薰衣草紫，映射到全局 --surface-accent*；
     壳层(.settings-section/.group-header/.toggle-btn/.menu-chip)已在全局 style.css 定义 */
  --accent: #8B79AD;
  --accent-hover: #AA99C9;
  --accent-bg: rgba(139, 121, 173, 0.13);
  --surface-accent: #8B79AD;
  --surface-accent-grad: linear-gradient(135deg, #AA99C9 0%, #8B79AD 100%);
  --surface-accent-glow: rgba(139, 121, 173, 0.32);
  --surface-accent-bg: rgba(139, 121, 173, 0.13);

  display: flex;
  flex-direction: column;
  height: 100%;
  flex: 1;
  min-height: 0;
  /* 页面底与录屏工具条同款灰渐变，衬托白色卡片/按钮浮起 */
  background: linear-gradient(180deg, #f0f0f4 0%, #e4e4ea 100%);
  animation: fbFadeIn 0.18s ease;
}

.settings-body {
  overflow-y: auto;
  flex: 1;
  min-height: 0;
  padding: 16px 20px 24px;
}

/* 壳层(.settings-group/.group-header/.settings-section/.setting-row/.row-text/.row-desc/.menu-chip/.toggle-btn/.toggle-knob/.loading-*)已在全局 style.css 定义，本组件不再重复。 */

/* 重置位置按钮：白色斜切按钮（同录屏「停止」按钮），按下凹陷 */
.reset-btn {
  flex-shrink: 0;
  padding: 5px 14px;
  font-size: 12px;
  font-weight: 500;
  border-radius: 8px;
  border: 1px solid rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  background: var(--surface-grad);
  color: var(--text-secondary);
  cursor: pointer;
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.5);
  transition: all 0.2s var(--bevel-ease);
  box-shadow: var(--bevel-shadow);
}
.reset-btn:hover {
  border-top-color: rgba(255, 255, 255, 0.95);
  background: var(--surface-grad-hover);
  color: var(--text-primary);
  transform: translate(-1px, -1px);
  box-shadow: var(--bevel-shadow-hover);
}
.reset-btn:active {
  background: var(--surface-grad-active);
  border-color: rgba(175, 175, 190, 0.5);
  border-top-color: rgba(190, 190, 205, 0.6);
  transform: translate(1px, 1px);
  box-shadow: var(--bevel-shadow-active);
}

/* 页面加载动画（loading-row/dot 已在全局） */
@keyframes fbFadeIn {
  from { opacity: 0; transform: translateY(4px); }
  to { opacity: 1; transform: translateY(0); }
}

/* 语言切换：两个胶囊按钮，选中态用品牌靛蓝实底 */
.lang-switcher {
  display: flex;
  gap: 6px;
  flex-shrink: 0;
}
.lang-btn {
  min-width: 40px;
  padding: 5px 10px;
  font-size: 12px;
  font-weight: 600;
  border-radius: 8px;
  border: 1px solid rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  background: var(--surface-grad);
  color: var(--text-secondary);
  cursor: pointer;
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.5);
  box-shadow: var(--bevel-shadow);
  transition: all 0.2s var(--bevel-ease);
}
.lang-btn:hover {
  background: var(--surface-grad-hover);
  color: var(--text-primary);
  transform: translate(-1px, -1px);
}
.lang-btn.on {
  background: var(--surface-accent-grad);
  color: #fff;
  border-color: rgba(255, 255, 255, 0.4);
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
  box-shadow: var(--surface-accent-glow);
}

/* 关于/作者卡：整卡可点跳转 GitHub，立体手法与 reset-btn 同源 */
.about-card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-radius: 10px;
  border: 1px solid rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  background: var(--surface-grad);
  cursor: pointer;
  user-select: none;
  transition: all 0.2s var(--bevel-ease);
  box-shadow: var(--bevel-shadow);
}
.about-card:hover {
  background: var(--surface-grad-hover);
  transform: translate(-1px, -1px);
  box-shadow: var(--bevel-shadow-hover);
}
.about-card:active {
  background: var(--surface-grad-active);
  border-color: rgba(175, 175, 190, 0.5);
  border-top-color: rgba(190, 190, 205, 0.6);
  transform: translate(1px, 1px);
  box-shadow: var(--bevel-shadow-active);
}
.about-github {
  flex-shrink: 0;
  width: 38px;
  height: 38px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 10px;
  color: #fff;
  background: var(--surface-accent-grad);
  box-shadow: var(--surface-accent-glow);
}
.about-card .row-text {
  flex: 1;
  min-width: 0;
}
.author-line {
  color: var(--surface-accent);
  font-weight: 600;
  margin-top: 2px;
}
.about-link {
  flex-shrink: 0;
  font-size: 11px;
  font-weight: 600;
  color: var(--surface-accent);
  white-space: nowrap;
}
</style>
