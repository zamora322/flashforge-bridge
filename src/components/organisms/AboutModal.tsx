import React, { useEffect, useId, useRef } from "react";
import {
  Bug,
  ExternalLink,
  Github,
  RefreshCw,
  Tag,
  X,
} from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import {
  GITHUB_ISSUES_URL,
  GITHUB_REPO_URL,
  RELEASES_LATEST_URL,
} from "../../services/updaterClient";
import { AppLogo } from "../atoms/AppLogo";
import { Badge } from "../atoms/Badge";
import { Button } from "../atoms/Button";
import type { PrinterProfileSpec } from "../../types/converter";

const FALLBACK_PRINTER_NAMES = [
  "Creator 5",
  "Creator 5 Pro",
  "AD5X",
  "Adventurer 5M",
  "Adventurer 5M Pro",
];

interface AboutModalProps {
  open: boolean;
  appVersion: string;
  printers: PrinterProfileSpec[];
  checkingUpdates: boolean;
  onClose: () => void;
  onCheckUpdates: () => void;
  onOpenExternalUrl: (url: string) => void;
}

export const AboutModal: React.FC<AboutModalProps> = ({
  open,
  appVersion,
  printers,
  checkingUpdates,
  onClose,
  onCheckUpdates,
  onOpenExternalUrl,
}) => {
  const { t } = useI18n();
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
    }
  }, [open]);

  const printerNames =
    printers.length > 0
      ? printers.map((p) => p.name.replace(/^Flashforge\s+/i, ""))
      : FALLBACK_PRINTER_NAMES;

  const links = [
    {
      key: "repo",
      label: t("about.githubRepo"),
      url: GITHUB_REPO_URL,
      icon: Github,
    },
    {
      key: "issues",
      label: t("about.reportIssue"),
      url: GITHUB_ISSUES_URL,
      icon: Bug,
    },
    {
      key: "releases",
      label: t("about.releases"),
      url: RELEASES_LATEST_URL,
      icon: Tag,
    },
  ];

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClose={() => {
        if (open) onClose();
      }}
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          onClose();
        }
      }}
      className="m-auto w-[min(92vw,480px)] rounded-2xl border border-[#252a36] bg-[#111319] p-0 text-[#f1f5f9] shadow-2xl backdrop:bg-[#0b0c10]/75 backdrop:backdrop-blur-sm"
    >
      <div className="flex flex-col gap-5 p-6">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-3.5">
            <AppLogo size={40} />
            <div>
              <h2
                id={titleId}
                className="text-base font-bold tracking-tight text-[#f1f5f9]"
              >
                {t("about.title")}
              </h2>
              <div className="mt-1 flex flex-wrap items-center gap-1.5">
                <Badge tone="accent">v{appVersion}</Badge>
                <Badge tone="neutral">
                  <span className="h-1.5 w-1.5 rounded-full bg-[#34d399]" />
                  {t("app.localBadge")}
                </Badge>
              </div>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            aria-label={t("about.closeAria")}
            className="cursor-pointer rounded-lg p-1.5 text-[#94a3b8] transition-colors hover:bg-[#171a22] hover:text-[#f1f5f9] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#38bdf8]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="text-xs leading-relaxed text-[#cbd5e1]">
          {t("about.description")}
        </p>

        <div>
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[#94a3b8]">
            {t("about.supportedPrintersLabel")}
          </span>
          <div className="mt-2 flex flex-wrap gap-1.5">
            {printerNames.map((name) => (
              <span
                key={name}
                className="rounded-lg border border-[#252a36] bg-[#0e1015] px-2.5 py-1 text-[11px] font-medium text-[#cbd5e1]"
              >
                {name}
              </span>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3 rounded-xl border border-[#252a36] bg-[#0e1015] p-3.5 text-xs">
          <div>
            <div className="text-[11px] text-[#64748b]">
              {t("about.authorLabel")}
            </div>
            <div className="mt-0.5 font-medium text-[#f1f5f9]">
              Fernando Zamora García
            </div>
          </div>
          <div>
            <div className="text-[11px] text-[#64748b]">
              {t("about.licenseLabel")}
            </div>
            <div className="mt-0.5 font-medium text-[#f1f5f9]">Apache-2.0</div>
          </div>
        </div>

        <div>
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[#94a3b8]">
            {t("about.linksHeading")}
          </span>
          <div className="mt-2 grid grid-cols-3 gap-2">
            {links.map(({ key, label, url, icon: Icon }) => (
              <button
                key={key}
                type="button"
                onClick={() => onOpenExternalUrl(url)}
                className="flex cursor-pointer items-center justify-center gap-1.5 rounded-lg border border-[#252a36] bg-[#0e1015] px-2.5 py-2 text-[11px] font-medium text-[#cbd5e1] transition-colors hover:border-[#38bdf8]/50 hover:bg-[#171a22] hover:text-[#f1f5f9] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[#38bdf8]"
              >
                <Icon className="h-3.5 w-3.5 shrink-0 text-[#38bdf8]" />
                <span className="truncate">{label}</span>
                <ExternalLink className="h-2.5 w-2.5 shrink-0 text-[#64748b]" />
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between gap-2 border-t border-[#252a36] pt-4">
          <Button
            variant="secondary"
            size="sm"
            onClick={onCheckUpdates}
            disabled={checkingUpdates}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${checkingUpdates ? "animate-spin text-[#38bdf8]" : ""}`}
            />
            {checkingUpdates
              ? t("about.checkingUpdates")
              : t("about.checkUpdates")}
          </Button>

          <Button variant="primary" size="sm" onClick={onClose}>
            {t("about.closeButton")}
          </Button>
        </div>
      </div>
    </dialog>
  );
};
