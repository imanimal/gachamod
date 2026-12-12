// Which system gachamod runs on, and the parts of Settings that need Windows. Off Windows those panels and rows
// aren't drawn and the searches leave them out, so nothing shows that can't work there. docs/linux.md lists what is
// behind each one.

/** False on Linux and macOS, read from the web view's user agent. The browser demo follows the browser. */
export const onWindows = typeof navigator === "undefined" || !/linux|macintosh|mac os x/i.test(navigator.userAgent);

/** Settings panels (route ids) and single rows that need Windows. */
const WINDOWS_ONLY = new Set([
  // .lnk shortcuts on the desktop
  "desktop-shortcuts", "set-quickstart-opens", "set-quickstart-after",
  // the registry's link handler and file type
  "integrations", "set-links", "set-files",
  // WebView2's flags, cache, and the rendering log that watches it
  "graphics", "set-gpu", "set-render-log", "set-window-cache",
  // Windows' administrator prompt
  "game-start", "set-admin",
]);

/** Whether a Settings panel or row (by id) works on this system. */
export const runsHere = (id: string | undefined): boolean => onWindows || !id || !WINDOWS_ONLY.has(id);
