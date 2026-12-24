/** Morceau d'un texte ; `changed` s'il n'est pas dans le texte comparé. */
export interface TextPart {
  readonly text: string;
  readonly changed: boolean;
}

/** Au-delà, comparer mot à mot figerait la boîte : tout ce qui n'est pas commun aux deux bouts est marqué. */
const MAX_COMPARISONS = 4_000_000;

/** Mots et blancs, dans l'ordre : leur suite redonne le texte. */
function tokensOf(text: string): readonly string[] {
  return text.match(/\s|\S+/gu) ?? [];
}

function commonLength(one: readonly string[], other: readonly string[], fromEnd: boolean): number {
  const limit = Math.min(one.length, other.length);
  let length = 0;
  while (length < limit && at(one, length, fromEnd) === at(other, length, fromEnd)) length += 1;
  return length;
}

function at(tokens: readonly string[], rank: number, fromEnd: boolean): string | undefined {
  return tokens[fromEnd ? tokens.length - 1 - rank : rank];
}

/** Pour chaque mot de `one`, vrai s'il est gardé : plus longue suite de mots commune aux deux. */
function keptTokens(one: readonly string[], other: readonly string[]): readonly boolean[] {
  if (one.length * other.length > MAX_COMPARISONS) return one.map(() => false);
  const width = other.length + 1;
  const lengths = new Uint16Array((one.length + 1) * width);
  const lengthAt = (row: number, column: number) => lengths[row * width + column] ?? 0;
  for (let row = one.length - 1; row >= 0; row -= 1) {
    for (let column = other.length - 1; column >= 0; column -= 1) {
      lengths[row * width + column] =
        one[row] === other[column]
          ? lengthAt(row + 1, column + 1) + 1
          : Math.max(lengthAt(row + 1, column), lengthAt(row, column + 1));
    }
  }
  let column = 0;
  return one.map((token, row) => {
    while (column < other.length && token !== other[column]) {
      if (lengthAt(row, column + 1) < lengthAt(row, column)) return false;
      column += 1;
    }
    if (column === other.length) return false;
    column += 1;
    return true;
  });
}

/** Réunit les morceaux voisins ; un blanc entre deux mots changés l'est aussi. */
function joined(tokens: readonly string[], changed: readonly boolean[]): readonly TextPart[] {
  const parts: { text: string; changed: boolean }[] = [];
  tokens.forEach((token, rank) => {
    const isBetween =
      /^\s$/u.test(token) && changed[rank - 1] === true && changed[rank + 1] === true;
    const isChanged = changed[rank] === true || isBetween;
    const last = parts.at(-1);
    if (last?.changed === isChanged) last.text += token;
    else parts.push({ text: token, changed: isChanged });
  });
  return parts;
}

/**
 * Découpe `text` selon ce qui manque à `other`, par mots entiers. La suite des morceaux redonne `text`,
 * et tout ce qui ne vient pas de `other` est marqué.
 */
export function textChanges(text: string, other: string): readonly TextPart[] {
  const own = tokensOf(text);
  const others = tokensOf(other);
  const start = commonLength(own, others, false);
  const end = commonLength(own.slice(start), others.slice(start), true);
  const kept = keptTokens(
    own.slice(start, own.length - end),
    others.slice(start, others.length - end),
  );
  const changed = own.map((_, rank) => kept[rank - start] === false);
  return joined(own, changed);
}
