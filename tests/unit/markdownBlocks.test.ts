import { describe, expect, it } from "vitest";

import {
  type Block,
  type ListItem,
  markdownBlocks,
} from "../../src/features/conversation/markdownBlocks";

const item = (text: string, number: number | null = null, children: readonly object[] = []) =>
  expect.objectContaining({ text, number, children }) as ListItem;

describe("markdownBlocks", () => {
  it.each<[string, string, readonly Block[]]>([
    [
      "paragraphs",
      "Un\ndeux\n\nTrois",
      [
        { kind: "paragraph", text: "Un\ndeux" },
        { kind: "paragraph", text: "Trois" },
      ],
    ],
    [
      "a heading",
      "## Titre\nTexte",
      [
        { kind: "heading", text: "Titre" },
        { kind: "paragraph", text: "Texte" },
      ],
    ],
    [
      "a heading ending with a sign",
      "## Apprendre C#",
      [{ kind: "heading", text: "Apprendre C#" }],
    ],
    ["a rule", "* * *", [{ kind: "rule" }]],
    [
      "a list right after a sentence",
      "Voici :\n- un\n- deux",
      [
        { kind: "paragraph", text: "Voici :" },
        { kind: "list", items: [item("un"), item("deux")] },
      ],
    ],
    [
      "a numbered list with blank lines and nested items",
      "1. un\n   - sous\n\n2. deux\n   suite",
      [{ kind: "list", items: [item("un", 1, [item("sous")]), item("deux\nsuite", 2)] }],
    ],
    [
      "code, kept as written",
      "```rust\n- **a**\n\n```\nFin",
      [
        { kind: "code", text: "- **a**\n" },
        { kind: "paragraph", text: "Fin" },
      ],
    ],
    ["code still being written", "```\nlet a", [{ kind: "code", text: "let a" }]],
    ["a table, kept as written", "| a | b |", [{ kind: "paragraph", text: "| a | b |" }]],
    ["a bold line, not a list", "**Lait**", [{ kind: "paragraph", text: "**Lait**" }]],
  ])("should split %s", (_name, text, expected) => {
    expect(markdownBlocks(text)).toEqual(expected);
  });
});
