import { linkParts } from "./linkParts";

/** Morceau d'une ligne : du texte, une adresse, ou un passage mis en forme. */
export type Inline =
  | { readonly kind: "text" | "link" | "code"; readonly text: string }
  | { readonly kind: "strong" | "emphasis"; readonly parts: readonly Inline[] };

/**
 * Dans l'ordre : code, lien titré, gras, italique, adresse. Des étoiles collées à une lettre, un chiffre
 * ou une barre oblique n'ouvrent rien : `2**10` et `src/**` restent entiers.
 */
const MARKS = new RegExp(
  [
    /`([^`\n]+)`/,
    /\[([^\]\n]+)\]\((https?:\/\/(?:[^\s()]|\([^\s()]*\))+)\)/,
    /(?<![\p{L}\p{N}*/])\*\*(?=[^\s/])(.{1,2000}?)(?<=\S)\*\*(?![\p{L}\p{N}*/])/su,
    /(?<![\p{L}\p{N}*/])\*(?=[^\s*/])([^*\n]+)(?<=\S)\*(?![\p{L}\p{N}*/])/u,
    /https?:\/\/[^\s<>"«»]+/,
  ]
    .map((mark) => mark.source)
    .join("|"),
  "gsu",
);

/** Met en forme `text` ; un signe sans son pendant reste affiché. */
export function markdownInline(text: string): readonly Inline[] {
  const parts: Inline[] = [];
  let end = 0;
  for (const match of text.matchAll(MARKS)) {
    if (match.index > end) parts.push({ kind: "text", text: text.slice(end, match.index) });
    parts.push(...marked(match));
    end = match.index + match[0].length;
  }
  if (end < text.length) parts.push({ kind: "text", text: text.slice(end) });
  return parts;
}

function marked(match: RegExpExecArray): readonly Inline[] {
  const [found, code, title, address, strong, emphasis] = match;
  if (code !== undefined) return [{ kind: "code", text: code }];
  if (title !== undefined && address !== undefined) return titled(title, address);
  if (strong !== undefined) return [{ kind: "strong", parts: markdownInline(strong) }];
  if (emphasis !== undefined) return [{ kind: "emphasis", parts: markdownInline(emphasis) }];
  return linkParts(found).map(({ text, isLink }) => ({ kind: isLink ? "link" : "text", text }));
}

/** L'adresse reste visible : un titre trompeur ne peut pas la cacher. */
function titled(title: string, address: string): readonly Inline[] {
  const link: Inline = { kind: "link", text: address };
  if (title === address) return [link];
  return [
    ...markdownInline(title),
    { kind: "text", text: " (" },
    link,
    { kind: "text", text: ")" },
  ];
}
