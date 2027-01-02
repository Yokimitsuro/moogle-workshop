import { afterEach, describe, expect, it, vi } from "vitest";
import { backAction } from "./backAction";

/** The buttons that are on screen, and the ones that were pressed. */
function screen(buttons: { selector: string; disabled?: boolean }[]) {
  const pressed: string[] = [];
  vi.stubGlobal("document", {
    querySelector(wanted: string) {
      const found = buttons.find(({ selector, disabled }) =>
        wanted.split(",").some((one) => one === selector || (one === `${selector}:not(:disabled)` && !disabled)));
      return found ? { click: () => pressed.push(found.selector) } : null;
    },
  });
  const goHome = vi.fn();
  backAction({ dismissDialog: () => false, dismissLaunch: () => false, dismissError: () => false, goHome });
  return { pressed, wentHome: goHome.mock.calls.length > 0 };
}

describe("the back button", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("goes home when nothing is open", () => {
    expect(screen([])).toEqual({ pressed: [], wentHome: true });
  });

  it("cancels a game that is being prepared, although its close button is off", () => {
    const buttons = [{ selector: "[data-close-installation]", disabled: true }, { selector: "[data-close-question]" }];
    expect(screen(buttons)).toEqual({ pressed: ["[data-close-question]"], wentHome: false });
  });

  it("never leaves a busy dialog over another page", () => {
    expect(screen([{ selector: "[data-close-question]", disabled: true }])).toEqual({ pressed: [], wentHome: false });
  });
});
