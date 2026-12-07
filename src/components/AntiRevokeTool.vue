<script setup lang="ts">
// src/components/AntiRevokeTool.vue
// 常驻工具：微信 / QQNT 防撤回助手（基于静态特征码补丁与 .bak 备份还原）
import { ref, onMounted } from 'vue'
import type { AntiRevokeAppId, AntiRevokeAppStatus } from '../env.d.ts'

const STORAGE_KEY = 'muerzhi_anti_revoke_custom_paths'

const statuses = ref<AntiRevokeAppStatus[]>([])
const loading = ref(true)
const busyAppId = ref<AntiRevokeAppId | null>(null)
const feedback = ref<{ type: 'success' | 'error' | 'info'; text: string } | null>(null)
const editingPathAppId = ref<AntiRevokeAppId | null>(null)
const customPaths = ref<Record<string, string>>({})

function loadSavedPaths() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) {
      customPaths.value = JSON.parse(raw) || {}
    }
  } catch {
    customPaths.value = {}
  }
}

function savePaths() {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(customPaths.value))
  } catch {
    // ignore storage errors
  }
}

async function refreshStatus() {
  loading.value = true
  try {
    const payload = {
      wechat: customPaths.value.wechat || undefined,
      weixin: customPaths.value.weixin || undefined,
      qqnt: customPaths.value.qqnt || undefined,
    }
    statuses.value = await window.muerzhiAPI.antiRevokeGetStatus(payload)
  } catch (e: any) {
    feedback.value = {
      type: 'error',
      text: `检测状态失败：${e?.message || e}`,
    }
  } finally {
    loading.value = false
  }
}

async function handleApply(item: AntiRevokeAppStatus) {
  if (busyAppId.value) return
  busyAppId.value = item.appId
  feedback.value = null
  try {
    const res = await window.muerzhiAPI.antiRevokeApply(
      item.appId,
      customPaths.value[item.appId] || undefined
    )
    feedback.value = {
      type: res.success ? 'success' : 'error',
      text: `[${item.name}] ${res.message}`,
    }
    await refreshStatus()
  } catch (e: any) {
    feedback.value = {
      type: 'error',
      text: `[${item.name}] 执行失败：${e?.message || e}`,
    }
  } finally {
    busyAppId.value = null
  }
}

async function handleRestore(item: AntiRevokeAppStatus) {
  if (busyAppId.value) return
  busyAppId.value = item.appId
  feedback.value = null
  try {
    const res = await window.muerzhiAPI.antiRevokeRestore(
      item.appId,
      customPaths.value[item.appId] || undefined
    )
    feedback.value = {
      type: res.success ? 'success' : 'error',
      text: `[${item.name}] ${res.message}`,
    }
    await refreshStatus()
  } catch (e: any) {
    feedback.value = {
      type: 'error',
      text: `[${item.name}] 还原失败：${e?.message || e}`,
    }
  } finally {
    busyAppId.value = null
  }
}

function togglePathEditor(appId: AntiRevokeAppId) {
  editingPathAppId.value = editingPathAppId.value === appId ? null : appId
}

async function applyCustomPath(appId: AntiRevokeAppId) {
  savePaths()
  editingPathAppId.value = null
  await refreshStatus()
}

async function clearCustomPath(appId: AntiRevokeAppId) {
  delete customPaths.value[appId]
  savePaths()
  editingPathAppId.value = null
  await refreshStatus()
}

function stateLabel(state: AntiRevokeAppStatus['patchState']): string {
  switch (state) {
    case 'patched':
      return '已开启防撤回'
    case 'unpatched':
      return '可开启防撤回'
    case 'unsupported':
      return '版本暂未适配'
    default:
      return '未检测到客户端'
  }
}

onMounted(() => {
  loadSavedPaths()
  refreshStatus()
})
</script>

<template>
  <div class="anti-revoke-page">
    <!-- 顶部栏 -->
    <header class="ar-header">
      <div class="ar-title-group">
        <div class="ar-logo">🛡️</div>
        <div>
          <h2 class="ar-title">防撤回助手</h2>
          <p class="ar-subtitle">静态特征码修补 · 自动备份原文件 · 支持一键还原</p>
        </div>
      </div>
      <button class="ar-refresh-btn" :disabled="loading" @click="refreshStatus">
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          :class="{ spinning: loading }"
        >
          <path d="M21.5 2v6h-6M21.34 15.57a10 10 0 1 1-.57-8.38l5.67-5.67" />
        </svg>
        <span>{{ loading ? '检测中...' : '重新检测' }}</span>
      </button>
    </header>

    <!-- 操作结果提示条 -->
    <div v-if="feedback" class="ar-feedback" :class="feedback.type">
      <span class="ar-feedback-text">{{ feedback.text }}</span>
      <button class="ar-feedback-close" @click="feedback = null">×</button>
    </div>

    <!-- 客户端卡片列表 -->
    <main class="ar-list">
      <div v-for="item in statuses" :key="item.appId" class="ar-card">
        <div class="ar-card-top">
          <div class="ar-card-info">
            <div class="ar-card-title-row">
              <h3 class="ar-card-name">{{ item.name }}</h3>
              <span class="ar-badge" :class="item.patchState">
                {{ stateLabel(item.patchState) }}
              </span>
              <span v-if="item.isRunning" class="ar-running-tag">
                运行中（请先退出再操作）
              </span>
              <span v-if="item.hasBackup" class="ar-bak-tag">已备份 .bak</span>
            </div>

            <div class="ar-meta-grid">
              <div class="ar-meta-row">
                <span class="ar-meta-label">目标模块：</span>
                <code class="ar-code">{{ item.targetFileName }}</code>
                <span v-if="item.version" class="ar-version">v{{ item.version }}</span>
                <span v-if="item.matchedRuleRange" class="ar-rule-range">
                  (匹配规则 {{ item.matchedRuleRange }})
                </span>
              </div>
              <div class="ar-meta-row">
                <span class="ar-meta-label">文件路径：</span>
                <span class="ar-path" :title="item.targetFilePath || ''">
                  {{ item.targetFilePath || '未自动检测到安装目录' }}
                </span>
                <button class="ar-link-btn" @click="togglePathEditor(item.appId)">
                  {{ editingPathAppId === item.appId ? '收起' : '手动指定' }}
                </button>
              </div>
            </div>

            <!-- 手动指定路径编辑区 -->
            <div v-if="editingPathAppId === item.appId" class="ar-path-editor">
              <input
                v-model="customPaths[item.appId]"
                type="text"
                class="ar-path-input"
                :placeholder="`输入安装目录或 ${item.targetFileName} 完整路径`"
                @keyup.enter="applyCustomPath(item.appId)"
              />
              <button class="ar-mini-btn primary" @click="applyCustomPath(item.appId)">应用</button>
              <button class="ar-mini-btn" @click="clearCustomPath(item.appId)">重置</button>
            </div>

            <p class="ar-status-msg">{{ item.message }}</p>
          </div>

          <div class="ar-card-actions">
            <button
              class="ar-btn primary"
              :disabled="
                busyAppId !== null ||
                !item.installed ||
                item.patchState !== 'unpatched' ||
                item.isRunning
              "
              @click="handleApply(item)"
            >
              {{ busyAppId === item.appId ? '处理中...' : '开启防撤回' }}
            </button>
            <button
              class="ar-btn secondary"
              :disabled="
                busyAppId !== null ||
                !item.installed ||
                (!item.hasBackup && item.patchState !== 'patched') ||
                item.isRunning
              "
              @click="handleRestore(item)"
            >
              还原原版
            </button>
          </div>
        </div>
      </div>
    </main>

    <!-- 底部原理与安全说明 -->
    <footer class="ar-footer">
      <p>
        <strong>使用提示：</strong>打补丁或还原前请先完全退出对应客户端（包括系统托盘）。若客户端安装在
        <code>Program Files</code> 等受保护目录，请以管理员身份运行本软件。每次打补丁前会自动在同目录生成
        <code>.bak</code> 原版备份。
      </p>
    </footer>
  </div>
</template>

<style scoped>
.anti-revoke-page {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 18px 22px;
  background: var(--bg-primary, #f5f5f7);
  color: var(--text-primary, #1d1d1f);
  overflow-y: auto;
  box-sizing: border-box;
  gap: 14px;
}

.ar-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.ar-title-group {
  display: flex;
  align-items: center;
  gap: 12px;
}

.ar-logo {
  width: 42px;
  height: 42px;
  border-radius: 11px;
  background: var(--accent-bg, rgba(223, 142, 66, 0.14));
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 22px;
}

.ar-title {
  margin: 0;
  font-size: 17px;
  font-weight: 650;
}

.ar-subtitle {
  margin: 2px 0 0;
  font-size: 12px;
  color: var(--text-secondary, #56565c);
}

.ar-refresh-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 13px;
  border-radius: 8px;
  border: 1px solid var(--border-light, #d4d4d9);
  background: var(--bg-surface, #ffffff);
  color: var(--text-primary, #1d1d1f);
  font-size: 12.5px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s ease;
}

.ar-refresh-btn:hover:not(:disabled) {
  border-color: var(--accent, #DF8E42);
  color: var(--accent, #DF8E42);
}

.ar-refresh-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.spinning {
  animation: spin 0.9s linear infinite;
}

@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}

.ar-feedback {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 14px;
  border-radius: 9px;
  font-size: 12.5px;
  border: 1px solid transparent;
}

.ar-feedback.success {
  background: #edf7f0;
  border-color: #b7e1c4;
  color: #1f6b3b;
}

.ar-feedback.error {
  background: #fdf0ef;
  border-color: #f3c2be;
  color: #a62b22;
}

.ar-feedback.info {
  background: #f3f1ee;
  border-color: #dfd8cf;
  color: #5c4b3b;
}

.ar-feedback-close {
  border: none;
  background: transparent;
  font-size: 16px;
  cursor: pointer;
  color: inherit;
  line-height: 1;
}

.ar-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.ar-card {
  background: var(--bg-surface, #ffffff);
  border: 1px solid var(--border, #eaeaef);
  border-radius: 12px;
  padding: 15px 18px;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.03);
}

.ar-card-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
}

.ar-card-info {
  flex: 1;
  min-width: 0;
}

.ar-card-title-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 8px;
}

.ar-card-name {
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}

.ar-badge {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 999px;
  font-weight: 500;
}

.ar-badge.patched {
  background: #e6f6ec;
  color: #1d7a42;
}

.ar-badge.unpatched {
  background: rgba(223, 142, 66, 0.14);
  color: #C6762C;
}

.ar-badge.unsupported {
  background: #fff4e5;
  color: #a15c07;
}

.ar-badge.not_found {
  background: #f0f0f3;
  color: #77777f;
}

.ar-running-tag {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 999px;
  background: #fdecec;
  color: #b42318;
  font-weight: 500;
}

.ar-bak-tag {
  font-size: 11px;
  padding: 2px 7px;
  border-radius: 999px;
  background: #f2f4f7;
  color: #475467;
}

.ar-meta-grid {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 12px;
  color: var(--text-secondary, #56565c);
}

.ar-meta-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}

.ar-meta-label {
  color: var(--text-muted, #8d8d93);
  flex-shrink: 0;
}

.ar-code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 11.5px;
  background: var(--bg-primary, #f5f5f7);
  padding: 1px 6px;
  border-radius: 4px;
}

.ar-version {
  font-weight: 600;
  color: var(--text-primary, #1d1d1f);
}

.ar-rule-range {
  color: var(--text-muted, #8d8d93);
  font-size: 11.5px;
}

.ar-path {
  max-width: 420px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.ar-link-btn {
  border: none;
  background: transparent;
  color: var(--accent, #DF8E42);
  font-size: 11.5px;
  cursor: pointer;
  padding: 0 4px;
  text-decoration: underline;
}

.ar-path-editor {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
}

.ar-path-input {
  flex: 1;
  min-width: 0;
  padding: 5px 9px;
  border-radius: 6px;
  border: 1px solid var(--border-light, #d4d4d9);
  font-size: 12px;
  outline: none;
}

.ar-path-input:focus {
  border-color: var(--accent, #DF8E42);
}

.ar-mini-btn {
  padding: 5px 10px;
  border-radius: 6px;
  border: 1px solid var(--border-light, #d4d4d9);
  background: var(--bg-surface, #ffffff);
  font-size: 12px;
  cursor: pointer;
}

.ar-mini-btn.primary {
  background: var(--accent, #DF8E42);
  border-color: var(--accent, #DF8E42);
  color: #ffffff;
}

.ar-status-msg {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--text-secondary, #56565c);
}

.ar-card-actions {
  display: flex;
  flex-direction: column;
  gap: 8px;
  flex-shrink: 0;
  min-width: 112px;
}

.ar-btn {
  padding: 8px 14px;
  border-radius: 8px;
  font-size: 12.5px;
  font-weight: 550;
  cursor: pointer;
  border: 1px solid transparent;
  transition: all 0.15s ease;
}

.ar-btn.primary {
  background: var(--accent, #DF8E42);
  color: #ffffff;
}

.ar-btn.primary:hover:not(:disabled) {
  background: var(--accent-hover, #C6762C);
}

.ar-btn.secondary {
  background: var(--bg-surface, #ffffff);
  border-color: var(--border-light, #d4d4d9);
  color: var(--text-primary, #1d1d1f);
}

.ar-btn.secondary:hover:not(:disabled) {
  border-color: var(--accent, #DF8E42);
  color: var(--accent, #DF8E42);
}

.ar-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.ar-footer {
  margin-top: auto;
  padding: 10px 14px;
  border-radius: 10px;
  background: rgba(223, 142, 66, 0.08);
  border: 1px solid rgba(223, 142, 66, 0.18);
  font-size: 12px;
  color: var(--text-secondary, #56565c);
  line-height: 1.55;
}

.ar-footer p {
  margin: 0;
}

.ar-footer code {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  background: rgba(0, 0, 0, 0.05);
  padding: 1px 4px;
  border-radius: 4px;
}
</style>
