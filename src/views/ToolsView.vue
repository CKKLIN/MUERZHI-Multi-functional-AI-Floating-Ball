<script setup lang="ts">
// ToolsView.vue —— 工具箱视图，在独立 BrowserWindow 加载（hash 路由 /tools）
import { watchEffect } from 'vue'
import Layout from '../components/Layout.vue'
import ToolsApp from '../components/ToolsApp.vue'
import { t } from '../stores/i18n'

watchEffect(() => {
  document.title = t('customTools.title')
})
</script>

<template>
  <Layout accent="tools">
    <div class="tools-view">
      <ToolsApp />
    </div>
  </Layout>
</template>

<style scoped>
.tools-view {
  flex: 1;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg-surface, #ffffff);
}
</style>

<!-- 自定义工具箱整体配色：温暖莫兰迪落日暖木色调 -->
<style>
html[data-theme="glass"] .tools-view {
  background: transparent !important;
}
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
