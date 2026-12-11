import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import de from "./locales/de.json";
import en from "./locales/en.json";

export type AppLanguage = "de" | "en";

export function detectLanguage(): AppLanguage {
  const stored = typeof window !== "undefined" ? window.localStorage.getItem("mct-language") : null;
  if (stored === "de" || stored === "en") return stored;
  const nav = typeof navigator !== "undefined" ? navigator.language.toLowerCase() : "de";
  return nav.startsWith("en") ? "en" : "de";
}

void i18n.use(initReactI18next).init({
  resources: {
    de: { translation: de },
    en: { translation: en },
  },
  lng: detectLanguage(),
  fallbackLng: "de",
  interpolation: { escapeValue: false },
});

if ((import.meta as unknown as { env?: { DEV?: boolean } }).env?.DEV) {
  i18n.on("missingKey", (lng, _ns, key) => {
    console.warn(`[i18n] missing key "${key}" for language "${lng}"`);
  });
}

export function setLanguage(lang: AppLanguage) {
  void i18n.changeLanguage(lang);
  try {
    window.localStorage.setItem("mct-language", lang);
  } catch {
    // storage may be unavailable in restricted webviews
  }
  document.documentElement.lang = lang;
}

export default i18n;
