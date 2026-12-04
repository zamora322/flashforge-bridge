import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from "react";
import type { ConversionWarning } from "../types/converter";
import {
  buildLocaleOptions,
  detectInitialLocale,
  getBuiltinLocales,
  loadCustomLocales,
  resolveTranslation,
  saveCustomLocales,
  saveSelectedLocale,
  validateLocaleBundle,
} from "./loader";
import type { LocaleBundle, LocaleOption, TranslationParams } from "./types";

interface I18nContextValue {
  locale: string;
  availableLocales: LocaleOption[];
  setLocale: (code: string) => void;
  importLocaleJson: (rawJson: string) => { code: string; nativeName: string };
  removeCustomLocale: (code: string) => void;
  t: (key: string, params?: TranslationParams) => string;
  translateWarning: (warning: ConversionWarning) => string;
}

const I18nContext = createContext<I18nContextValue | null>(null);

export const I18nProvider: React.FC<{ children: React.ReactNode }> = ({
  children,
}) => {
  const builtin = useMemo(() => getBuiltinLocales(), []);
  const [customLocales, setCustomLocales] = useState<
    Record<string, LocaleBundle>
  >(() => loadCustomLocales());

  const mergedBundles = useMemo(
    () => ({ ...builtin, ...customLocales }),
    [builtin, customLocales]
  );

  const [locale, setLocaleState] = useState<string>(() =>
    detectInitialLocale(Object.keys({ ...builtin, ...loadCustomLocales() }))
  );

  const availableLocales = useMemo(
    () => buildLocaleOptions(builtin, customLocales),
    [builtin, customLocales]
  );

  const activeBundle = mergedBundles[locale] ?? mergedBundles.en;
  const fallbackBundle = mergedBundles.en;

  const t = useCallback(
    (key: string, params?: TranslationParams) =>
      resolveTranslation(activeBundle, fallbackBundle, key, params),
    [activeBundle, fallbackBundle]
  );

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = t("app.windowTitle");
  }, [locale, t]);

  const setLocale = useCallback(
    (code: string) => {
      const normalized = code.trim().toLowerCase();
      if (!mergedBundles[normalized]) return;
      setLocaleState(normalized);
      saveSelectedLocale(normalized);
    },
    [mergedBundles]
  );

  const importLocaleJson = useCallback(
    (rawJson: string) => {
      const parsed = JSON.parse(rawJson) as unknown;
      const bundle = validateLocaleBundle(parsed);
      const code = bundle._meta.code;

      const updated = { ...customLocales, [code]: bundle };
      setCustomLocales(updated);
      saveCustomLocales(updated);
      setLocaleState(code);
      saveSelectedLocale(code);

      return { code, nativeName: bundle._meta.nativeName };
    },
    [customLocales]
  );

  const removeCustomLocale = useCallback(
    (code: string) => {
      const normalized = code.trim().toLowerCase();
      if (!customLocales[normalized]) return;
      const updated = { ...customLocales };
      delete updated[normalized];
      setCustomLocales(updated);
      saveCustomLocales(updated);

      if (locale === normalized) {
        const nextLocale = builtin[normalized] ? normalized : "en";
        setLocaleState(nextLocale);
        saveSelectedLocale(nextLocale);
      }
    },
    [customLocales, locale, builtin]
  );

  const translateWarning = useCallback(
    (warning: ConversionWarning) => {
      const key = `warnings.${warning.code}`;
      const translated = resolveTranslation(
        activeBundle,
        fallbackBundle,
        key,
        warning.params
      );
      return translated === key ? warning.message : translated;
    },
    [activeBundle, fallbackBundle]
  );

  const value = useMemo<I18nContextValue>(
    () => ({
      locale,
      availableLocales,
      setLocale,
      importLocaleJson,
      removeCustomLocale,
      t,
      translateWarning,
    }),
    [
      locale,
      availableLocales,
      setLocale,
      importLocaleJson,
      removeCustomLocale,
      t,
      translateWarning,
    ]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
};

export function useI18n(): I18nContextValue {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    throw new Error("useI18n debe usarse dentro de I18nProvider");
  }
  return ctx;
}
