import React from "react";
import { FolderOutput, Info, Plus, RefreshCw, Trash2 } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { AppLogo } from "../atoms/AppLogo";
import { Button } from "../atoms/Button";
import { Badge } from "../atoms/Badge";
import { LanguageSelector } from "../molecules/LanguageSelector";

interface HeaderBarProps {
  hasFiles: boolean;
  outputDir: string | null;
  checkingUpdates: boolean;
  hasAvailableUpdate: boolean;
  onAddFiles: () => void;
  onPickOutputDir: () => void;
  onClearOutputDir: () => void;
  onClearQueue: () => void;
  onImportLocale: () => void;
  onCheckUpdates: () => void;
  onOpenAbout: () => void;
}

export const HeaderBar: React.FC<HeaderBarProps> = ({
  hasFiles,
  outputDir,
  checkingUpdates,
  hasAvailableUpdate,
  onAddFiles,
  onPickOutputDir,
  onClearOutputDir,
  onClearQueue,
  onImportLocale,
  onCheckUpdates,
  onOpenAbout,
}) => {
  const {
    locale,
    availableLocales,
    setLocale,
    removeCustomLocale,
    t,
  } = useI18n();

  const shortDir = outputDir
    ? outputDir.split(/[\\/]/).filter(Boolean).slice(-2).join("/")
    : t("header.sameFolder");

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-[#252a36] bg-[#0b0c10]/95 px-5 backdrop-blur">
      <div className="flex items-center gap-3">
        <AppLogo size={32} />
        <div className="flex items-baseline gap-2.5">
          <span className="text-sm font-bold tracking-tight text-[#f1f5f9]">
            {t("app.name")}
          </span>
          <Badge tone="neutral" className="hidden sm:inline-flex">
            <span className="h-1.5 w-1.5 rounded-full bg-[#34d399]" />
            {t("app.localBadge")}
          </Badge>
        </div>
      </div>

      <div className="flex items-center gap-2">
        <Button
          variant="ghost"
          size="sm"
          onClick={onCheckUpdates}
          disabled={checkingUpdates}
          title={t("updater.checkButtonTooltip")}
          aria-label={t("updater.checkButtonTooltip")}
          className="relative px-2"
        >
          <RefreshCw
            className={`h-3.5 w-3.5 ${checkingUpdates ? "animate-spin text-[#38bdf8]" : ""}`}
          />
          {hasAvailableUpdate && !checkingUpdates && (
            <span className="absolute right-1.5 top-1.5 h-2 w-2 rounded-full bg-[#38bdf8] ring-2 ring-[#0b0c10]" />
          )}
        </Button>

        <Button
          variant="ghost"
          size="sm"
          onClick={onOpenAbout}
          title={t("header.aboutButtonTooltip")}
          aria-label={t("header.aboutButtonTooltip")}
          className="px-2"
        >
          <Info className="h-3.5 w-3.5" />
        </Button>

        <LanguageSelector
          locale={locale}
          availableLocales={availableLocales}
          ariaLabel={t("language.selectorLabel")}
          addLanguageOptionLabel={t("language.addLanguageOption")}
          removeCustomTooltip={t("language.removeCustomTooltip")}
          onChangeLocale={setLocale}
          onImportLocale={onImportLocale}
          onRemoveCustomLocale={removeCustomLocale}
        />

        <div className="hidden items-center gap-1 rounded-lg border border-[#252a36] bg-[#111319] px-2.5 py-1 text-xs text-[#94a3b8] md:flex">
          <FolderOutput className="h-3.5 w-3.5 text-[#38bdf8]" />
          <span className="max-w-[180px] truncate" title={outputDir ?? undefined}>
            {t("header.outputLabel")} {shortDir}
          </span>
          <button
            type="button"
            onClick={onPickOutputDir}
            className="ml-1 cursor-pointer text-[#38bdf8] hover:underline"
          >
            {t("header.changeOutput")}
          </button>
          {outputDir && (
            <button
              type="button"
              onClick={onClearOutputDir}
              title={t("header.resetOutputTooltip")}
              className="ml-1 cursor-pointer text-[#64748b] hover:text-[#f1f5f9]"
            >
              ×
            </button>
          )}
        </div>

        <Button variant="secondary" size="sm" onClick={onAddFiles}>
          <Plus className="h-3.5 w-3.5" />
          {t("header.addFiles")}
        </Button>

        {hasFiles && (
          <Button
            variant="ghost"
            size="sm"
            onClick={onClearQueue}
            title={t("header.clearQueueTooltip")}
          >
            <Trash2 className="h-3.5 w-3.5" />
          </Button>
        )}
      </div>
    </header>
  );
};
