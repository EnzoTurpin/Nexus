import { useCallback, useState } from "react";

import { FormError } from "../../components/FormError";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { fetchMemories } from "../../services/memoryService";
import type { Memory } from "../../types/Ipc.types";
import { LoadedSection } from "../profileSettings/LoadedSection";
import { SETTINGS_SECTIONS } from "../profileSettings/settingsSections";
import { MemoryList } from "./MemoryList";
import { searchMemories } from "./memoryView";
import { useMemories } from "./useMemories";
import "./memories.css";

interface MemoryBrowserProps {
  readonly initial: readonly Memory[];
  readonly labelledBy: string;
  readonly onReload: () => void;
}

function MemoryBrowser({ initial, labelledBy, onReload }: MemoryBrowserProps) {
  const { memories, change, area, action } = useMemories(initial);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState<ReadonlySet<number>>(new Set());
  const markBusy = useCallback((id: number, isBusy: boolean) => {
    setBusy((ids) => new Set(isBusy ? [...ids, id] : [...ids].filter((other) => other !== id)));
  }, []);
  const matches = new Set(searchMemories(memories, query));
  const found = memories.filter((memory) => matches.has(memory) || busy.has(memory.id));
  return (
    <div ref={area} className="memories" role="group" aria-labelledby={labelledBy} tabIndex={-1}>
      {memories.length === 0 ? (
        <p>{t("memories.empty")}</p>
      ) : (
        <TextField label={t("memories.searchLabel")} value={query} onChange={setQuery} />
      )}
      <p className="profile-settings__saved" role="status">
        {change === null ? "" : t(`memories.${change}`)}
        {memories.length > 0 && found.length === 0 ? t("memories.noResult") : ""}
      </p>
      <FormError error={action.error} />
      {action.error === null ? null : (
        <button type="button" className="button button--quiet" onClick={onReload}>
          {t("memories.retry")}
        </button>
      )}
      <MemoryList
        memories={found}
        pending={action.pending}
        onChange={action.run}
        onBusy={markBusy}
      />
    </div>
  );
}

/** Section de ce que NEXUS retient du profil (ADR-0027). */
export function MemorySettings() {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.memories}
      title={t("memories.title")}
      note={t("memories.note")}
      loading={t("memories.loading")}
      retry={t("memories.retry")}
      load={fetchMemories}
    >
      {(memories, titleId, reload) => (
        <MemoryBrowser initial={memories} labelledBy={titleId} onReload={reload} />
      )}
    </LoadedSection>
  );
}
