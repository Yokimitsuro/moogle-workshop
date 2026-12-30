/** Presses a close button if it is on screen. */
function press(selector: string): boolean {
  const button = document.querySelector<HTMLButtonElement>(selector);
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
  if (press("[data-close-installation]") || press("[data-close-search]") || press("[data-close-tool-question]")) return;
  // An installation that is finishing in the background cannot be closed.
  if (document.querySelector("[data-background-installation]")) return;
  if (steps.dismissDialog() || steps.dismissLaunch()) return;
  if (press("[data-close-profile-picker]") || steps.dismissError()) return;
  steps.goHome();
}
