import { describe, expect, it } from "vitest";

import { linkParts } from "../../src/features/conversation/linkParts";

const links = (text: string) =>
  linkParts(text)
    .filter((part) => part.isLink)
    .map((part) => part.text);

describe("linkParts", () => {
  it("should return one text part when there is no address", () => {
    // Act
    const parts = linkParts("Bonjour");

    // Assert
    expect(parts).toEqual([{ text: "Bonjour", isLink: false }]);
  });

  it.each([
    [
      "a sentence",
      "Voir https://a.fr/b, puis (https://c.fr/d).",
      ["https://a.fr/b", "https://c.fr/d"],
    ],
    [
      "balanced parentheses",
      "https://a.fr/Th%C3%A9_(boisson)",
      ["https://a.fr/Th%C3%A9_(boisson)"],
    ],
    ["an encoded final mark", "https://a.fr/D.C%2E", ["https://a.fr/D.C%2E"]],
    ["markdown", "[Thé](https://a.fr/b) et **https://c.fr**", ["https://a.fr/b", "https://c.fr"]],
    ["other schemes", "file:///C:/a javascript:alert(1) ms-settings:privacy", []],
  ])("should find only web addresses when the text has %s", (_name, text, expected) => {
    // Act
    const found = links(text);

    // Assert
    expect(found).toEqual(expected);
  });

  it("should give the text back when parts are joined", () => {
    // Arrange
    const text = "Sources :\nA [https://a.fr](https://a.fr) ; B https://b.fr/?q=1#c.\nFin";

    // Act
    const joined = linkParts(text)
      .map((part) => part.text)
      .join("");

    // Assert
    expect(joined).toBe(text);
  });
});
