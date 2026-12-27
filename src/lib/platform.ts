// Which system gachamod runs on, and the parts of Settings that only one system has. Elsewhere those panels and
// rows aren't drawn and the searches leave them out, so nothing shows that can't work there. docs/linux.md lists what
// is behind each one.

const agent = typeof navigator === "undefined" ? "" : navigator.userAgent;

/** True on Linux, read from the web view's user agent. The browser demo follows the browser. */
export const onLinux = /linux/i.test(agent) && !/android/i.test(agent);

/** False on Linux and macOS. */
export const onWindows = !onLinux && !/macintosh|mac os x/i.test(agent);

/** Settings panels (route ids) and single rows that need Windows. */
const WINDOWS_ONLY = new Set([
  // .lnk shortcuts on the desktop
  "desktop-shortcuts", "set-quickstart-opens",
  // WebView2's flags, cache, and the rendering log that watches it
  "graphics", "set-gpu", "set-render-log", "set-window-cache",
  // Windows' administrator prompt
  "game-start", "set-admin",
  // a pipe into the running game
  "set-switcher",
  // the user's PATH in the registry
  "set-cli-path",
  // Proton only takes the loader's file with a setting of its own
  "set-pak-loader",
]);

/** Settings panels that only Linux has. */
const LINUX_ONLY = new Set([
  // the command that starts Windows programs
  "runner",
]);

/** Whether a Settings panel or row (by id) works on this system. */
export const runsHere = (id: string | undefined): boolean =>
  !id || ((onWindows || !WINDOWS_ONLY.has(id)) && (onLinux || !LINUX_ONLY.has(id)));
