// public/windows/theme-sync.js
// 原生静态窗口主题同步：启动读取 get_floating_ball_settings.theme，并监听 app-theme-changed 实时切换 data-theme
(function initNativeThemeSync() {
  function apply(theme) {
    var t = theme === 'classic' ? 'classic' : 'glass';
    document.documentElement.dataset.theme = t;
  }
  // 默认先设为 glass，避免首帧闪烁
  apply('glass');

  function bindTauri() {
    var tauri = window.__TAURI__;
    if (!tauri || !tauri.core || !tauri.event) return false;
    tauri.core.invoke('get_floating_ball_settings').then(function (s) {
      if (s && s.theme) apply(s.theme);
    }).catch(function () {});
    tauri.event.listen('app-theme-changed', function (ev) {
      var p = ev && ev.payload;
      if (p && p.theme) apply(p.theme);
    }).catch(function () {});
    return true;
  }

  if (!bindTauri()) {
    window.addEventListener('DOMContentLoaded', bindTauri);
  }
})();
