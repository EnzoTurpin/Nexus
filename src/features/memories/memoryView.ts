import { LOCALE, TIME_ZONE } from "../../i18n/locale";
import { t } from "../../i18n/translate";
import type { Memory } from "../../types/Ipc.types";

/** Souvenirs montrés d'un coup ; le bouton « Afficher plus » en ajoute autant. */
export const MEMORIES_PAGE = 50;
/** Même limite que dans le cœur. */
export const MAX_MEMORY_CHARS = 1_000;

const DATE_FORMAT = new Intl.DateTimeFormat(LOCALE, { dateStyle: "long", timeZone: TIME_ZONE });
const DIACRITICS = /\p{Diacritic}/gu;

function plain(text: string): string {
  return text.normalize("NFD").replace(DIACRITICS, "").replaceAll("’", "'").toLowerCase();
}

/** Souvenirs qui contiennent tous les mots de `query`, sans tenir compte des accents. */
export function searchMemories(memories: readonly Memory[], query: string): readonly Memory[] {
  const words = plain(query).split(/\s+/u).filter(Boolean);
  return memories.filter(({ content }) => {
    const text = plain(content);
    return words.every((word) => text.includes(word));
  });
}

export interface MemorySections {
  /** Groupes d'au moins deux souvenirs qui se ressemblent. */
  readonly similar: readonly (readonly Memory[])[];
  readonly others: readonly Memory[];
}

/** Sépare les souvenirs qui se ressemblent des autres, dans leur ordre. */
export function sectionsOf(memories: readonly Memory[]): MemorySections {
  const groups = new Map<number, Memory[]>();
  for (const memory of memories) {
    if (memory.group === null) continue;
    groups.set(memory.group, [...(groups.get(memory.group) ?? []), memory]);
  }
  // Une recherche peut ne garder qu'un souvenir d'un groupe : il redevient ordinaire.
  const similar = [...groups.values()].filter((group) => group.length > 1);
  const grouped = new Set(similar.flat());
  return { similar, others: memories.filter((memory) => !grouped.has(memory)) };
}

/** Qui a écrit le souvenir, quand, et après la lecture de quoi. */
export function provenance({ writer, outside, updatedAt }: Memory): string {
  const written = t(`memories.writer.${writer ?? "unknown"}`, {
    date: DATE_FORMAT.format(new Date(updatedAt)),
  });
  if (outside.length === 0) return written;
  const sources = outside.map((source) => t(`memories.source.${source}`)).join(", ");
  return `${written}, ${t("memories.after", { sources })}`;
}
