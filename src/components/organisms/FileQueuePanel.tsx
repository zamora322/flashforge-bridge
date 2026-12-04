import React from "react";
import { Play } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { Button } from "../atoms/Button";
import { FileQueueItem } from "../molecules/FileQueueItem";
import type { QueueItem } from "../../types/converter";

interface FileQueuePanelProps {
  items: QueueItem[];
  selectedId: string | null;
  isBatchConverting: boolean;
  onSelect: (id: string) => void;
  onRemove: (id: string) => void;
  onConvertAll: () => void;
}

export const FileQueuePanel: React.FC<FileQueuePanelProps> = ({
  items,
  selectedId,
  isBatchConverting,
  onSelect,
  onRemove,
  onConvertAll,
}) => {
  const { t } = useI18n();

  if (items.length <= 1) return null;

  const pendingCount = items.filter((i) => i.status !== "done").length;

  return (
    <div className="flex shrink-0 items-center justify-between gap-3 border-b border-[#252a36] bg-[#111319]/85 px-5 py-2.5">
      <div className="flex min-w-0 flex-1 items-center gap-2.5 overflow-x-auto pb-0.5">
        {items.map((item) => (
          <FileQueueItem
            key={item.id}
            item={item}
            selected={item.id === selectedId}
            onSelect={onSelect}
            onRemove={onRemove}
          />
        ))}
      </div>

      <Button
        size="sm"
        disabled={isBatchConverting || items.length === 0}
        onClick={onConvertAll}
        className="shrink-0"
      >
        <Play className="h-3.5 w-3.5" />
        {isBatchConverting
          ? t("queue.converting")
          : pendingCount > 0
            ? t("queue.convertAll", { count: items.length })
            : t("queue.reconvertAll", { count: items.length })}
      </Button>
    </div>
  );
};
