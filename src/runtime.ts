/** Whether the page runs inside a Tauri webview with the native bridge. */
export function hasTauriBridge(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}
