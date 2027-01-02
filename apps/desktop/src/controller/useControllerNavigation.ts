import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { canUseController, ControllerFocusGate } from "./controllerFocus";

export type Direction = "up" | "down" | "left" | "right";
export type ControllerAction = Direction | "accept" | "back";
type KeyboardAction = Direction | "back";

const FOCUSABLE_SELECTOR = [
  "button:not([disabled])",
  "a[href]",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "summary",
  "[tabindex]:not([tabindex='-1'])",
].join(",");
const DEAD_ZONE = 0.55;
const INITIAL_REPEAT_DELAY_MS = 330;
const REPEAT_INTERVAL_MS = 115;

interface HeldAction {
  down: boolean;
  nextRepeatAt: number;
}

/** What is folded still has a size, but it cannot have the focus. */
const isFolded = (element: HTMLElement) =>
  element.tagName !== "SUMMARY" && element.closest("details:not([open])") !== null;

function focusableElements(): HTMLElement[] {
  const scope = document.querySelector<HTMLDialogElement>("dialog[data-controller-dialog][open]")
    ?? document.querySelector<HTMLElement>("[data-controller-popover]") ?? document;
  return Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR))
    .filter((element) => {
      const style = window.getComputedStyle(element);
      const rect = element.getBoundingClientRect();
      return (
        style.visibility !== "hidden" &&
        style.display !== "none" &&
        rect.width > 0 &&
        rect.height > 0 &&
        !element.closest("[inert]") &&
        !isFolded(element)
      );
    });
}

function isTextEntry(element: EventTarget | null): boolean {
  return (
    element instanceof HTMLInputElement ||
    element instanceof HTMLTextAreaElement ||
    element instanceof HTMLSelectElement ||
    (element instanceof HTMLElement && element.isContentEditable)
  );
}

function markInputMethod(method: "controller" | "keyboard" | "pointer") {
  document.documentElement.dataset.inputMethod = method;
}

function focusElement(element: HTMLElement) {
  element.focus({ preventScroll: true });
  element.scrollIntoView({
    behavior: window.matchMedia("(prefers-reduced-motion: reduce)").matches
      ? "auto"
      : "smooth",
    block: "nearest",
    inline: "nearest",
  });
}

export function directionalScore(
  direction: Direction,
  deltaX: number,
  deltaY: number,
): number | null {
  const primary =
    direction === "left"
      ? -deltaX
      : direction === "right"
        ? deltaX
        : direction === "up"
          ? -deltaY
          : deltaY;
  if (primary <= 1) {
    return null;
  }
  const secondary =
    direction === "left" || direction === "right"
      ? Math.abs(deltaY)
      : Math.abs(deltaX);
  return primary + secondary * 2.4;
}

function moveFocus(direction: Direction) {
  const elements = focusableElements();
  if (!elements.length) {
    return;
  }
  const current =
    document.activeElement instanceof HTMLElement &&
    elements.includes(document.activeElement)
      ? document.activeElement
      : null;
  if (!current) {
    focusElement(elements[0]);
    return;
  }

  const origin = current.getBoundingClientRect();
  const originX = origin.left + origin.width / 2;
  const originY = origin.top + origin.height / 2;
  let best: { element: HTMLElement; score: number } | null = null;
  // Up and down stay in the menu or in the page. Left and right go from one to the other.
  const isVertical = direction === "up" || direction === "down";
  const menu = current.closest(".sidebar");

  for (const element of elements) {
    if (element === current || (isVertical && element.closest(".sidebar") !== menu)) {
      continue;
    }
    const rect = element.getBoundingClientRect();
    const deltaX = rect.left + rect.width / 2 - originX;
    const deltaY = rect.top + rect.height / 2 - originY;
    const score = directionalScore(direction, deltaX, deltaY);
    if (score === null) {
      continue;
    }
    if (!best || score < best.score) {
      best = { element, score };
    }
  }

  if (best) {
    focusElement(best.element);
  }
}

/** The one after `current`. After the last one comes the first. */
export const nextIndex = (current: number, count: number) => count === 0 ? -1 : (current + 1) % count;

/** A page cannot open a list without the mouse or the keyboard, so each press goes to the next choice. */
function chooseNext(list: HTMLSelectElement) {
  list.selectedIndex = nextIndex(list.selectedIndex, list.options.length);
  list.dispatchEvent(new Event("change", { bubbles: true }));
}

function activateFocusedElement() {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement)) {
    moveFocus("down");
    return;
  }
  if (!focusableElements().includes(active)) {
    moveFocus("down");
    return;
  }
  if (active instanceof HTMLSelectElement) chooseNext(active);
  else active.click();
}

export function pressedActions(
  gamepads: readonly (Gamepad | null)[],
): Set<ControllerAction> {
  const actions = new Set<ControllerAction>();
  for (const gamepad of gamepads) {
    if (!gamepad?.connected) {
      continue;
    }
    const horizontal = gamepad.axes[0] ?? 0;
    const vertical = gamepad.axes[1] ?? 0;
    if (gamepad.buttons[12]?.pressed || vertical < -DEAD_ZONE) actions.add("up");
    if (gamepad.buttons[13]?.pressed || vertical > DEAD_ZONE) actions.add("down");
    if (gamepad.buttons[14]?.pressed || horizontal < -DEAD_ZONE) actions.add("left");
    if (gamepad.buttons[15]?.pressed || horizontal > DEAD_ZONE) actions.add("right");
    if (gamepad.buttons[0]?.pressed) actions.add("accept");
    if (gamepad.buttons[1]?.pressed) actions.add("back");
  }
  return actions;
}

export function keyboardAction(key: string): KeyboardAction | null {
  const actions: Partial<Record<string, KeyboardAction>> = {
    ArrowUp: "up",
    ArrowDown: "down",
    ArrowLeft: "left",
    ArrowRight: "right",
    Escape: "back",
  };
  return actions[key] ?? null;
}

/**
 * Adds standard-mapped gamepad and arrow-key navigation to app-owned controls.
 * Native operating-system dialogs retain the accessibility behavior of the OS.
 */
export function useControllerNavigation(onBack: () => void): boolean {
  const [connected, setConnected] = useState(false);
  const onBackRef = useRef(onBack);
  useLayoutEffect(() => { onBackRef.current = onBack; }, [onBack]);

  useEffect(() => {
    let animationFrame = 0;
    const held = new Map<ControllerAction, HeldAction>();
    const focusGate = new ControllerFocusGate();
    let nativeFocused: boolean | undefined;
    let windowFocused = document.hasFocus();
    let disposed = false;
    let focusRevision = 0;
    let unlistenNative: (() => void) | undefined;
    const hasInputFocus = () => canUseController(
      !document.hidden, windowFocused && document.hasFocus(), nativeFocused,
    );
    const resetInput = () => { held.clear(); focusGate.reset(); };
    const onBlur = () => { windowFocused = false; resetInput(); };
    const onFocus = () => { windowFocused = true; resetInput(); };
    const onVisibilityChange = () => { windowFocused = document.hasFocus(); resetInput(); };

    if ("__TAURI_INTERNALS__" in window) {
      nativeFocused = false;
      const appWindow = getCurrentWindow();
      void appWindow.onFocusChanged(({ payload }) => {
        if (disposed) return;
        focusRevision += 1;
        nativeFocused = payload;
        resetInput();
      }).then(async (unlisten) => {
        if (disposed) { unlisten(); return; }
        unlistenNative = unlisten;
        const revision = focusRevision;
        const focused = await appWindow.isFocused();
        if (!disposed && revision === focusRevision) nativeFocused = focused;
      }).catch(() => {
        // DOM focus remains mandatory if the native API is unavailable.
        if (!disposed) nativeFocused = undefined;
      });
    }

    const runAction = (action: ControllerAction) => {
      if (!hasInputFocus()) { resetInput(); return; }
      markInputMethod("controller");
      if (action === "accept") {
        activateFocusedElement();
      } else if (action === "back") {
        onBackRef.current();
      } else {
        moveFocus(action);
      }
    };

    const poll = (now: number) => {
      if (!document.hidden && "getGamepads" in navigator) {
        const gamepads = navigator.getGamepads();
        const hasController = Array.from(gamepads).some(
          (gamepad) => gamepad?.connected,
        );
        setConnected((current) =>
          current === hasController ? current : hasController,
        );
        const pressed = pressedActions(gamepads);
        if (!focusGate.allow(hasInputFocus(), pressed)) {
          held.clear();
          animationFrame = window.requestAnimationFrame(poll);
          return;
        }
        const actions: ControllerAction[] = [
          "up",
          "down",
          "left",
          "right",
          "accept",
          "back",
        ];
        for (const action of actions) {
          const state = held.get(action);
          if (!pressed.has(action)) {
            held.delete(action);
          } else if (!state) {
            runAction(action);
            held.set(action, {
              down: true,
              nextRepeatAt: now + INITIAL_REPEAT_DELAY_MS,
            });
          } else if (
            state.down &&
            now >= state.nextRepeatAt &&
            action !== "accept" &&
            action !== "back"
          ) {
            runAction(action);
            state.nextRepeatAt = now + REPEAT_INTERVAL_MS;
          }
        }
      } else {
        resetInput();
      }
      animationFrame = window.requestAnimationFrame(poll);
    };

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || !hasInputFocus() || isTextEntry(event.target)) {
        return;
      }
      const action = keyboardAction(event.key);
      if (action && action !== "back") {
        event.preventDefault();
        markInputMethod("keyboard");
        moveFocus(action);
      } else if (action === "back") {
        event.preventDefault();
        markInputMethod("keyboard");
        onBackRef.current();
      }
    };
    const onPointerDown = () => markInputMethod("pointer");
    const onGamepadConnection = () => {
      if (hasInputFocus()) markInputMethod("controller");
      resetInput();
      setConnected(true);
    };
    const onGamepadDisconnection = () => {
      resetInput();
      setConnected(
        "getGamepads" in navigator &&
          Array.from(navigator.getGamepads()).some(
            (gamepad) => gamepad?.connected,
          ),
      );
    };

    window.addEventListener("blur", onBlur);
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("gamepadconnected", onGamepadConnection);
    window.addEventListener("gamepaddisconnected", onGamepadDisconnection);
    animationFrame = window.requestAnimationFrame(poll);
    return () => {
      disposed = true;
      unlistenNative?.();
      resetInput();
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.cancelAnimationFrame(animationFrame);
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("gamepadconnected", onGamepadConnection);
      window.removeEventListener("gamepaddisconnected", onGamepadDisconnection);
    };
  }, []);

  return connected;
}
