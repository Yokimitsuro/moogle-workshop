# Controller navigation

All app-owned desktop controls must be usable without a mouse. The React input
layer consumes standard-mapped browser Gamepad input and preserves ordinary
keyboard and pointer behavior.

## Default mapping

- D-pad or left stick: move focus spatially between enabled controls.
- A / Cross: activate the focused control.
- B / Circle: close the current error or return focus to the library home.
- Arrow keys: use the same spatial navigation.
- Enter / Space: retain native browser activation.
- Escape: use the same back behavior as B / Circle.

Focus automatically scrolls into view. Disabled and hidden controls are skipped,
and controller focus receives a high-contrast ring. Input is edge-triggered;
directional movement repeats only after an initial delay, while accept and back
require a release before another activation.

The Gamepad API applies only to the application webview. Native file and folder
dialogs are owned by the operating system and retain its accessibility behavior.
Long term, commonly used package imports should also be available through an
app-owned watched folder so routine controller use does not require a native
dialog.

Every new screen, modal, menu, list operation, and destructive confirmation must
be tested with keyboard-only and controller-only navigation before release.
Profile activation, mod enablement, and both priority arrow controls participate
in the same spatial focus graph; unavailable boundary arrows are skipped.
The explicit PatchPlan preview button uses the same focus and activation rules;
the resulting operation report is read-only and introduces no pointer-only action.
