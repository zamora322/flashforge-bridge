import React from "react";
import {
  AlertTriangle,
  ArrowDownToLine,
  ExternalLink,
  RefreshCw,
  X,
} from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { Button } from "../atoms/Button";
import { Spinner } from "../atoms/Spinner";
import type { UpdateState } from "../../types/converter";

interface UpdateBannerProps {
  updateState: UpdateState;
  onInstall: () => void;
  onDismiss: () => void;
  onRetry: () => void;
  onOpenReleases: () => void;
}

export const UpdateBanner: React.FC<UpdateBannerProps> = ({
  updateState,
  onInstall,
  onDismiss,
  onRetry,
  onOpenReleases,
}) => {
  const { t } = useI18n();
  const { status, version, progressPercent, errorMessage, dismissed } =
    updateState;

  if (status === "idle" || status === "checking") {
    return null;
  }

  if ((status === "available" || status === "error") && dismissed) {
    return null;
  }

  if (status === "downloading" || status === "installing") {
    const label =
      status === "installing"
        ? t("updater.installing")
        : typeof progressPercent === "number"
          ? t("updater.downloadingPercent", {
              version: version ?? "",
              percent: progressPercent,
            })
          : t("updater.downloading", { version: version ?? "" });

    return (
      <div className="shrink-0 border-b border-[#38bdf8]/25 bg-[#111827]/95 px-5 py-2.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 text-xs font-medium text-[#e0f2fe]">
            <Spinner size="sm" ariaLabel={t("viewport.loadingAria")} />
            <span>{label}</span>
          </div>
          {typeof progressPercent === "number" && (
            <span className="text-[11px] font-semibold tabular-nums text-[#38bdf8]">
              {progressPercent}%
            </span>
          )}
        </div>
        <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-[#1e293b]">
          {typeof progressPercent === "number" ? (
            <div
              className="h-full rounded-full bg-gradient-to-r from-[#38bdf8] to-[#3b82f6] transition-all duration-200"
              style={{ width: `${Math.max(4, progressPercent)}%` }}
            />
          ) : (
            <div className="h-full w-2/5 rounded-full bg-gradient-to-r from-[#38bdf8] via-[#3b82f6] to-[#38bdf8] animate-ff-indeterminate" />
          )}
        </div>
      </div>
    );
  }

  if (status === "error") {
    return (
      <div className="shrink-0 border-b border-amber-500/30 bg-amber-500/10 px-5 py-2">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 items-center gap-2.5 text-xs text-amber-200">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-400" />
            <div className="min-w-0">
              <span className="font-semibold">{t("updater.errorTitle")}</span>
              {errorMessage && (
                <span className="ml-2 truncate text-amber-300/80">
                  {errorMessage}
                </span>
              )}
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button variant="secondary" size="sm" onClick={onOpenReleases}>
              <ExternalLink className="h-3.5 w-3.5" />
              {t("updater.openGithub")}
            </Button>
            <Button variant="ghost" size="sm" onClick={onRetry}>
              <RefreshCw className="h-3.5 w-3.5" />
              {t("updater.retry")}
            </Button>
            <button
              type="button"
              onClick={onDismiss}
              aria-label={t("updater.dismiss")}
              title={t("updater.dismiss")}
              className="cursor-pointer rounded-md p-1 text-amber-200/70 hover:bg-amber-500/15 hover:text-amber-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="shrink-0 border-b border-[#38bdf8]/30 bg-gradient-to-r from-[#0f172a] via-[#111b2e] to-[#0f172a] px-5 py-2">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-[#38bdf8]/15 text-[#38bdf8]">
            <ArrowDownToLine className="h-4 w-4" />
          </span>
          <div className="min-w-0">
            <div className="text-xs font-semibold text-[#f1f5f9]">
              {t("updater.availableTitle", { version: version ?? "" })}
            </div>
            <div className="text-[11px] text-[#94a3b8]">
              {t("updater.availableSubtitle")}
            </div>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          <Button variant="ghost" size="sm" onClick={onDismiss}>
            {t("updater.later")}
          </Button>
          <Button variant="primary" size="sm" onClick={onInstall}>
            <ArrowDownToLine className="h-3.5 w-3.5" />
            {t("updater.updateNow")}
          </Button>
        </div>
      </div>
    </div>
  );
};
