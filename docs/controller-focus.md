# Controller input focus

Gamepad navigation requires a visible document with keyboard focus. In the
desktop app, Tauri window focus is checked too. A connected controller is not
permission to control a background window.

Blur, visibility changes, native focus changes and controller reconnects clear
repeat state. After startup or returning to the window, all mapped buttons and
axes must first reach neutral. Holding A/B or a direction while switching from
another application cannot trigger an action on re-entry.

Native event listeners and animation frames are removed on hook cleanup,
including native listeners whose asynchronous registration completes after
unmount. The browser preview uses the same document-focus gate without Tauri.

Regression tests cover foreground/hidden/native focus and neutral re-arming.
Real Alt-Tab, minimize, native file dialogs and Steam Deck overlay checks remain
manual validation items; no hardware support claim is made by the unit fixtures.
# Stable navigation across dialogs

The input polling/listener lifetime no longer depends on the changing Back
callback. A ref supplies the latest action without reinitializing the controller
gate on dialog changes. Only actual focus loss, visibility/connection changes or
initialization require release-to-neutral. Dialogs explicitly focus an enabled
control once saving finishes, including when focus was on the dialog itself.
Hardware behavior for the user's controller still needs confirmation.
