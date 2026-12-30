import { useEffect, useRef, type RefObject } from "react";

/** Opens a window over the page. When it closes, the focus goes back to where it was. */
export function useDialog(): RefObject<HTMLDialogElement | null> {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const origin = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    return () => {
      element?.close();
      if (origin instanceof HTMLElement && origin.isConnected) origin.focus({ preventScroll: true });
    };
  }, []);
  return dialog;
}

/** A button that was just used can become disabled. Then the focus goes to one that works. */
export function useFocusInDialog(dialog: RefObject<HTMLDialogElement | null>, busy: boolean, content: unknown) {
  useEffect(() => {
    if (busy) return;
    const focused = document.activeElement;
    if (focused === document.body || focused === dialog.current
      || (focused instanceof HTMLButtonElement && focused.disabled)) {
      dialog.current?.querySelector<HTMLButtonElement>("button:not([disabled])")?.focus();
    }
  }, [dialog, busy, content]);
}
