# Controller and keyboard

Everything in the window can be used without a mouse.

| Controller | Keyboard | What it does |
|---|---|---|
| D-pad or left stick | Arrow keys | Moves to the nearest control in that direction |
| A / Cross | Enter or Space | Presses the control |
| B / Circle | Escape | Closes the open window or menu, or goes back to the library |

- The focused control scrolls into view and has a bright ring. Disabled and hidden
  controls are skipped.
- A direction repeats after a short delay. The other buttons must be released before they
  work again.
- Inside a window or a menu, the focus does not leave it.
- The file and folder pickers belong to the system, and follow its own rules.

## Only when the window is in front

A connected controller must not move a window that is behind a game. The application
reads it only when its window is visible and has the focus. After coming back to it, or
after connecting a controller, every button must be released once. This way the button that
was used to change window does nothing here.

Each new screen, menu and question must work with only a keyboard and with only a
controller.
