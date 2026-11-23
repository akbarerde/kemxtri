// Applies the theme before the app renders, so a dark window never flashes
// light: the saved choice, or else the system's. Loaded as a file because
// the CSP blocks inline scripts. Keep in sync with src/lib/theme.ts.
;(function () {
  var dark = window.matchMedia("(prefers-color-scheme: dark)").matches
  try {
    var saved = localStorage.getItem("kemxtri.theme")
    if (saved === "dark") dark = true
    else if (saved === "light") dark = false
  } catch (e) {
    // No storage: the system's theme.
  }
  document.documentElement.classList.toggle("dark", dark)
  document.documentElement.style.colorScheme = dark ? "dark" : "light"
})()
