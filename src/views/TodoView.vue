<script setup lang="ts">
// TodoView.vue —— 待办便签视图，在独立 BrowserWindow 加载（hash 路由 /todo）
import Layout from '../components/Layout.vue'
import TodoApp from '../components/TodoApp.vue'
</script>

<template>
  <Layout accent="todo">
    <div class="todo-view">
      <TodoApp />
    </div>
  </Layout>
</template>

<style scoped>
.todo-view {
  flex: 1;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg-surface, #eaeaec);
}
</style>

<!-- 待办窗口整体配色：温暖中性灰底、莫兰迪烟波蓝点缀。
     这是独立 BrowserWindow，覆盖 :root 只影响本窗口（含 Layout 标题栏），不影响其余应用窗口。 -->
<style>
html[data-theme="glass"] .todo-view {
  background: transparent !important;
}
:root {
  --bg-primary: #f5f5f7;       /* 暖灰 */
  --bg-secondary: #efeff1;
  --bg-surface: #ffffff;
  --bg-hover: #e8e8ed;
  --bg-input: #f5f5f7;
  --text-primary: #1d1d1f;
  --text-secondary: #56565c;
  --text-muted: #8d8d93;
  --accent: #567CE0;           /* 清透矢车菊蓝 */
  --accent-hover: #7B9BF0;
  --accent-bg: rgba(86, 124, 224, 0.13);
  --success: #2FA68C;          /* 薄荷翡翠 */
  --success-bg: rgba(47, 166, 140, 0.13);
  --info: #567CE0;
  --info-bg: rgba(86, 124, 224, 0.13);
  --warning: #DF8E42;
  --warning-bg: rgba(223, 142, 66, 0.13);
  --border: #eaeaef;
  --border-light: #d4d4d9;
  --shadow: 0 1px 2px rgba(0,0,0,0.05), 0 6px 16px rgba(0,0,0,0.05);
  --shadow-lg: 0 4px 8px rgba(0,0,0,0.06), 0 18px 40px rgba(0,0,0,0.12);
  /* 3D 斜切立体：将强调色与渐变映射到矢车菊蓝 */
  --surface-accent: #567CE0;
  --surface-accent-grad: linear-gradient(135deg, #7B9BF0 0%, #567CE0 100%);
  --surface-accent-glow: rgba(86, 124, 224, 0.32);
  --surface-accent-bg: rgba(86, 124, 224, 0.13);
}
</style>
