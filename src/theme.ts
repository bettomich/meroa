import { useLayoutEffect, useState } from "react";

const key = "meroa.theme.v1";
const system = window.matchMedia("(prefers-color-scheme: dark)");
export const themes = ["system", "light", "dark"] as const;
export type Theme = typeof themes[number];

function readTheme(): Theme {
  try {
    const value = localStorage.getItem(key);
    if (value === "dark" || value === "light") return value;
  } catch { /* session only */ }
  return "system";
}

export function useTheme() {
  const [theme, setTheme] = useState(readTheme);
  useLayoutEffect(() => {
    const apply = () => {
      document.documentElement.dataset.theme = theme === "system"
        ? system.matches ? "dark" : "light"
        : theme;
    };
    apply();
    if (theme === "system") system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme]);
  return { theme, changeTheme(next: Theme) {
    setTheme(next);
    try { localStorage.setItem(key, next); return true; }
    catch { return false; }
  } };
}
