const root = document.documentElement;
const STORAGE_KEY = "uimideul-site-theme";
const themeButtons = document.querySelectorAll("[data-theme-choice]");

function applyTheme(theme) {
  root.setAttribute("data-theme", theme);
  themeButtons.forEach((button) => {
    button.setAttribute("aria-pressed", String(button.dataset.themeChoice === theme));
  });
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    void 0;
  }
}

let initial = "system";
try {
  const saved = localStorage.getItem(STORAGE_KEY);
  if (saved === "light" || saved === "dark" || saved === "system") {
    initial = saved;
  }
} catch {
  void 0;
}

applyTheme(initial);

themeButtons.forEach((button) => {
  button.addEventListener("click", () => applyTheme(button.dataset.themeChoice));
});