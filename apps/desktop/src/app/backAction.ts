const closeButtons = ["[data-close-installation]", "[data-close-search]", "[data-close-question]"];

/** Presses a close button if it is on screen and can be used. */
function press(selector: string): boolean {
  const button = document.querySelector<HTMLButtonElement>(`${selector}:not(:disabled)`);
  button?.click();
  return button !== null;
}

/** Back closes only the topmost open thing; with nothing open, it goes home. */
export function backAction(steps: {
  dismissDialog: () => boolean;
  dismissLaunch: () => boolean;
  dismissError: () => boolean;
  goHome: () => void;
}) {
  if (closeButtons.some(press)) return;
  // The dialog is busy. It must not stay open over another page.
  if (document.querySelector(closeButtons.join())) return;
  // An installation that is finishing in the background cannot be closed.
  if (document.querySelector("[data-background-installation]")) return;
  if (steps.dismissDialog() || steps.dismissLaunch()) return;
  if (press("[data-close-profile-picker]") || steps.dismissError()) return;
  steps.goHome();
}
