<script setup lang="ts">
import { computed } from 'vue'
import { useRecordingStore } from '../stores/recording'
import { t } from '../stores/i18n'

const store = useRecordingStore()

const emit = defineEmits<{
  start: []
  pause: []
  resume: []
  stop: []
  toggleCamera: []
  toggleMic: []
  toggleSystemAudio: []
}>()

const hasSource = computed(() => !!store.selectedSource)
</script>

<template>
  <div class="recording-controls">
    <div class="aux-controls">
      <button
        class="btn btn-icon"
        :class="{ active: store.isCameraEnabled }"
        :disabled="!store.canStart"
        @click="emit('toggleCamera')"
        v-tip="t('record.toggleCameraShort', { k: 'Ctrl+Shift+C' })"
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M23 7l-7 5 7 5V7z"/>
          <rect x="1" y="5" width="15" height="14" rx="2" ry="2"/>
        </svg>
      </button>
      <button
        class="btn btn-icon"
        :class="{ active: store.isMicrophoneEnabled }"
        :disabled="!store.canStart"
        @click="emit('toggleMic')"
        v-tip="t('record.toggleMic')"
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/>
          <path d="M19 10v2a7 7 0 0 1-14 0v-2"/>
          <line x1="12" y1="19" x2="12" y2="23"/>
          <line x1="8" y1="23" x2="16" y2="23"/>
        </svg>
      </button>
      <!-- <button
        class="btn btn-icon"
        :class="{ active: store.isSystemAudioEnabled }"
        :disabled="!store.canStart"
        @click="emit('toggleSystemAudio')"
        title="系统音频"
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
          <path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>
          <path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>
        </svg>
      </button> -->
    </div>

    <div class="control-divider"></div>

    <div class="main-controls">
      <!-- 未选录制来源（全屏/区域）时直接隐藏，避免出现灰置不可用的按钮 -->
      <button
        v-if="store.canStart && hasSource"
        class="btn record-btn"
        @click="emit('start')"
        v-tip="t('record.startShort', { k: 'Ctrl+Shift+R' })"
      >
        <span class="record-icon"></span>
        <span>{{ t('record.recBtn') }}</span>
      </button>

      <button
        v-if="store.canPause"
        class="btn pause-btn"
        @click="emit('pause')"
        v-tip="t('record.pauseShort', { k: 'Ctrl+Shift+P' })"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
          <rect x="6" y="4" width="4" height="16"/>
          <rect x="14" y="4" width="4" height="16"/>
        </svg>
        <span>{{ t('record.pause') }}</span>
      </button>

      <button
        v-if="store.canResume"
        class="btn resume-btn"
        @click="emit('resume')"
        v-tip="t('record.resumeShort', { k: 'Ctrl+Shift+P' })"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
          <polygon points="5,3 19,12 5,21"/>
        </svg>
        <span>{{ t('record.resume') }}</span>
      </button>

      <button
        v-if="store.canStop"
        class="btn stop-btn"
        @click="emit('stop')"
        v-tip="t('record.stopShort', { k: 'Ctrl+Shift+R' })"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
          <rect x="6" y="6" width="12" height="12" rx="1"/>
        </svg>
        <span>{{ t('record.stop') }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.recording-controls {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 10px 16px;
  background: linear-gradient(180deg, #f0f0f4 0%, #e4e4ea 100%);
  border-top: 1px solid rgba(255, 255, 255, 0.5);
  flex-shrink: 0;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.6);
}

.aux-controls {
  display: flex;
  gap: 4px;
}

.main-controls {
  display: flex;
  gap: 6px;
}

/* 通用3D按钮基础 */
.main-controls .btn,
.aux-controls .btn-icon {
  border: 1px solid rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  box-shadow:
    3px 3px 8px rgba(0, 0, 0, 0.1),
    1px 1px 2px rgba(0, 0, 0, 0.06),
    inset 1px 1px 2px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.04);
  /* color/text-shadow 不参与过渡：hover 换浅底时字色必须同帧变红，
     若走 all 过渡，低帧率下字色动画迟迟跟不上，会出现白字压白底的空窗 */
  transition:
    background 0.25s cubic-bezier(0.4, 0, 0.2, 1),
    border-color 0.25s cubic-bezier(0.4, 0, 0.2, 1),
    box-shadow 0.25s cubic-bezier(0.4, 0, 0.2, 1),
    transform 0.25s cubic-bezier(0.4, 0, 0.2, 1);
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.3);
}

.main-controls .btn:hover:not(:disabled),
.aux-controls .btn-icon:hover:not(:disabled) {
  box-shadow:
    5px 5px 14px rgba(0, 0, 0, 0.12),
    2px 2px 4px rgba(0, 0, 0, 0.08),
    inset 1px 1px 2px rgba(255, 255, 255, 0.95),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
  transform: translate(-1px, -1px);
}

.main-controls .btn:active:not(:disabled),
.aux-controls .btn-icon:active:not(:disabled) {
  border-color: rgba(175, 175, 190, 0.5);
  border-top-color: rgba(190, 190, 205, 0.6);
  border-left-color: rgba(185, 185, 200, 0.55);
  border-right-color: rgba(160, 160, 175, 0.45);
  border-bottom-color: rgba(155, 155, 170, 0.5);
  box-shadow:
    inset 2px 2px 6px rgba(0, 0, 0, 0.15),
    inset 1px 1px 2px rgba(0, 0, 0, 0.1),
    inset -1px -1px 1px rgba(255, 255, 255, 0.2);
  transform: translate(1px, 1px);
}

/* 录制按钮 */
.record-btn {
  background: linear-gradient(135deg, #F28899 0%, #DF6478 100%);
  border-color: rgba(242, 136, 153, 0.5);
  border-top-color: rgba(250, 175, 187, 0.6);
  border-left-color: rgba(246, 165, 178, 0.55);
  color: white;
  font-weight: 600;
  padding: 7px 18px;
  gap: 7px;
  font-size: 12px;
  border-radius: 12px;
  box-shadow:
    4px 4px 12px rgba(223, 100, 120, 0.32),
    1px 1px 3px rgba(223, 100, 120, 0.2),
    inset 1px 1px 2px rgba(255, 255, 255, 0.4),
    inset -1px -1px 0 rgba(0, 0, 0, 0.1);
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
}

/* 悬浮：底色转浅粉、文字与圆点变红 —— 只换字色会红字压红底看不清，
   转浅底后红字才立得住，且与暂停/继续“浅底+深色字”的 hover 语言一致 */
.record-btn:hover:not(:disabled) {
  background: linear-gradient(135deg, #FDF2F4 0%, #F7DDE2 100%);
  border-color: rgba(242, 136, 153, 0.7);
  border-top-color: rgba(250, 175, 187, 0.9);
  border-left-color: rgba(246, 165, 178, 0.85);
  color: var(--accent);
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.6);
  box-shadow:
    6px 6px 18px rgba(223, 100, 120, 0.36),
    2px 2px 5px rgba(223, 100, 120, 0.22),
    inset 1px 1px 2px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.05);
}

.record-btn:hover:not(:disabled) .record-icon {
  background: var(--accent);
  box-shadow: 0 1px 2px rgba(223, 100, 120, 0.32);
}

.record-btn:active:not(:disabled) {
  background: linear-gradient(135deg, #B65B62 0%, #A54D54 100%);
  border-color: rgba(165, 77, 84, 0.5);
  border-top-color: rgba(182, 91, 98, 0.6);
  box-shadow:
    inset 3px 3px 8px rgba(0, 0, 0, 0.2),
    inset 1px 1px 3px rgba(0, 0, 0, 0.15),
    inset -1px -1px 1px rgba(255, 255, 255, 0.15);
}

.record-icon {
  width: 10px;
  height: 10px;
  background: white;
  border-radius: 50%;
  display: inline-block;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
}

/* 暂停按钮 */
.pause-btn {
  background: linear-gradient(135deg, #fff8e1 0%, #ffe082 100%);
  border-color: rgba(255, 220, 130, 0.5);
  border-top-color: rgba(255, 235, 170, 0.6);
  border-left-color: rgba(255, 230, 160, 0.55);
  color: #b8860b;
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  padding: 7px 16px;
  border-radius: 12px;
  box-shadow:
    4px 4px 12px rgba(212, 160, 23, 0.3),
    1px 1px 3px rgba(212, 160, 23, 0.15),
    inset 1px 1px 2px rgba(255, 255, 255, 0.7),
    inset -1px -1px 0 rgba(0, 0, 0, 0.05);
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.6);
}

.pause-btn:hover:not(:disabled) {
  background: linear-gradient(135deg, #fffde7 0%, #ffecb3 100%);
  border-top-color: rgba(255, 240, 180, 0.7);
  box-shadow:
    6px 6px 18px rgba(212, 160, 23, 0.35),
    2px 2px 5px rgba(212, 160, 23, 0.2),
    inset 1px 1px 2px rgba(255, 255, 255, 0.8),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
}

.pause-btn:active:not(:disabled) {
  background: linear-gradient(135deg, #ffe082 0%, #ffd54f 100%);
  border-color: rgba(200, 150, 20, 0.5);
  border-top-color: rgba(210, 160, 30, 0.6);
  box-shadow:
    inset 2px 2px 6px rgba(0, 0, 0, 0.15),
    inset 1px 1px 2px rgba(0, 0, 0, 0.1),
    inset -1px -1px 1px rgba(255, 255, 255, 0.3);
}

/* 继续按钮 */
.resume-btn {
  background: linear-gradient(135deg, #e8f5e9 0%, #a5d6a7 100%);
  border-color: rgba(165, 214, 167, 0.5);
  border-top-color: rgba(200, 230, 200, 0.6);
  border-left-color: rgba(190, 225, 192, 0.55);
  color: #2e7d32;
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  padding: 7px 16px;
  border-radius: 12px;
  box-shadow:
    4px 4px 12px rgba(46, 168, 122, 0.3),
    1px 1px 3px rgba(46, 168, 122, 0.15),
    inset 1px 1px 2px rgba(255, 255, 255, 0.7),
    inset -1px -1px 0 rgba(0, 0, 0, 0.05);
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.6);
}

.resume-btn:hover:not(:disabled) {
  background: linear-gradient(135deg, #f1f8e9 0%, #c8e6c9 100%);
  border-top-color: rgba(210, 240, 210, 0.7);
  box-shadow:
    6px 6px 18px rgba(46, 168, 122, 0.35),
    2px 2px 5px rgba(46, 168, 122, 0.2),
    inset 1px 1px 2px rgba(255, 255, 255, 0.8),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
}

.resume-btn:active:not(:disabled) {
  background: linear-gradient(135deg, #a5d6a7 0%, #81c784 100%);
  border-color: rgba(60, 140, 80, 0.5);
  border-top-color: rgba(70, 150, 90, 0.6);
  box-shadow:
    inset 2px 2px 6px rgba(0, 0, 0, 0.15),
    inset 1px 1px 2px rgba(0, 0, 0, 0.1),
    inset -1px -1px 1px rgba(255, 255, 255, 0.3);
}

/* 停止按钮 */
.stop-btn {
  background: linear-gradient(135deg, #ffffff 0%, #e8e8f0 100%);
  border-color: rgba(255, 255, 255, 0.7);
  border-top-color: rgba(255, 255, 255, 0.9);
  border-left-color: rgba(255, 255, 255, 0.85);
  border-right-color: rgba(200, 200, 210, 0.4);
  border-bottom-color: rgba(190, 190, 200, 0.5);
  color: var(--text-primary);
  gap: 5px;
  font-size: 12px;
  font-weight: 600;
  padding: 7px 16px;
  border-radius: 12px;
  box-shadow:
    4px 4px 12px rgba(0, 0, 0, 0.1),
    1px 1px 3px rgba(0, 0, 0, 0.06),
    inset 1px 1px 2px rgba(255, 255, 255, 0.9),
    inset -1px -1px 0 rgba(0, 0, 0, 0.04);
  text-shadow: 0 1px 0 rgba(255, 255, 255, 0.5);
}

.stop-btn:hover:not(:disabled) {
  background: linear-gradient(135deg, #ffffff 0%, #ededf4 100%);
  border-top-color: rgba(255, 255, 255, 0.95);
  box-shadow:
    6px 6px 18px rgba(0, 0, 0, 0.12),
    2px 2px 5px rgba(0, 0, 0, 0.08),
    inset 1px 1px 2px rgba(255, 255, 255, 0.95),
    inset -1px -1px 0 rgba(0, 0, 0, 0.03);
}

.stop-btn:active:not(:disabled) {
  background: linear-gradient(135deg, #ebebf0 0%, #dedee6 100%);
  border-color: rgba(175, 175, 190, 0.5);
  border-top-color: rgba(190, 190, 205, 0.6);
  box-shadow:
    inset 2px 2px 6px rgba(0, 0, 0, 0.15),
    inset 1px 1px 2px rgba(0, 0, 0, 0.1),
    inset -1px -1px 1px rgba(255, 255, 255, 0.2);
}

/* 辅助按钮(摄像头/麦克风) */
.aux-controls .btn-icon {
  background: linear-gradient(135deg, #ffffff 0%, #e8e8f0 100%);
  border-radius: 10px;
}

.aux-controls .btn-icon.active {
  background: linear-gradient(135deg, #fce4ec 0%, #f8bbd0 100%);
  border-color: rgba(255, 150, 170, 0.4);
  border-top-color: rgba(255, 180, 195, 0.5);
  color: var(--accent);
  box-shadow:
    3px 3px 8px rgba(233, 69, 96, 0.2),
    1px 1px 2px rgba(233, 69, 96, 0.1),
    inset 1px 1px 2px rgba(255, 255, 255, 0.7),
    inset -1px -1px 0 rgba(233, 69, 96, 0.05);
}

.aux-controls .btn-icon.active:hover:not(:disabled) {
  background: linear-gradient(135deg, #fde0e8 0%, #f8c0d0 100%);
}

.aux-controls .btn-icon:disabled {
  opacity: 0.4;
  cursor: not-allowed;
  box-shadow: none;
  transform: none !important;
}

.aux-controls .btn-icon svg {
  filter: drop-shadow(0 1px 1px rgba(0, 0, 0, 0.08));
}
</style>

<style>
/* 液态磨砂玻璃主题 */
html[data-theme="glass"] .recording-controls {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.52) 0%, rgba(255, 255, 255, 0.28) 100%);
  backdrop-filter: blur(22px) saturate(190%);
  -webkit-backdrop-filter: blur(22px) saturate(190%);
  border-top: 1px solid rgba(255, 255, 255, 0.72);
  border-bottom: 1px solid rgba(255, 255, 255, 0.45);
  box-shadow:
    0 4px 16px rgba(45, 40, 90, 0.05),
    inset 0 1px 0 rgba(255, 255, 255, 0.88);
}

html[data-theme="glass"] .recording-controls .aux-controls .btn-icon,
html[data-theme="glass"] .recording-controls .stop-btn {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.68) 0%, rgba(255, 255, 255, 0.4) 100%);
  backdrop-filter: blur(16px) saturate(180%);
  -webkit-backdrop-filter: blur(16px) saturate(180%);
  border: 1px solid rgba(255, 255, 255, 0.8);
  border-top-color: rgba(255, 255, 255, 0.95);
  border-left-color: rgba(255, 255, 255, 0.9);
  box-shadow:
    0 3px 10px rgba(31, 38, 68, 0.06),
    inset 0 1px 0 rgba(255, 255, 255, 0.92);
}

html[data-theme="glass"] .recording-controls .aux-controls .btn-icon:hover:not(:disabled),
html[data-theme="glass"] .recording-controls .stop-btn:hover:not(:disabled) {
  background: linear-gradient(145deg, rgba(255, 255, 255, 0.86) 0%, rgba(255, 255, 255, 0.58) 100%);
  box-shadow:
    0 6px 16px rgba(31, 38, 68, 0.09),
    inset 0 1px 0 rgba(255, 255, 255, 0.98);
}

html[data-theme="glass"] .recording-controls .aux-controls .btn-icon.active {
  background: linear-gradient(145deg, rgba(252, 228, 236, 0.84) 0%, rgba(248, 187, 208, 0.58) 100%);
  border-color: rgba(242, 136, 153, 0.52);
  border-top-color: rgba(255, 255, 255, 0.88);
  box-shadow:
    0 4px 12px rgba(223, 100, 120, 0.22),
    inset 0 1px 0 rgba(255, 255, 255, 0.88);
}

html[data-theme="glass"] .recording-controls .aux-controls .btn-icon.active:hover:not(:disabled) {
  background: linear-gradient(145deg, rgba(253, 224, 232, 0.92) 0%, rgba(248, 192, 208, 0.72) 100%);
}

html[data-theme="glass"] .recording-controls .record-btn {
  border-color: rgba(255, 255, 255, 0.45);
  border-top-color: rgba(255, 255, 255, 0.65);
  box-shadow:
    0 4px 16px rgba(223, 100, 120, 0.34),
    inset 0 1px 1px rgba(255, 255, 255, 0.52);
}

html[data-theme="glass"] .recording-controls .record-btn:hover:not(:disabled) {
  background: linear-gradient(145deg, rgba(253, 242, 244, 0.92) 0%, rgba(247, 221, 226, 0.78) 100%);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
}
</style>
