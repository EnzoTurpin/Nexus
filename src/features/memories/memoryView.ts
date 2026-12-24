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

export interface MemoryRow {
  readonly memory: Memory;
  /** Le souvenir ressemble à ses voisins. */
  readonly similar: boolean;
  /** Première ligne d'un groupe, ou des souvenirs ordinaires qui suivent les groupes. */
  readonly opens: "similar" | "others" | null;
}

/** Lignes de la liste : les groupes de souvenirs qui se ressemblent, puis les autres. */
export function rowsOf(memories: readonly Memory[]): readonly MemoryRow[] {
  const groups = new Map<number, Memory[]>();
  for (const memory of memories) {
    if (memory.group === null) continue;
    groups.set(memory.group, [...(groups.get(memory.group) ?? []), memory]);
  }
  // Une recherche peut ne garder qu'un souvenir d'un groupe : il redevient ordinaire.
  const similar = [...groups.values()].filter((group) => group.length > 1);
  const grouped = new Set(similar.flat());
  const others = memories.filter((memory) => !grouped.has(memory));
  return [
    ...similar.flatMap((group) =>
      group.map((memory, rank) => row(memory, true, rank === 0 ? "similar" : null)),
    ),
    ...others.map((memory, rank) =>
      row(memory, false, rank === 0 && similar.length > 0 ? "others" : null),
    ),
  ];
}

const row = (memory: Memory, similar: boolean, opens: MemoryRow["opens"]): MemoryRow => ({
  memory,
  similar,
  opens,
});

/** Les `count` premières lignes, et la fin du groupe qu'elles couperaient. */
export function firstRows(rows: readonly MemoryRow[], count: number): readonly MemoryRow[] {
  const end = rows.findIndex(({ similar, opens }, rank) => rank >= count && (!similar || opens));
  return end === -1 ? rows : rows.slice(0, end);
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
