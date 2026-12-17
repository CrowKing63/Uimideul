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

const releaseInfo = document.getElementById("release-info");
const RELEASE_API = "https://api.github.com/repos/CrowKing63/Uimideul/releases/latest";

function formatMb(bytes) {
  return Math.round(bytes / 1e6);
}

async function loadReleaseInfo() {
  if (!releaseInfo) return;
  try {
    const response = await fetch(RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) return;
    const data = await response.json();
    const version = String(data.tag_name || "").replace(/^v/, "");
    if (!version) return;
    const assets = Array.isArray(data.assets) ? data.assets : [];
    const portable = assets.find((asset) => /portable/i.test(asset.name) && /\.zip$/i.test(asset.name));
    const setup = assets.find((asset) => /setup/i.test(asset.name) && /\.exe$/i.test(asset.name));
    const parts = ["v" + version];
    if (portable) parts.push("포터블 ZIP " + formatMb(portable.size) + " MB");
    if (setup) parts.push("설치 프로그램 " + formatMb(setup.size) + " MB");
    releaseInfo.textContent = " · " + parts.join(" · ");
  } catch {
    void 0;
  }
}

loadReleaseInfo();