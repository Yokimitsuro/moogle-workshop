/** False when the page is opened in a browser during development. */
export function isDesktopRuntime(): boolean {
  return "__TAURI_INTERNALS__" in window;
}
