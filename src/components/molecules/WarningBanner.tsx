import React from "react";
import { Info, AlertTriangle, XCircle } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import type { ConversionWarning } from "../../types/converter";

interface WarningBannerProps {
  warning: ConversionWarning;
}

export const WarningBanner: React.FC<WarningBannerProps> = ({ warning }) => {
  const { translateWarning } = useI18n();

  const styles = {
    info: {
      box: "border-[#3b82f6]/35 bg-[#3b82f6]/12 text-[#bae6fd]",
      Icon: Info,
      iconColor: "text-[#38bdf8]",
    },
    warning: {
      box: "border-[#fbbf24]/35 bg-[#fbbf24]/10 text-[#fde68a]",
      Icon: AlertTriangle,
      iconColor: "text-[#fbbf24]",
    },
    error: {
      box: "border-[#f87171]/35 bg-[#f87171]/10 text-[#fecaca]",
      Icon: XCircle,
      iconColor: "text-[#f87171]",
    },
  }[warning.level];

  const Icon = styles.Icon;

  return (
    <div
      className={`flex items-start gap-2 rounded-lg border px-3 py-2 text-xs leading-relaxed ${styles.box}`}
    >
      <Icon className={`mt-0.5 h-3.5 w-3.5 shrink-0 ${styles.iconColor}`} />
      <span>{translateWarning(warning)}</span>
    </div>
  );
};
