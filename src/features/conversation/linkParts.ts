/** Morceau d'un message : du texte, ou une adresse du web. */
export interface TextPart {
  readonly text: string;
  readonly isLink: boolean;
}

const ADDRESS = /https?:\/\/[^\s<>"«»]+/g;
const TRAILING = /[.,;:!?'’`*_…]$/;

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

/** Adresse sans la ponctuation de la phrase, ni la mise en forme `[titre](adresse)`. */
function trimmed(found: string): string {
  let address = found.split("](")[0] ?? found;
  while (TRAILING.test(address) || closesNothing(address)) address = address.slice(0, -1);
  return address;
}

/** Vrai si `address` finit par une parenthèse ou un crochet qu'elle n'a pas ouvert. */
function closesNothing(address: string): boolean {
  const last = address.at(-1);
  if (last !== ")" && last !== "]") return false;
  const opening = last === ")" ? "(" : "[";
  return address.split(last).length > address.split(opening).length;
}
