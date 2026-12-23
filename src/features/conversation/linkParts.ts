/** Morceau d'un message : du texte, ou une adresse du web. */
export interface TextPart {
  readonly text: string;
  readonly isLink: boolean;
}

const ADDRESS = /https?:\/\/[^\s<>"«»]+/g;
const TRAILING = ".,;:!?'’`*_…";

/** Découpe `text` autour de ses adresses http et https ; mis bout à bout, les morceaux le redonnent. */
export function linkParts(text: string): readonly TextPart[] {
  const parts: TextPart[] = [];
  let end = 0;
  for (const match of text.matchAll(ADDRESS)) {
    const address = trimmed(match[0]);
    if (match.index > end) parts.push({ text: text.slice(end, match.index), isLink: false });
    parts.push({ text: address, isLink: true });
    end = match.index + address.length;
  }
  if (end < text.length) parts.push({ text: text.slice(end), isLink: false });
  return parts;
}

/**
 * Adresse sans la ponctuation de la phrase, ni la mise en forme `[titre](adresse)`, ni une parenthèse
 * ou un crochet final qu'elle n'a pas ouvert.
 */
function trimmed(found: string): string {
  const address = found.split("](")[0] ?? found;
  const count = (sign: string) => address.split(sign).length - 1;
  /** Fermetures en trop, comptées une seule fois : une longue suite ne ralentit pas l'affichage. */
  const extra: Record<string, number> = {
    ")": count(")") - count("("),
    "]": count("]") - count("["),
  };
  let end = address.length;
  for (; end > 0; end -= 1) {
    const last = address.charAt(end - 1);
    const surplus = extra[last] ?? 0;
    if (surplus > 0) extra[last] = surplus - 1;
    else if (!TRAILING.includes(last)) break;
  }
  return address.slice(0, end);
}
