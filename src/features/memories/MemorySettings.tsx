import { useState } from "react";

import { FormError } from "../../components/FormError";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { fetchMemories } from "../../services/memoryService";
import type { Memory } from "../../types/Ipc.types";
import { LoadedSection } from "../profileSettings/LoadedSection";
import { SETTINGS_SECTIONS } from "../profileSettings/settingsSections";
import { MemoryItem } from "./MemoryItem";
import { MEMORIES_PAGE, searchMemories, sectionsOf } from "./memoryView";
import { useMemories } from "./useMemories";
import "./memories.css";

interface MemoryListsProps {
  readonly memories: readonly Memory[];
  readonly pending: boolean;
  readonly onChange: (memory: Memory, content: string | null) => void;
}

/** Les souvenirs qui se ressemblent d'abord, groupe par groupe, puis les autres. */
function MemoryLists({ memories, pending, onChange }: MemoryListsProps) {
  const [shown, setShown] = useState(MEMORIES_PAGE);
  const { similar, others } = sectionsOf(memories);
  const list = (items: readonly Memory[]) => (
    <ul className="memories__list">
      {items.map((memory) => (
        <MemoryItem
          // Corrigé, un souvenir revient à la lecture.
          key={`${String(memory.id)} ${memory.updatedAt} ${memory.content}`}
          memory={memory}
          pending={pending}
          onCorrect={onChange}
          onForget={(forgotten) => {
            onChange(forgotten, null);
          }}
        />
      ))}
    </ul>
  );
  return (
    <>
      {similar.map((group) => (
        <div key={group[0]?.group} className="memories__group">
          <p>{t("memories.similar")}</p>
          {list(group)}
        </div>
      ))}
      {similar.length > 0 && others.length > 0 ? (
        <h4 className="memories__heading">{t("memories.others")}</h4>
      ) : null}
      {others.length > 0 ? list(others.slice(0, shown)) : null}
      {others.length > shown ? (
        <button
          type="button"
          className="button button--quiet"
          onClick={() => {
            setShown((count) => count + MEMORIES_PAGE);
          }}
        >
          {t("memories.more")}
        </button>
      ) : null}
    </>
  );
}

interface MemoryBrowserProps {
  readonly initial: readonly Memory[];
  readonly labelledBy: string;
  readonly onReload: () => void;
}

function MemoryBrowser({ initial, labelledBy, onReload }: MemoryBrowserProps) {
  const { memories, change, area, action } = useMemories(initial);
  const [query, setQuery] = useState("");
  const found = searchMemories(memories, query);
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
      <MemoryLists memories={found} pending={action.pending} onChange={action.run} />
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
