import React, { useState } from "react";
import { FileUp, FolderOpen, Layers } from "lucide-react";
import { useI18n } from "../../i18n/I18nContext";
import { Button } from "../atoms/Button";

interface DropZoneProps {
  isDragging: boolean;
  onSelectFiles: () => void;
}

export const DropZone: React.FC<DropZoneProps> = ({
  isDragging,
  onSelectFiles,
}) => {
  const { t } = useI18n();
  const [hoverLocal, setHoverLocal] = useState(false);
  const active = isDragging || hoverLocal;

  return (
    <div
      onDragEnter={() => setHoverLocal(true)}
      onDragLeave={() => setHoverLocal(false)}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        setHoverLocal(false);
      }}
      className={`relative flex flex-col items-center justify-center rounded-2xl border-2 border-dashed p-10 text-center transition-all duration-200 ${
        active
          ? "border-[#38bdf8] bg-[#3b82f6]/10 shadow-[0_0_40px_rgba(59,130,246,0.18)]"
          : "border-[#252a36] bg-[#111319]/90 hover:border-[#3b82f6]/55"
      }`}
    >
      <div className="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl border border-[#38bdf8]/30 bg-[#3b82f6]/12 text-[#38bdf8]">
        <FileUp className="h-7 w-7" />
      </div>
      <h2 className="text-lg font-semibold text-[#f1f5f9]">
        {t("dropzone.title")}
      </h2>
      <p className="mt-1.5 max-w-md text-sm text-[#94a3b8]">
        {t("dropzone.subtitle")}
      </p>

      <div className="mt-6 flex flex-wrap items-center justify-center gap-3">
        <Button size="lg" onClick={onSelectFiles}>
          <FolderOpen className="h-4 w-4" />
          {t("dropzone.selectButton")}
        </Button>
      </div>

      <div className="mt-6 flex flex-wrap items-center justify-center gap-5 text-xs text-[#94a3b8]">
        <span className="inline-flex items-center gap-1.5">
          <span className="h-1.5 w-1.5 rounded-full bg-[#34d399]" />
          {t("dropzone.featureLocal")}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="h-1.5 w-1.5 rounded-full bg-[#38bdf8]" />
          {t("dropzone.featurePreserved")}
        </span>
        <span className="inline-flex items-center gap-1.5">
          <Layers className="h-3.5 w-3.5 text-[#38bdf8]" />
          {t("dropzone.featureMulticolor")}
        </span>
      </div>
    </div>
  );
};
