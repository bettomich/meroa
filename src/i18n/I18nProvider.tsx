import { createContext, useContext, useMemo, useState, useEffect, type ReactNode } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { savedLanguage, languageFromLocale, persistLanguage, type Language } from "./language";
import en from "../locales/en.json";
import it from "../locales/it.json";

interface TranslationTree {
  [key: string]: string | TranslationTree;
}

interface I18nValue {
  language: Language;
  setLanguage: (language: Language) => void;
  t: (key: string) => string;
  preferenceError: boolean;
}

const resources: Record<Language, TranslationTree> = { en, it };
const I18nContext = createContext<I18nValue | null>(null);

function initialLanguage(): Language {
  const preferred = navigator.languages?.[0] ?? navigator.language;
  return savedLanguage() ?? languageFromLocale(preferred);
}

function resolve(tree: TranslationTree, key: string): string | undefined {
  let current: string | TranslationTree = tree;
  for (const part of key.split(".")) {
    if (typeof current === "string" || !(part in current)) return undefined;
    current = current[part];
  }
  return typeof current === "string" ? current : undefined;
}

export function I18nProvider({ children }: { children: ReactNode }) {
  const [language, updateLanguage] = useState<Language>(initialLanguage);
  const [ready, setReady] = useState(() => !isTauri());
  const [preferenceError, setPreferenceError] = useState(false);
  useEffect(() => {
    let active = true;
    if (!isTauri()) return;
    void (savedLanguage() ? Promise.resolve(savedLanguage()!) : invoke<Language>("system_language"))
      .then((value) => { if (active) updateLanguage(value === "it" ? "it" : "en"); })
      .catch(() => { if (active) updateLanguage("en"); })
      .finally(() => { if (active) setReady(true); });
    return () => { active = false; };
  }, []);
  useEffect(() => { document.documentElement.lang = language; }, [language]);
  const value = useMemo<I18nValue>(() => ({
    language,
    preferenceError,
    setLanguage: (next) => {
      updateLanguage(next);
      setPreferenceError(!persistLanguage(next));
    },
    t: (key) => resolve(resources[language], key) ?? resolve(resources.en, key) ?? key,
  }), [language, preferenceError]);

  return <I18nContext.Provider value={value}>{ready ? children : null}</I18nContext.Provider>;
}

export function useI18n(): I18nValue {
  const value = useContext(I18nContext);
  if (!value) throw new Error("useI18n must be used within I18nProvider");
  return value;
}
