// src/stores/theme.ts
// 渲染层全局主题单例（'glass' 液态磨砂玻璃 | 'classic' 原先经典主题）。
// 挂载前由 initTheme() 拉取当前主题并写入 <html data-theme="...">，
// 同时订阅 app-theme-changed 事件实现跨窗口实时切换。
import { reactive } from 'vue'
import type { AppTheme } from '../env.d.ts'
import { setTipExpiresAt } from '../utils/tip'

const state = reactive<{ theme: AppTheme }>({
  theme: 'glass',
})

function applyThemeToDom(theme: AppTheme) {
  state.theme = theme
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = theme
  }
}

export function getTheme(): AppTheme {
  return state.theme
}

export function setLocalTheme(theme: AppTheme): void {
  applyThemeToDom(theme)
}

export async function initTheme(): Promise<void> {
  // 默认先标上 glass，避免异步拉取前短暂无属性
  applyThemeToDom(state.theme)
  try {
    const s = await window.muerzhiAPI.getFloatingBallSettings()
    setTipExpiresAt(s?.tipExpiresAt)
    const t: AppTheme = s?.theme === 'classic' ? 'classic' : 'glass'
    applyThemeToDom(t)
    window.muerzhiAPI.onAppThemeChanged((data) => {
      if (data?.theme === 'glass' || data?.theme === 'classic') {
        applyThemeToDom(data.theme)
      }
    })
  } catch (e) {
    console.error('[theme] initTheme error:', e)
  }
}
