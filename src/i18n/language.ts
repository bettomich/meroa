export type Language = "en" | "it";
export const LANGUAGE_STORAGE_KEY = "meroa.language.v1";

export function savedLanguage(): Language | null {
  try {
    const value = window.localStorage.getItem(LANGUAGE_STORAGE_KEY);
    return value === "en" || value === "it" ? value : null;
  } catch { return null; }
}

export function languageFromLocale(locale: string): Language {
  return /^it(?:-|$)/i.test(locale) ? "it" : "en";
}

export function persistLanguage(language: Language): boolean {
  try { window.localStorage.setItem(LANGUAGE_STORAGE_KEY, language); return true; }
  catch { return false; }
}
