import type { LocaleBundle, LocaleOption, TranslationParams } from "./types";

const STORAGE_LOCALE_KEY = "ffbridge_locale";
const STORAGE_CUSTOM_LOCALES_KEY = "ffbridge_custom_locales";
const DEFAULT_FALLBACK_LOCALE = "en";

const builtinModules = import.meta.glob<LocaleBundle>("./locales/*.json", {
  eager: true,
  import: "default",
});

export function getBuiltinLocales(): Record<string, LocaleBundle> {
  const map: Record<string, LocaleBundle> = {};
  for (const [path, bundle] of Object.entries(builtinModules)) {
    const fileCode = path.split("/").pop()?.replace(/\.json$/i, "") ?? "";
    const code = (bundle?._meta?.code || fileCode).trim().toLowerCase();
    if (!code) continue;
    map[code] = {
      ...bundle,
      _meta: {
        code,
        name: bundle._meta?.name || code.toUpperCase(),
        nativeName: bundle._meta?.nativeName || bundle._meta?.name || code,
      },
    };
  }
  return map;
}

export function validateLocaleBundle(raw: unknown): LocaleBundle {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    throw new Error("INVALID_LOCALE_OBJECT");
  }
  const obj = raw as Record<string, unknown>;
  const meta = obj._meta;
  if (!meta || typeof meta !== "object" || Array.isArray(meta)) {
    throw new Error("INVALID_LOCALE_META");
  }
  const metaObj = meta as Record<string, unknown>;
  const code = typeof metaObj.code === "string" ? metaObj.code.trim().toLowerCase() : "";
  const nativeName =
    typeof metaObj.nativeName === "string" ? metaObj.nativeName.trim() : "";
  const name =
    typeof metaObj.name === "string" && metaObj.name.trim()
      ? metaObj.name.trim()
      : nativeName;

  if (!code || !nativeName) {
    throw new Error("INVALID_LOCALE_META_FIELDS");
  }

  const hasTranslationSections = Object.keys(obj).some((k) => k !== "_meta");
  if (!hasTranslationSections) {
    throw new Error("INVALID_LOCALE_EMPTY");
  }

  return {
    ...obj,
    _meta: { code, name, nativeName },
  };
}

export function loadCustomLocales(): Record<string, LocaleBundle> {
  try {
    const raw = localStorage.getItem(STORAGE_CUSTOM_LOCALES_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    if (!parsed || typeof parsed !== "object") return {};
    const valid: Record<string, LocaleBundle> = {};
    for (const val of Object.values(parsed)) {
      try {
        const bundle = validateLocaleBundle(val);
        valid[bundle._meta.code] = bundle;
      } catch {
        // Ignorar entradas corruptas
      }
    }
    return valid;
  } catch {
    return {};
  }
}

export function saveCustomLocales(custom: Record<string, LocaleBundle>): void {
  try {
    localStorage.setItem(STORAGE_CUSTOM_LOCALES_KEY, JSON.stringify(custom));
  } catch {
    // Ignorar si el almacenamiento esta bloqueado
  }
}

export function saveSelectedLocale(code: string): void {
  try {
    localStorage.setItem(STORAGE_LOCALE_KEY, code);
  } catch {
    // Ignorar si el almacenamiento esta bloqueado
  }
}

export function detectInitialLocale(availableCodes: string[]): string {
  const normalized = availableCodes.map((c) => c.toLowerCase());

  try {
    const saved = localStorage.getItem(STORAGE_LOCALE_KEY)?.trim().toLowerCase();
    if (saved && normalized.includes(saved)) {
      return saved;
    }
  } catch {
    // Ignorar si localStorage no esta disponible
  }

  const sysLangs =
    typeof navigator !== "undefined"
      ? navigator.languages && navigator.languages.length > 0
        ? navigator.languages
        : [navigator.language]
      : [];

  for (const lang of sysLangs) {
    if (!lang) continue;
    const lower = lang.toLowerCase();
    if (normalized.includes(lower)) {
      return lower;
    }
    const prefix = lower.split(/[-_]/)[0];
    if (prefix && normalized.includes(prefix)) {
      return prefix;
    }
  }

  return normalized.includes(DEFAULT_FALLBACK_LOCALE)
    ? DEFAULT_FALLBACK_LOCALE
    : normalized[0] ?? DEFAULT_FALLBACK_LOCALE;
}

export function buildLocaleOptions(
  builtin: Record<string, LocaleBundle>,
  custom: Record<string, LocaleBundle>
): LocaleOption[] {
  const merged = new Map<string, LocaleOption>();
  for (const [code, b] of Object.entries(builtin)) {
    merged.set(code, {
      code,
      name: b._meta.name,
      nativeName: b._meta.nativeName,
      isCustom: false,
    });
  }
  for (const [code, b] of Object.entries(custom)) {
    merged.set(code, {
      code,
      name: b._meta.name,
      nativeName: b._meta.nativeName,
      isCustom: true,
    });
  }

  return Array.from(merged.values()).sort((a, b) => {
    if (a.code === "en") return -1;
    if (b.code === "en") return 1;
    return a.nativeName.localeCompare(b.nativeName);
  });
}

function getNestedValue(obj: unknown, path: string): string | null {
  let cur: unknown = obj;
  for (const seg of path.split(".")) {
    if (!cur || typeof cur !== "object" || Array.isArray(cur)) {
      return null;
    }
    cur = (cur as Record<string, unknown>)[seg];
  }
  return typeof cur === "string" ? cur : null;
}

export function resolveTranslation(
  activeBundle: LocaleBundle | undefined,
  fallbackBundle: LocaleBundle | undefined,
  key: string,
  params?: TranslationParams
): string {
  const raw =
    (activeBundle ? getNestedValue(activeBundle, key) : null) ??
    (fallbackBundle ? getNestedValue(fallbackBundle, key) : null) ??
    key;

  if (!params) return raw;
  return raw.replace(/\{\{(\w+)\}\}/g, (_, token: string) => {
    const v = params[token];
    return v !== undefined && v !== null ? String(v) : `{{${token}}}`;
  });
}
