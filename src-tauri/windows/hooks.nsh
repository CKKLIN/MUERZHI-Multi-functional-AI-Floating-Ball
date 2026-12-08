; NSIS 安装/卸载生命周期钩子（见 tauri.conf.json bundle.windows.nsis.installerHooks）
; 卸载前先调用主程序静默清理 Claude Code / Antigravity / ZCode 中注入的 hooks，
; 避免卸载后各 Agent 因找不到被删掉的 hook 脚本而报错。
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::ExecToLog '"$INSTDIR\muerzhi.exe" --cleanup-hooks'
!macroend
