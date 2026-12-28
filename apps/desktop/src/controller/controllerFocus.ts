/** Focus loss discards held input; re-entry requires a neutral controller sample. */
export class ControllerFocusGate {
  private armed = false;

  reset(): void { this.armed = false; }

  allow(focused: boolean, pressed: ReadonlySet<unknown>): boolean {
    if (!focused) {
      this.reset();
      return false;
    }
    if (!this.armed) {
      this.armed = pressed.size === 0;
      return false;
    }
    return true;
  }
}

export function canUseController(visible: boolean, documentFocused: boolean, nativeFocused?: boolean): boolean {
  return visible && documentFocused && nativeFocused !== false;
}
