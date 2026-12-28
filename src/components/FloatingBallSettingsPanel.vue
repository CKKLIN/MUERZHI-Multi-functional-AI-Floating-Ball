// src/components/FloatingBallSettingsPanel.vue
// 悬浮球专属设置面板 —— 复用 AiSettingsPanel 的 CSS 变量与 .settings-group/.setting-row/.toggle-btn 结构
<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import type { BallMenuKey, AppLocale, AppTheme, MobileBridgeStatus } from '../env.d.ts'
import { t } from '../stores/i18n'
import { getTheme, setLocalTheme } from '../stores/theme'

const visible = ref(true)
const alwaysOnTop = ref(true)
const openAtLogin = ref(false)
const locale = ref<AppLocale>('zh')
const theme = ref<AppTheme>(getTheme())
const ballBorderRadius = ref(50)
const appVersion = ref('')
const menuItems = ref<Record<BallMenuKey, boolean>>({
  record: true, snip: true, ai: true, todo: true, tools: true, settings: true,
})
const loading = ref(true)
const mobileStatus = ref<MobileBridgeStatus | null>(null)
const mobilePortInput = ref(60020)
const mobileTunnelMode = ref<'named' | 'quick'>('named')
const mobileTunnelTokenInput = ref('')
const mobileFixedUrlInput = ref('')
const mobileBusy = ref(false)
const tokenCopied = ref(false)
const urlCopied = ref(false)
const allCopied = ref(false)
const showToken = ref(false)
const showTunnelGuide = ref(false)
const installingTunnel = ref(false)
let tunnelPollTimer: ReturnType<typeof setInterval> | null = null

/** 悬浮球菜单开关清单（key 与主进程 MENU_CATALOG / 设置 menuItems 一致）；label 走 i18n */
const BALL_MENUS: { key: BallMenuKey; labelKey: string }[] = [
  { key: 'record', labelKey: 'ball.menu.record' },
  { key: 'snip', labelKey: 'ball.menu.snip' },
  { key: 'ai', labelKey: 'ball.menu.ai' },
  { key: 'todo', labelKey: 'ball.menu.todo' },
  { key: 'tools', labelKey: 'ball.menu.tools' },
  { key: 'settings', labelKey: 'ball.menu.settings' },
]

async function loadSettings() {
  try {
    const [s, ver, mb] = await Promise.all([
      window.muerzhiAPI.getFloatingBallSettings(),
      window.muerzhiAPI.getAppVersion().catch(() => ''),
      window.muerzhiAPI.mobileBridgeGetStatus().catch(() => null),
    ])
    if (ver) appVersion.value = ver
    if (mb) {
      mobileStatus.value = mb
      mobilePortInput.value = mb.port
      mobileTunnelMode.value = mb.tunnelMode === 'quick' ? 'quick' : 'named'
      mobileTunnelTokenInput.value = mb.tunnelToken || ''
      mobileFixedUrlInput.value = mb.fixedUrl || ''
      ensureTunnelPolling()
    }
    visible.value = s.visible
    alwaysOnTop.value = s.alwaysOnTop
    openAtLogin.value = s.openAtLogin
    locale.value = s.locale ?? 'zh'
    theme.value = s.theme === 'classic' ? 'classic' : 'glass'
    setLocalTheme(theme.value)
    ballBorderRadius.value = typeof s.ballBorderRadius === 'number' ? Math.round(s.ballBorderRadius) : 50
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

async function setTheme(nextTheme: AppTheme) {
  if (nextTheme === theme.value) return
  const prev = theme.value
  theme.value = nextTheme
  setLocalTheme(nextTheme)
  try {
    const s = await window.muerzhiAPI.setFloatingBallSettings({ theme: nextTheme })
    const resolved: AppTheme = s.theme === 'classic' ? 'classic' : 'glass'
    theme.value = resolved
    setLocalTheme(resolved)
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] setTheme error:', e)
    theme.value = prev
    setLocalTheme(prev)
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

let radiusTimer: ReturnType<typeof setTimeout> | null = null
function pushBorderRadius(val: number) {
  const patch: Record<string, unknown> = { ballBorderRadius: val }
  if (!visible.value) {
    visible.value = true
    patch.visible = true
  }
  window.muerzhiAPI.setFloatingBallSettings(patch).catch((e) => {
    console.error('[FloatingBallSettingsPanel] setBorderRadius error:', e)
  })
}

function onBorderRadiusInput(e: Event) {
  const val = Math.max(0, Math.min(50, Number((e.target as HTMLInputElement).value)))
  ballBorderRadius.value = val
  if (!radiusTimer) {
    radiusTimer = setTimeout(() => {
      radiusTimer = null
      pushBorderRadius(ballBorderRadius.value)
    }, 45)
  }
}

function onBorderRadiusCommit() {
  if (radiusTimer) {
    clearTimeout(radiusTimer)
    radiusTimer = null
  }
  pushBorderRadius(ballBorderRadius.value)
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

function stopTunnelPolling() {
  if (tunnelPollTimer) {
    clearInterval(tunnelPollTimer)
    tunnelPollTimer = null
  }
}

function ensureTunnelPolling() {
  const s = mobileStatus.value
  if (s && s.running && s.tunnelRunning && !s.publicUrl) {
    if (!tunnelPollTimer) {
      tunnelPollTimer = setInterval(async () => {
        try {
          const next = await window.muerzhiAPI.mobileBridgeGetStatus()
          mobileStatus.value = next
          if (!next.running || !next.tunnelRunning || next.publicUrl) {
            stopTunnelPolling()
          }
        } catch {
          stopTunnelPolling()
        }
      }, 1500)
    }
  } else {
    stopTunnelPolling()
  }
}

async function setTunnelMode(mode: 'named' | 'quick') {
  if (mobileBusy.value || mobileTunnelMode.value === mode) return
  mobileTunnelMode.value = mode
  mobileBusy.value = true
  try {
    const next = await window.muerzhiAPI.mobileBridgeSetConfig({ tunnelMode: mode })
    mobileStatus.value = next
    mobileTunnelMode.value = next.tunnelMode === 'quick' ? 'quick' : 'named'
    mobileFixedUrlInput.value = next.fixedUrl || ''
    ensureTunnelPolling()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] setTunnelMode error:', e)
  } finally {
    mobileBusy.value = false
  }
}

async function saveNamedTunnelConfig() {
  if (mobileBusy.value) return
  mobileBusy.value = true
  try {
    const next = await window.muerzhiAPI.mobileBridgeSetConfig({
      tunnelMode: 'named',
      tunnelToken: mobileTunnelTokenInput.value,
      fixedUrl: mobileFixedUrlInput.value,
    })
    mobileStatus.value = next
    mobileTunnelMode.value = next.tunnelMode
    mobileTunnelTokenInput.value = next.tunnelToken
    mobileFixedUrlInput.value = next.fixedUrl
    ensureTunnelPolling()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] saveNamedTunnelConfig error:', e)
  } finally {
    mobileBusy.value = false
  }
}

async function toggleMobileServer() {
  if (!mobileStatus.value || mobileBusy.value) return
  mobileBusy.value = true
  try {
    const next = await window.muerzhiAPI.mobileBridgeSetConfig({
      enabled: !mobileStatus.value.enabled,
    })
    mobileStatus.value = next
    mobilePortInput.value = next.port
    ensureTunnelPolling()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] toggleMobileServer error:', e)
  } finally {
    mobileBusy.value = false
  }
}

async function applyMobilePort() {
  if (mobileBusy.value) return
  const p = Number(mobilePortInput.value)
  if (!Number.isInteger(p) || p < 1024 || p > 65535) return
  mobileBusy.value = true
  try {
    const next = await window.muerzhiAPI.mobileBridgeSetConfig({ port: p })
    mobileStatus.value = next
    mobilePortInput.value = next.port
    ensureTunnelPolling()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] applyMobilePort error:', e)
  } finally {
    mobileBusy.value = false
  }
}

async function installCloudflared() {
  if (installingTunnel.value) return
  installingTunnel.value = true
  try {
    mobileStatus.value = await window.muerzhiAPI.mobileBridgeInstallCloudflared()
    ensureTunnelPolling()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] installCloudflared error:', e)
  } finally {
    installingTunnel.value = false
  }
}

async function regenerateMobileToken() {
  if (mobileBusy.value) return
  mobileBusy.value = true
  try {
    mobileStatus.value = await window.muerzhiAPI.mobileBridgeRegenerateToken()
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] regenerateMobileToken error:', e)
  } finally {
    mobileBusy.value = false
  }
}

async function copyMobileUrl() {
  const url = mobileStatus.value?.publicUrl
  if (!url) return
  try {
    await navigator.clipboard.writeText(url)
    urlCopied.value = true
    setTimeout(() => { urlCopied.value = false }, 1800)
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] copyMobileUrl error:', e)
  }
}

async function copyMobileToken() {
  const token = mobileStatus.value?.token
  if (!token) return
  try {
    await navigator.clipboard.writeText(token)
    tokenCopied.value = true
    setTimeout(() => {
      tokenCopied.value = false
    }, 1800)
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] copyMobileToken error:', e)
  }
}

async function copyAllMobileConfig() {
  const s = mobileStatus.value
  if (!s) return
  const text = `公网服务器地址: ${s.publicUrl ?? `http://127.0.0.1:${s.port}`}\nBearer Token: ${s.token}`
  try {
    await navigator.clipboard.writeText(text)
    allCopied.value = true
    setTimeout(() => { allCopied.value = false }, 1800)
  } catch (e) {
    console.error('[FloatingBallSettingsPanel] copyAllMobileConfig error:', e)
  }
}

onMounted(loadSettings)
onUnmounted(stopTunnelPolling)
</script>

<template>
  <div class="fb-settings-panel">
    <div class="settings-body">
      <!-- 悬浮球与快捷菜单 -->
      <div class="glass-group">
        <div class="glass-group-title">{{ t('settings.group.ball') }}</div>
        <div class="glass-card">
          <div class="glass-row" v-tip="t('settings.ball.showDesc')">
            <span class="glass-label">{{ t('settings.ball.show') }}</span>
            <button
              class="glass-toggle"
              :class="{ on: visible }"
              :aria-pressed="visible"
              @click="toggleVisible"
            >
              <span class="glass-toggle-knob"></span>
            </button>
          </div>

          <div class="glass-row" v-tip="t('settings.ball.alwaysOnTopDesc')">
            <span class="glass-label">{{ t('settings.ball.alwaysOnTop') }}</span>
            <button
              class="glass-toggle"
              :class="{ on: alwaysOnTop }"
              :aria-pressed="alwaysOnTop"
              @click="toggleAlwaysOnTop"
            >
              <span class="glass-toggle-knob"></span>
            </button>
          </div>

          <div class="glass-row" v-tip="t('settings.ball.resetPosDesc')">
            <span class="glass-label">{{ t('settings.ball.resetPos') }}</span>
            <button class="glass-pill-btn" @click="resetPosition">{{ t('common.reset') }}</button>
          </div>

          <div class="glass-row" v-tip="t('settings.ball.borderRadiusDesc')">
            <span class="glass-label">{{ t('settings.ball.borderRadius') }}</span>
            <div class="glass-slider-wrap">
              <span class="glass-slider-tag">{{ t('settings.ball.shapeSquare') }}</span>
              <input
                type="range"
                min="0"
                max="50"
                step="1"
                :value="ballBorderRadius"
                @input="onBorderRadiusInput"
                @change="onBorderRadiusCommit"
                class="glass-slider"
              />
              <span class="glass-slider-tag">{{ t('settings.ball.shapeCircle') }}</span>
              <span class="glass-slider-val">{{ ballBorderRadius }}%</span>
            </div>
          </div>

          <div class="glass-divider"></div>

          <div class="glass-subblock">
            <div class="glass-sublabel">{{ t('settings.group.menu') }}</div>
            <div class="glass-chips">
              <button
                v-for="m in BALL_MENUS"
                :key="m.key"
                class="glass-chip"
                :class="[{ on: menuItems[m.key] }, 'glass-chip-' + m.key]"
                @click="toggleMenuItem(m.key)"
              >
                {{ t(m.labelKey) }}
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- 通用与系统 -->
      <div class="glass-group">
        <div class="glass-group-title">{{ t('settings.group.system') }}</div>
        <div class="glass-card">
          <div class="glass-row" v-tip="t('settings.theme.desc')">
            <span class="glass-label">{{ t('settings.theme.label') }}</span>
            <div class="glass-segmented">
              <button
                class="glass-seg-btn"
                :class="{ on: theme === 'glass' }"
                @click="setTheme('glass')"
              >{{ t('settings.theme.glass') }}</button>
              <button
                class="glass-seg-btn"
                :class="{ on: theme === 'classic' }"
                @click="setTheme('classic')"
              >{{ t('settings.theme.classic') }}</button>
            </div>
          </div>

          <div class="glass-row" v-tip="t('settings.language.desc')">
            <span class="glass-label">{{ t('settings.language.label') }}</span>
            <div class="glass-segmented">
              <button
                class="glass-seg-btn"
                :class="{ on: locale === 'zh' }"
                @click="setLocale('zh')"
              >中</button>
              <button
                class="glass-seg-btn"
                :class="{ on: locale === 'en' }"
                @click="setLocale('en')"
              >EN</button>
            </div>
          </div>

          <div class="glass-row" v-tip="t('settings.system.openAtLoginDesc')">
            <span class="glass-label">{{ t('settings.system.openAtLogin') }}</span>
            <button
              class="glass-toggle"
              :class="{ on: openAtLogin }"
              :aria-pressed="openAtLogin"
              @click="toggleOpenAtLogin"
            >
              <span class="glass-toggle-knob"></span>
            </button>
          </div>
        </div>
      </div>

      <!-- 4. 手机工作台服务器（方案 B 桥接） -->
      <div class="glass-section" v-if="mobileStatus">
        <div class="glass-section-label">
          <span>远程工作台服务器</span>
          <span class="server-status-pill" :class="{ on: mobileStatus.running }">
            {{ mobileStatus.running ? `运行中 · 127.0.0.1:${mobileStatus.port}` : '已停止' }}
          </span>
        </div>
        <div class="glass-card">
          <div class="glass-row" v-tip="'开启后允许手机端 MUERZHI 工作台通过公网穿透（frp / Cloudflare Tunnel）连接本机'">
            <span class="glass-row-title">{{ mobileStatus.running ? '停止服务器' : '启动服务器' }}</span>
            <button
              class="glass-toggle"
              :class="{ on: mobileStatus.enabled }"
              :aria-pressed="mobileStatus.enabled"
              :disabled="mobileBusy"
              @click="toggleMobileServer"
            >
              <span class="glass-toggle-knob"></span>
            </button>
          </div>
          <div class="glass-row">
            <span class="glass-row-title">隧道模式</span>
            <div class="glass-segmented">
              <button
                class="glass-seg-btn"
                :class="{ on: mobileTunnelMode === 'named' }"
                :disabled="mobileBusy"
                @click="setTunnelMode('named')"
              >
                固定隧道
              </button>
              <button
                class="glass-seg-btn"
                :class="{ on: mobileTunnelMode === 'quick' }"
                :disabled="mobileBusy"
                @click="setTunnelMode('quick')"
              >
                临时隧道
              </button>
            </div>
          </div>
          <template v-if="mobileTunnelMode === 'named'">
            <div class="glass-row">
              <span class="glass-row-title">固定域名</span>
              <input
                v-model="mobileFixedUrlInput"
                type="text"
                placeholder="https://muerzhi.yourdomain.com"
                class="server-text-input"
              />
            </div>
            <div class="glass-row">
              <span class="glass-row-title">Tunnel Token</span>
              <div class="server-port-wrap">
                <input
                  v-model="mobileTunnelTokenInput"
                  type="password"
                  placeholder="Cloudflare Tunnel Token"
                  class="server-text-input server-token-input"
                />
                <button class="glass-pill-btn" :disabled="mobileBusy" @click="saveNamedTunnelConfig">
                  应用
                </button>
              </div>
            </div>
            <div class="glass-row server-guide-toggle-row">
              <span class="server-hint-text">固定隧道配置步骤</span>
              <button class="glass-pill-btn" @click="showTunnelGuide = !showTunnelGuide">
                {{ showTunnelGuide ? '收起指南 ▴' : '查看指南 ▾' }}
              </button>
            </div>
            <div class="server-guide-box" v-if="showTunnelGuide">
              <div><b>1. 准备域名：</b>将域名免费托管至 Cloudflare。</div>
              <div><b>2. 创建隧道：</b>登录 <code>one.dash.cloudflare.com</code> → Networks → Tunnels → Create a tunnel（选 Cloudflared）。</div>
              <div><b>3. 绑定路由：</b>Public Hostname 填子域名，Service 选 <code>HTTP</code>，URL 填 <code>127.0.0.1:{{ mobileStatus.port }}</code>。</div>
              <div><b>4. 填入参数：</b>把安装命令里的 <code>eyJ...</code> 填到上方 <b>Tunnel Token</b>，完整 <code>https://域名</code> 填到 <b>固定域名</b> 并点「应用」。</div>
              <div class="server-guide-sub">无域名时：同 Wi-Fi 可直接用默认局域网地址；也可安装 Tailscale 后把虚拟 IP 地址填到固定域名，或切到「临时隧道」走公网。</div>
            </div>
          </template>
          <div class="glass-row">
            <span class="glass-row-title">监听端口</span>
            <div class="server-port-wrap">
              <input
                v-model.number="mobilePortInput"
                type="number"
                min="1024"
                max="65535"
                class="server-port-input"
              />
              <button
                class="glass-pill-btn"
                :disabled="mobileBusy || mobilePortInput === mobileStatus.port"
                @click="applyMobilePort"
              >
                应用
              </button>
            </div>
          </div>
          <div class="glass-row">
            <span class="glass-row-title">公网服务器地址</span>
            <div class="server-token-wrap" v-if="mobileStatus.publicUrl">
              <code class="server-token-code server-url-code">{{ mobileStatus.publicUrl }}</code>
              <button class="glass-pill-btn" @click="copyMobileUrl">
                {{ urlCopied ? '已复制' : '复制' }}
              </button>
            </div>
            <div class="server-token-wrap" v-else-if="!mobileStatus.cloudflaredInstalled">
              <button class="glass-pill-btn" :disabled="installingTunnel" @click="installCloudflared">
                {{ installingTunnel ? '下载中...' : '一键安装穿透组件' }}
              </button>
            </div>
            <span class="server-hint-text" v-else-if="mobileStatus.tunnelRunning">
              正在获取公网地址...
            </span>
            <span class="server-hint-text" v-else>
              {{ mobileStatus.tunnelError || '启动服务器后自动生成' }}
            </span>
          </div>
          <div class="glass-row">
            <span class="glass-row-title">Bearer Token</span>
            <div class="server-token-wrap">
              <code class="server-token-code">
                {{ showToken ? mobileStatus.token : `${mobileStatus.token.slice(0, 6)}••••••${mobileStatus.token.slice(-4)}` }}
              </code>
              <button class="glass-pill-btn" @click="showToken = !showToken">
                {{ showToken ? '隐藏' : '查看' }}
              </button>
              <button class="glass-pill-btn" @click="copyMobileToken">
                {{ tokenCopied ? '已复制' : '复制' }}
              </button>
              <button class="glass-pill-btn" :disabled="mobileBusy" @click="regenerateMobileToken">
                重置
              </button>
            </div>
          </div>
          <div class="glass-row server-hint-row" v-if="mobileStatus.running">
            <span class="server-hint-text">
              {{ mobileStatus.tunnelError || '将上方「服务器地址」和「Bearer Token」填入手机端 MUERZHI 工作台即可使用' }}
            </span>
            <button class="glass-pill-btn" @click="copyAllMobileConfig">
              {{ allCopied ? '已复制全部' : '一键复制全部' }}
            </button>
          </div>
        </div>
      </div>

      <!-- 加载状态 -->
      <div class="loading-row" v-if="loading">
        <span class="loading-dot"></span>
        <span>{{ t('common.loading') }}</span>
      </div>

      <!-- 底部极简关于栏 -->
      <button
        class="glass-about-bar"
        @click="openRepo"
        v-tip="`${t('settings.about.desc')} · ${t('settings.about.author')}`"
      >
        <span class="glass-about-left">
          <span class="glass-about-icon">
            <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
              <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8z"/>
            </svg>
          </span>
          <span class="glass-about-text">
            <span class="glass-about-name">
              {{ t('settings.about.appName') }}
              <span v-if="appVersion" class="glass-about-ver">v{{ appVersion }}</span>
            </span>
            <span class="glass-about-dev">{{ t('settings.about.author') }}</span>
          </span>
        </span>
        <span class="glass-about-link">GitHub ↗</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.fb-settings-panel {
  --glass-accent: #527494;
  --glass-accent-grad: linear-gradient(135deg, #779AB9 0%, #527494 100%);
  --glass-accent-glow: rgba(82, 116, 148, 0.28);

  display: flex;
  flex-direction: column;
  height: 100%;
  flex: 1;
  min-height: 0;
  background: transparent;
  animation: fbFadeIn 0.2s cubic-bezier(0.22, 1, 0.36, 1);
}

@keyframes fbFadeIn {
  from { opacity: 0; transform: translateY(4px); }
  to { opacity: 1; transform: translateY(0); }
}

.settings-body {
  overflow-y: auto;
  flex: 1;
  min-height: 0;
  padding: 8px 14px 10px;
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.glass-group {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.glass-group-title {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.5px;
  color: rgba(58, 62, 82, 0.62);
  padding: 0 6px;
}

/* 液态磨砂玻璃卡片 */
.glass-card {
  position: relative;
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
  padding: 4px 14px;
  box-shadow:
    0 8px 28px rgba(45, 40, 90, 0.08),
    0 2px 6px rgba(45, 40, 90, 0.04),
    inset 0 1.5px 1px rgba(255, 255, 255, 0.95),
    inset 0 -1px 1px rgba(255, 255, 255, 0.32);
  transition: background 0.2s ease, box-shadow 0.2s ease;
}

.glass-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 33px;
  padding: 2px 0;
}

.glass-row + .glass-row {
  border-top: 1px solid rgba(130, 138, 170, 0.12);
}

.glass-label {
  font-size: 13px;
  font-weight: 500;
  color: rgba(28, 30, 44, 0.9);
  letter-spacing: 0.1px;
}

.glass-divider {
  height: 1px;
  background: rgba(130, 138, 170, 0.12);
  margin: 1px 0;
}

.glass-subblock {
  padding: 6px 0 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.glass-sublabel {
  font-size: 12px;
  font-weight: 500;
  color: rgba(58, 62, 82, 0.72);
}

/* 液态玻璃开关 */
.glass-toggle {
  width: 40px;
  height: 22px;
  border-radius: 999px;
  background: rgba(120, 126, 150, 0.2);
  border: 1px solid rgba(255, 255, 255, 0.55);
  box-shadow: inset 0 1px 3px rgba(0, 0, 0, 0.1);
  cursor: pointer;
  position: relative;
  flex-shrink: 0;
  padding: 0;
  outline: none;
  transition: background 0.22s ease, box-shadow 0.22s ease, border-color 0.22s ease;
}

.glass-toggle.on {
  background: var(--glass-accent-grad);
  border-color: rgba(255, 255, 255, 0.45);
  box-shadow:
    0 2px 10px var(--glass-accent-glow),
    inset 0 1px 1px rgba(255, 255, 255, 0.45);
}

.glass-toggle-knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: linear-gradient(180deg, #ffffff 0%, #f1f2f7 100%);
  box-shadow:
    0 1px 4px rgba(0, 0, 0, 0.18),
    inset 0 1px 0 rgba(255, 255, 255, 0.95);
  transition: transform 0.24s cubic-bezier(0.34, 1.56, 0.64, 1), width 0.18s ease;
}

.glass-toggle.on .glass-toggle-knob {
  transform: translateX(18px);
}

.glass-toggle:active .glass-toggle-knob {
  width: 20px;
}

.glass-toggle.on:active .glass-toggle-knob {
  transform: translateX(14px);
}

/* 轻盈玻璃胶囊按钮 */
.glass-pill-btn {
  flex-shrink: 0;
  padding: 4px 12px;
  font-size: 12px;
  font-weight: 500;
  border-radius: 999px;
  border: 1px solid rgba(255, 255, 255, 0.8);
  background: rgba(255, 255, 255, 0.58);
  color: rgba(42, 46, 66, 0.84);
  cursor: pointer;
  box-shadow:
    0 2px 6px rgba(31, 38, 68, 0.05),
    inset 0 1px 0 rgba(255, 255, 255, 0.9);
  transition: all 0.18s ease;
}

.glass-pill-btn:hover {
  background: rgba(255, 255, 255, 0.85);
  color: rgba(20, 22, 36, 0.96);
  transform: translateY(-0.5px);
}

.glass-pill-btn:active {
  transform: scale(0.97);
}

.server-status-pill {
  margin-left: auto;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
  background: rgba(148, 163, 184, 0.22);
  color: rgba(58, 62, 82, 0.78);
}

.server-status-pill.on {
  background: rgba(16, 185, 129, 0.16);
  color: #047857;
}

.server-port-wrap,
.server-token-wrap {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.server-port-input {
  width: 72px;
  padding: 3px 8px;
  font-size: 12px;
  border-radius: 8px;
  border: 1px solid rgba(148, 163, 184, 0.45);
  background: rgba(255, 255, 255, 0.75);
  color: rgba(24, 26, 40, 0.92);
  outline: none;
}

.server-text-input {
  width: 210px;
  padding: 4px 8px;
  font-size: 12px;
  border-radius: 8px;
  border: 1px solid rgba(148, 163, 184, 0.45);
  background: rgba(255, 255, 255, 0.75);
  color: rgba(24, 26, 40, 0.92);
  outline: none;
}

.server-token-input {
  width: 152px;
}

.server-token-code {
  font-size: 11px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: rgba(42, 46, 66, 0.85);
  background: rgba(255, 255, 255, 0.65);
  padding: 2px 6px;
  border-radius: 6px;
  user-select: all;
}

.server-url-code {
  max-width: 190px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.server-hint-row {
  padding-top: 8px;
  padding-bottom: 8px;
}

.server-hint-text {
  font-size: 11px;
  color: rgba(58, 62, 82, 0.72);
  word-break: break-all;
}

.server-guide-toggle-row {
  padding-top: 6px;
  padding-bottom: 6px;
}

.server-guide-box {
  margin: 0 12px 10px;
  padding: 10px 12px;
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.56);
  border: 1px solid rgba(255, 255, 255, 0.8);
  font-size: 11px;
  line-height: 1.65;
  color: rgba(42, 46, 66, 0.86);
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.server-guide-box code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 10.5px;
  padding: 1px 4px;
  border-radius: 4px;
  background: rgba(82, 116, 148, 0.12);
}

.server-guide-sub {
  margin-top: 3px;
  color: rgba(58, 62, 82, 0.7);
}

/* 圆角滑动条 */
.glass-slider-wrap {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-shrink: 0;
}

.glass-slider-tag {
  font-size: 11px;
  color: rgba(58, 62, 82, 0.7);
  user-select: none;
}

.glass-slider-val {
  min-width: 30px;
  text-align: right;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--glass-accent);
  font-variant-numeric: tabular-nums;
}

.glass-slider {
  -webkit-appearance: none;
  appearance: none;
  width: 96px;
  height: 6px;
  border-radius: 999px;
  background: rgba(120, 126, 150, 0.22);
  border: 1px solid rgba(255, 255, 255, 0.55);
  box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.08);
  outline: none;
  cursor: pointer;
}

.glass-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 15px;
  height: 15px;
  border-radius: 50%;
  background: var(--glass-accent-grad);
  border: 1.5px solid rgba(255, 255, 255, 0.92);
  box-shadow:
    0 2px 6px var(--glass-accent-glow),
    inset 0 1px 1px rgba(255, 255, 255, 0.45);
  cursor: pointer;
  transition: transform 0.15s ease;
}

.glass-slider::-webkit-slider-thumb:hover {
  transform: scale(1.12);
}

/* 菜单开关胶囊 */
.glass-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.glass-chip {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 26px;
  padding: 0 11px;
  border-radius: 8px;
  border: 1px solid rgba(255, 255, 255, 0.72);
  background: rgba(255, 255, 255, 0.48);
  color: rgba(58, 62, 82, 0.78);
  font-size: 11.5px;
  font-weight: 500;
  cursor: pointer;
  user-select: none;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.85);
  transition: all 0.18s ease;
}

.glass-chip:hover {
  background: rgba(255, 255, 255, 0.78);
  color: rgba(28, 30, 44, 0.95);
}

.glass-chip:active {
  transform: scale(0.96);
}

.glass-chip.on {
  color: #fff;
  font-weight: 600;
  border-color: rgba(255, 255, 255, 0.45);
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
  box-shadow:
    0 3px 10px rgba(31, 38, 68, 0.12),
    inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-record.on {
  background: linear-gradient(135deg, rgba(242, 136, 153, 0.92), rgba(223, 100, 120, 0.92));
  box-shadow: 0 3px 10px rgba(223, 100, 120, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-snip.on {
  background: linear-gradient(135deg, rgba(86, 184, 238, 0.92), rgba(45, 156, 219, 0.92));
  box-shadow: 0 3px 10px rgba(45, 156, 219, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-ai.on {
  background: linear-gradient(135deg, rgba(84, 196, 172, 0.92), rgba(47, 166, 140, 0.92));
  box-shadow: 0 3px 10px rgba(47, 166, 140, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-todo.on {
  background: linear-gradient(135deg, rgba(123, 155, 240, 0.92), rgba(86, 124, 224, 0.92));
  box-shadow: 0 3px 10px rgba(86, 124, 224, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-tools.on {
  background: linear-gradient(135deg, rgba(162, 191, 92, 0.92), rgba(125, 155, 56, 0.92));
  box-shadow: 0 3px 10px rgba(125, 155, 56, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

.glass-chip-settings.on {
  background: linear-gradient(135deg, rgba(119, 154, 185, 0.92), rgba(82, 116, 148, 0.92));
  box-shadow: 0 3px 10px rgba(82, 116, 148, 0.28), inset 0 1px 1px rgba(255, 255, 255, 0.48);
}

/* 一体式液态分段控件 */
.glass-segmented {
  display: inline-flex;
  padding: 2px;
  border-radius: 999px;
  background: rgba(120, 126, 150, 0.14);
  border: 1px solid rgba(255, 255, 255, 0.55);
  box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.06);
}

.glass-seg-btn {
  min-width: 36px;
  height: 22px;
  padding: 0 9px;
  border: none;
  border-radius: 999px;
  background: transparent;
  color: rgba(58, 62, 82, 0.72);
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s ease;
}

.glass-seg-btn:hover:not(.on) {
  color: rgba(28, 30, 44, 0.92);
}

.glass-seg-btn.on {
  background: rgba(255, 255, 255, 0.9);
  color: var(--glass-accent);
  box-shadow:
    0 1px 4px rgba(31, 38, 68, 0.1),
    inset 0 1px 0 rgba(255, 255, 255, 1);
}

/* 底部极简关于栏：随上方分组自然从上往下排布 */
.glass-about-bar {
  margin-top: 2px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  width: 100%;
  padding: 9px 14px;
  border-radius: 12px;
  border: 1px solid rgba(255, 255, 255, 0.72);
  border-top-color: rgba(255, 255, 255, 0.92);
  border-left-color: rgba(255, 255, 255, 0.85);
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.48) 0%,
    rgba(255, 255, 255, 0.26) 100%
  );
  backdrop-filter: blur(24px) saturate(190%);
  -webkit-backdrop-filter: blur(24px) saturate(190%);
  box-shadow:
    0 6px 20px rgba(45, 40, 90, 0.06),
    inset 0 1px 1px rgba(255, 255, 255, 0.92),
    inset 0 -1px 1px rgba(255, 255, 255, 0.25);
  cursor: pointer;
  transition: all 0.2s ease;
}

.glass-about-bar:hover {
  background: linear-gradient(
    145deg,
    rgba(255, 255, 255, 0.64) 0%,
    rgba(255, 255, 255, 0.4) 100%
  );
  transform: translateY(-0.5px);
}

.glass-about-bar:active {
  transform: scale(0.99);
}

.glass-about-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.glass-about-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  background: var(--glass-accent-grad);
  color: #fff;
  flex-shrink: 0;
  box-shadow: 0 2px 6px var(--glass-accent-glow);
}

.glass-about-text {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.glass-about-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 600;
  color: rgba(34, 36, 52, 0.88);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.glass-about-ver {
  font-size: 10.5px;
  font-weight: 600;
  padding: 0 5px;
  border-radius: 5px;
  background: rgba(82, 116, 148, 0.16);
  color: var(--glass-accent);
  font-variant-numeric: tabular-nums;
}

.glass-about-dev {
  font-size: 10.5px;
  color: rgba(58, 62, 82, 0.68);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.glass-about-link {
  font-size: 11px;
  font-weight: 600;
  color: var(--glass-accent);
  flex-shrink: 0;
}
</style>

<style>
/* 经典主题适配：切换至 classic 时还原实色 3D 斜切风格 */
html[data-theme="classic"] .fb-settings-panel {
  background: linear-gradient(180deg, #f0f0f4 0%, #e4e4ea 100%);
}
html[data-theme="classic"] .fb-settings-panel .glass-card {
  background: var(--surface-grad);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  border-color: rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  box-shadow: var(--bevel-shadow);
}
html[data-theme="classic"] .fb-settings-panel .glass-about-bar {
  background: var(--surface-grad);
  backdrop-filter: none;
  -webkit-backdrop-filter: none;
  border-color: rgba(255, 255, 255, 0.7);
  box-shadow: var(--bevel-shadow);
}
html[data-theme="classic"] .fb-settings-panel .glass-pill-btn,
html[data-theme="classic"] .fb-settings-panel .glass-chip:not(.on) {
  background: var(--surface-grad);
  box-shadow: var(--bevel-shadow);
}
</style>
