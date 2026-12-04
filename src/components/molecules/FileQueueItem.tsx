import React from "react";
import { CheckCircle2, AlertCircle, X } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { Spinner } from "../atoms/Spinner";
import type { QueueItem } from "../../types/converter";

interface FileQueueItemProps {
  item: QueueItem;
  selected: boolean;
  onSelect: (id: string) => void;
  onRemove: (id: string) => void;
}

export const FileQueueItem: React.FC<FileQueueItemProps> = ({
  item,
  selected,
  onSelect,
  onRemove,
}) => {
  const { t } = useI18n();
  const thumb = item.inspect.plates[0]?.thumbnailDataUrl;

  return (
    <div
      onClick={() => onSelect(item.id)}
      className={`group flex min-w-[210px] max-w-[260px] shrink-0 cursor-pointer items-center gap-2.5 rounded-xl border px-2.5 py-2 transition-all ${
        selected
          ? "border-[#38bdf8] bg-[#171a22]"
          : "border-[#252a36] bg-[#111319] hover:border-[#3b82f6]/55"
      }`}
    >
      <div className="h-9 w-9 shrink-0 overflow-hidden rounded-lg border border-[#252a36] bg-[#0b0c10]">
        {thumb ? (
          <img
            src={thumb}
            alt={item.inspect.fileName}
            className="h-full w-full object-contain p-0.5"
          />
        ) : (
          <div className="flex h-full w-full items-center justify-center text-[10px] text-[#64748b]">
            3MF
          </div>
        )}
      </div>

      <div className="min-w-0 flex-1">
        <div className="truncate text-xs font-semibold text-[#f1f5f9]">
          {item.inspect.modelTitle}
        </div>
        <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-[#94a3b8]">
          <span>
            {t("queue.platesCount", { count: item.inspect.plates.length })}
          </span>
          <span>·</span>
          <span>
            {t("queue.colorsCount", { count: item.inspect.filaments.length })}
          </span>
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-1">
        {item.status === "converting" && (
          <Spinner size="sm" ariaLabel={t("viewport.loadingAria")} />
        )}
        {item.status === "done" && (
          <CheckCircle2 className="h-4 w-4 text-[#34d399]" />
        )}
        {item.status === "error" && (
          <AlertCircle className="h-4 w-4 text-[#f87171]" />
        )}
        <button
          type="button"
          title={t("queue.removeTooltip")}
          onClick={(e) => {
            e.stopPropagation();
            onRemove(item.id);
          }}
          className="rounded p-0.5 text-[#64748b] opacity-0 transition-opacity hover:bg-[#252a36] hover:text-[#f1f5f9] group-hover:opacity-100"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
};
