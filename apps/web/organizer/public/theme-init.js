const scheme = window.matchMedia("(prefers-color-scheme: dark)")
const applyTheme = () => {
  document.documentElement.classList.toggle("dark", scheme.matches)
  document.documentElement.style.colorScheme = scheme.matches ? "dark" : "light"
}
applyTheme()
scheme.addEventListener("change", applyTheme)
