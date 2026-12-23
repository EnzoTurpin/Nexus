import { describe, expect, it } from "vitest";

import { type Inline, markdownInline } from "../../src/features/conversation/markdownInline";

const text = (value: string): Inline => ({ kind: "text", text: value });
const link = (value: string): Inline => ({ kind: "link", text: value });

describe("markdownInline", () => {
  it.each<[string, string, readonly Inline[]]>([
    [
      "bold",
      "Il est **23 h 02**, mercredi",
      [text("Il est "), { kind: "strong", parts: [text("23 h 02")] }, text(", mercredi")],
    ],
    [
      "italic inside bold",
      "**a *b* c**",
      [
        {
          kind: "strong",
          parts: [text("a "), { kind: "emphasis", parts: [text("b")] }, text(" c")],
        },
      ],
    ],
    ["code, whose signs stay", "`**a**`", [{ kind: "code", text: "**a**" }]],
    ["a bold address", "**https://a.fr**", [{ kind: "strong", parts: [link("https://a.fr")] }]],
    [
      "a titled link whose address holds parentheses",
      "[Mercure](https://a.fr/Mercure_(planète))",
      [text("Mercure"), text(" ("), link("https://a.fr/Mercure_(planète)"), text(")")],
    ],
    [
      "italic wholly inside bold",
      "***a***",
      [{ kind: "strong", parts: [{ kind: "emphasis", parts: [text("a")] }] }],
    ],
    ["an address holding stars", "https://a.fr/*b*c", [link("https://a.fr/*b*c")]],
    [
      "a titled link, with its address",
      "[Banque](https://a.fr)",
      [text("Banque"), text(" ("), link("https://a.fr"), text(")")],
    ],
  ])("should format %s", (_name, value, expected) => {
    expect(markdownInline(value)).toEqual(expected);
  });

  it.each([
    ["a mark still open", "Il est **23 h"],
    ["multiplications", "2 * 3 * 4 et 2*3*4"],
    ["powers", "2**10 + 3**4"],
    ["file patterns", "src/**/*.ts et tests/**/*.ts"],
    ["HTML", "<b>gras</b>"],
    ["underscores in a name", "mon_beau_fichier"],
  ])("should leave %s as written", (_name, value) => {
    expect(markdownInline(value)).toEqual([text(value)]);
  });
});
