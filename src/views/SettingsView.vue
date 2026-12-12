// src/views/SettingsView.vue
// 悬浮球设置视图 —— 在独立 BrowserWindow 中加载（hash 路由 /settings）
<script setup lang="ts">
import Layout from '../components/Layout.vue'
import FloatingBallSettingsPanel from '../components/FloatingBallSettingsPanel.vue'
import { t } from '../stores/i18n'
</script>

<template>
  <Layout :title="t('settings.title')" accent="settings">
    <div class="settings-view">
      <FloatingBallSettingsPanel />
    </div>
  </Layout>
</template>

<style scoped>
.settings-view {
  flex: 1;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: transparent;
}
</style>
