// src/views/AboutView.vue
// 关于视图 —— 独立小窗（hash 路由 /about），样式沿用 Electron 版关于页的拟态风格
<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { t } from '../stores/i18n'

// 版本号从 Rust 侧取（tauri.conf.json 的 package.version）；
// 之前模板直接引用未定义的 appVersion，页面版本号一直空白。
const appVersion = ref('')
const updateChecking = ref(false)
const updateInstalling = ref(false)
const updateStatusText = ref('')
const updateActionType = ref<'none' | 'github' | 'gitee'>('none')
const updateGiteeUrl = ref('')

onMounted(async () => {
  try {
    appVersion.value = await window.muerzhiAPI.getAppVersion()
  } catch {
    appVersion.value = ''
  }
})

function close() { window.muerzhiAPI.closeAboutWindow() }
function openRepo() {
  window.muerzhiAPI.openExternal('https://github.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball')
}

async function handleCheckUpdate() {
  if (updateChecking.value || updateInstalling.value) return
  updateChecking.value = true
  updateStatusText.value = '正在检查更新...'
  updateActionType.value = 'none'
  try {
    const res = await window.muerzhiAPI.checkForUpdates()
    if (res.status === 'github_available' && res.latestVersion) {
      updateStatusText.value = `发现新版本 v${res.latestVersion}（GitHub）`
      updateActionType.value = 'github'
    } else if (res.status === 'gitee_available' && res.latestVersion) {
      updateStatusText.value = `发现新版本 v${res.latestVersion}（Gitee 通道）`
      updateActionType.value = 'gitee'
      updateGiteeUrl.value = res.downloadUrl || 'https://gitee.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball/releases'
    } else if (res.status === 'up_to_date') {
      updateStatusText.value = `当前已是最新版本 v${res.currentVersion}`
    } else {
      updateStatusText.value = res.message ? `检查失败: ${res.message}` : '检查更新失败，请稍后重试'
    }
  } catch (e) {
    updateStatusText.value = `检查失败: ${String(e)}`
  } finally {
    updateChecking.value = false
  }
}

async function handleApplyUpdate() {
  if (updateActionType.value === 'github') {
    updateInstalling.value = true
    updateStatusText.value = '正在下载并安装更新，完成后将自动重启...'
    try {
      await window.muerzhiAPI.installGithubUpdate()
    } catch (e) {
      updateStatusText.value = `更新失败: ${String(e)}`
      updateInstalling.value = false
    }
  } else if (updateActionType.value === 'gitee' && updateGiteeUrl.value) {
    window.muerzhiAPI.openExternal(updateGiteeUrl.value)
  }
}
</script>

<template>
  <div class="about-view">
    <div class="titlebar" data-tauri-drag-region style="-webkit-app-region: drag">
      <div class="titlebar-brand">
        <img class="logo" src="/logo.png" alt="logo" />
        <span class="app-name">{{ t('settings.about.appName') }}</span>
      </div>
      <button class="titlebar-btn close" @click="close" v-tip.below="t('common.close')">
        <svg width="10" height="10" viewBox="0 0 10 10"><line x1="0" y1="0" x2="10" y2="10" stroke="currentColor" stroke-width="1.5"/><line x1="10" y1="0" x2="0" y2="10" stroke="currentColor" stroke-width="1.5"/></svg>
      </button>
    </div>
    <div class="about-body">
      <div class="app-icon">
        <img src="/logo.png" width="72" height="72" alt="MUERZHI" />
      </div>
      <div class="name">MUERZHI</div>
      <div class="version">v{{ appVersion }}</div>
      <div class="divider"></div>
      <div class="dev-label">{{ t('settings.about.author') }}</div>
      <div class="dev-name">muerzhi</div>
      <div class="btn-row">
        <button class="repo-btn" :disabled="updateChecking || updateInstalling" @click="handleCheckUpdate">
          {{ updateChecking ? '检查中...' : '检查更新' }}
        </button>
        <button class="repo-btn" @click="openRepo">{{ t('settings.about.github') }}</button>
      </div>
      <div v-if="updateStatusText" class="update-status">
        <span>{{ updateStatusText }}</span>
        <button
          v-if="updateActionType !== 'none'"
          class="update-action-btn"
          :disabled="updateInstalling"
          @click="handleApplyUpdate"
        >
          {{ updateActionType === 'github' ? (updateInstalling ? '更新中...' : '立即更新') : '前往下载' }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.about-view {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  user-select: none;
  overflow: hidden;
  border-radius: 12px;
  border: 1px solid var(--border);
  box-sizing: border-box;
  background: var(--bg-surface, #eaeaec);
}

.titlebar {
  height: var(--titlebar-height);
  background: linear-gradient(180deg, #f2f2f4 0%, #e8e8ec 100%);
  display: flex;
  align-items: center;
  justify-content: space-between;
  border-bottom: 1px solid var(--border);
  flex-shrink: 0;
}

.titlebar-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 12px;
  user-select: none;
}

.logo { width: 18px; height: 18px; border-radius: 4px; }

.app-name {
  font-size: 12px;
  color: var(--text-secondary);
}

.titlebar-btn {
  width: 44px;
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

.titlebar-btn.close:hover { background: var(--accent); color: #fff; }

.about-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 16px 0;
}

.app-icon img { border-radius: 16px; }

.name {
  font-size: 17px;
  font-weight: 700;
  color: var(--text-primary);
  letter-spacing: 1px;
}

.version {
  font-size: 12px;
  color: var(--text-secondary);
}

.divider {
  width: 60%;
  height: 1px;
  background: var(--border);
  margin: 8px 0;
}

.dev-label {
  font-size: 11px;
  color: var(--text-secondary);
}

.dev-name {
  font-size: 14px;
  color: var(--text-primary);
}

.btn-row {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 10px;
}

.repo-btn {
  padding: 8px 16px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: var(--bg-hover);
  color: var(--text-primary);
  cursor: pointer;
  font-size: 13px;
  transition: all var(--transition);
}

.repo-btn:hover:not(:disabled) {
  background: var(--bg-active, #dedee6);
  transform: translateY(-1px);
}

.repo-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.update-status {
  margin-top: 6px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: var(--text-secondary);
}

.update-action-btn {
  padding: 4px 10px;
  border: none;
  border-radius: 8px;
  background: var(--accent, #df8e42);
  color: #fff;
  cursor: pointer;
  font-size: 12px;
}

.update-action-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}
</style>

<style>
/* 液态磨砂玻璃主题 */
html[data-theme="glass"] .about-view {
  position: relative;
  border-radius: 14px;
  clip-path: inset(0 round 14px);
  border: 1px solid rgba(255, 255, 255, 0.8);
  background: linear-gradient(155deg, #fbf4ec 0%, #f6ebdf 50%, #faf2e9 100%);
  box-shadow:
    inset 0 1px 1px rgba(255, 255, 255, 0.95),
    inset 0 -1px 1px rgba(255, 255, 255, 0.45);
}
html[data-theme="glass"] .about-view::before,
html[data-theme="glass"] .about-view::after {
  content: '';
  position: absolute;
  border-radius: 50%;
  pointer-events: none;
  z-index: 0;
  filter: blur(26px);
}
html[data-theme="glass"] .about-view::before {
  width: 200px;
  height: 200px;
  top: 20px;
  left: -35px;
  background: radial-gradient(circle, rgba(223, 142, 66, 0.36) 0%, transparent 70%);
}
html[data-theme="glass"] .about-view::after {
  width: 220px;
  height: 220px;
  bottom: -30px;
  right: -30px;
  background: radial-gradient(circle, rgba(240, 172, 105, 0.34) 0%, transparent 70%);
}
html[data-theme="glass"] .about-view .titlebar {
  position: relative;
  z-index: 1;
  background: rgba(255, 255, 255, 0.3);
  backdrop-filter: blur(18px) saturate(160%);
  -webkit-backdrop-filter: blur(18px) saturate(160%);
  border-bottom: 1px solid rgba(255, 255, 255, 0.48);
}
html[data-theme="glass"] .about-view .about-body {
  position: relative;
  z-index: 1;
}
html[data-theme="glass"] .about-view .repo-btn {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.6) 0%, rgba(255, 255, 255, 0.32) 100%);
  backdrop-filter: blur(20px) saturate(180%);
  -webkit-backdrop-filter: blur(20px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.78);
  box-shadow:
    0 6px 20px rgba(45, 40, 90, 0.08),
    inset 0 1px 0 rgba(255, 255, 255, 0.92);
}
html[data-theme="glass"] .about-view .repo-btn:hover:not(:disabled) {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.8) 0%, rgba(255, 255, 255, 0.5) 100%);
}
</style>
