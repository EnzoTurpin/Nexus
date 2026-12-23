/** Élément d'une liste, avec ceux qu'il contient ; `number` est vide pour une puce. */
export interface ListItem {
  readonly text: string;
  readonly number: number | null;
  readonly children: readonly ListItem[];
}

/** Bloc d'une réponse. Un tableau reste un paragraphe, montré tel qu'il est écrit. */
export type Block =
  | { readonly kind: "paragraph" | "heading" | "code"; readonly text: string }
  | { readonly kind: "list"; readonly items: readonly ListItem[] }
  | { readonly kind: "rule" };

const FENCE = /^\s*(`{3,}|~{3,})([^`]*)$/;
const HEADING = /^ {0,3}#{1,6}\s+(.+?)(?:\s+#+)?\s*$/;
const RULE = /^ {0,3}([-*_])(?:\s*\1){2,}\s*$/;
const ITEM = /^(\s*)(?:[-*+•]|(\d{1,9})[.)])\s+(.+)$/;
/** Au-delà, les éléments restent au même niveau. */
const MAX_DEPTH = 4;

/** Découpe une réponse écrite en Markdown, même encore incomplète, en blocs à afficher. */
export function markdownBlocks(text: string): readonly Block[] {
  const lines = text.split(/\r?\n/);
  const blocks: Block[] = [];
  let at = 0;
  while (at < lines.length) {
    const line = lines[at] ?? "";
    const fence = FENCE.exec(line)?.[1];
    if (fence !== undefined) {
      const end = closing(lines, at + 1, fence);
      blocks.push({ kind: "code", text: lines.slice(at + 1, end).join("\n") });
      at = end + 1;
    } else if (ITEM.test(line) && !RULE.test(line)) {
      const end = listEnd(lines, at);
      blocks.push({ kind: "list", items: listItems(lines.slice(at, end)) });
      at = end;
    } else if (startsBlock(line)) {
      const title = HEADING.exec(line)?.[1];
      if (title !== undefined) blocks.push({ kind: "heading", text: title });
      else if (RULE.test(line)) blocks.push({ kind: "rule" });
      at += 1;
    } else {
      let end = at + 1;
      while (end < lines.length && !startsBlock(lines[end] ?? "")) end += 1;
      blocks.push({ kind: "paragraph", text: lines.slice(at, end).join("\n") });
      at = end;
    }
  }
  return blocks;
}

/** Vrai si `line` finit le paragraphe qui la précède. */
function startsBlock(line: string): boolean {
  return line.trim() === "" || [FENCE, HEADING, RULE, ITEM].some((block) => block.test(line));
}

/** Ligne qui ferme le bloc de code ouvert par `fence`, ou fin du texte s'il s'écrit encore. */
function closing(lines: readonly string[], from: number, fence: string): number {
  const sign = fence.charAt(0);
  const end = lines.findIndex((line, index) => {
    const mark = line.trim();
    return index >= from && mark.length >= fence.length && mark === sign.repeat(mark.length);
  });
  return end === -1 ? lines.length : end;
}

/** Première ligne après la liste : une ligne vide ne la finit que si aucun élément ne suit. */
function listEnd(lines: readonly string[], from: number): number {
  let end = from + 1;
  for (let at = end; at < lines.length; at += 1) {
    const line = lines[at] ?? "";
    if (line.trim() === "") continue;
    const continues = ITEM.test(line) || /^\s{2,}\S/.test(line);
    if (!continues || RULE.test(line) || FENCE.test(line)) break;
    end = at + 1;
  }
  return end;
}

interface OpenItem {
  text: string;
  readonly indent: number;
  readonly number: number | null;
  readonly children: OpenItem[];
}

function listItems(lines: readonly string[]): readonly ListItem[] {
  const roots: OpenItem[] = [];
  /** Du premier niveau au dernier élément lu. */
  const path: OpenItem[] = [];
  for (const line of lines) {
    const [, space = "", number, text = ""] = ITEM.exec(line) ?? [];
    const last = path.at(-1);
    if (text !== "") {
      while (path.length >= MAX_DEPTH || (path.at(-1)?.indent ?? -1) >= space.length) path.pop();
      const item = {
        text,
        indent: space.length,
        number: number === undefined ? null : Number(number),
        children: [],
      };
      (path.at(-1)?.children ?? roots).push(item);
      path.push(item);
    } else if (last !== undefined && line.trim() !== "") {
      last.text += `\n${line.trim()}`;
    }
  }
  return roots;
}
