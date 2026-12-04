import React from "react";
import { Globe, X } from "lucide-react";
import type { LocaleOption } from "../../i18n/types";

const IMPORT_VALUE = "__import_locale__";

interface LanguageSelectorProps {
  locale: string;
  availableLocales: LocaleOption[];
  ariaLabel: string;
  addLanguageOptionLabel: string;
  removeCustomTooltip: string;
  onChangeLocale: (code: string) => void;
  onImportLocale: () => void;
  onRemoveCustomLocale: (code: string) => void;
}

export const LanguageSelector: React.FC<LanguageSelectorProps> = ({
  locale,
  availableLocales,
  ariaLabel,
  addLanguageOptionLabel,
  removeCustomTooltip,
  onChangeLocale,
  onImportLocale,
  onRemoveCustomLocale,
}) => {
  const activeOption = availableLocales.find((l) => l.code === locale);

  return (
    <div className="inline-flex items-center gap-1.5 rounded-lg border border-[#252a36] bg-[#111319] px-2.5 py-1 text-xs text-[#94a3b8]">
      <Globe className="h-3.5 w-3.5 shrink-0 text-[#38bdf8]" />
      <select
        aria-label={ariaLabel}
        value={locale}
        onChange={(e) => {
          const val = e.target.value;
          if (val === IMPORT_VALUE) {
            onImportLocale();
          } else {
            onChangeLocale(val);
          }
        }}
        className="cursor-pointer bg-transparent pr-1 text-xs font-medium text-[#f1f5f9] focus:outline-none"
      >
        {availableLocales.map((opt) => (
          <option
            key={opt.code}
            value={opt.code}
            className="bg-[#111319] text-[#f1f5f9]"
          >
            {opt.nativeName}
          </option>
        ))}
        <option disabled className="bg-[#111319] text-[#64748b]">
          ──────────
        </option>
        <option
          value={IMPORT_VALUE}
          className="bg-[#111319] font-medium text-[#38bdf8]"
        >
          {addLanguageOptionLabel}
        </option>
      </select>

      {activeOption?.isCustom && (
        <button
          type="button"
          title={removeCustomTooltip}
          onClick={() => onRemoveCustomLocale(activeOption.code)}
          className="cursor-pointer rounded p-0.5 text-[#64748b] hover:bg-[#252a36] hover:text-[#f1f5f9]"
        >
          <X className="h-3 w-3" />
        </button>
      )}
    </div>
  );
};
