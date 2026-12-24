import { describe, expect, it } from "vitest";

import { textChanges } from "../../src/features/conversation/textChanges";

/** Morceaux marqués de `text`, comparé à `other`. */
function marked(text: string, other: string): readonly string[] {
  return textChanges(text, other)
    .filter((part) => part.changed)
    .map((part) => part.text);
}

describe("textChanges", () => {
  it("should mark whole words when only some letters differ", () => {
    // Act
    const words = marked("Maman aime le café noir", "Maman aime le thé noir");

    // Assert
    expect(words).toEqual(["café"]);
  });

  it("should mark each passage when both ends and the middle change", () => {
    // Act
    const words = marked("Virement à FR22 pour Paul demain.", "virement à FR11 pour Paul demain!");

    // Assert
    expect(words).toEqual(["Virement", "FR22", "demain."]);
  });

  it("should join neighbouring words when both change", () => {
    // Act
    const words = marked("un DEUX TROIS quatre", "un deux trois quatre");

    // Assert
    expect(words).toEqual(["DEUX TROIS"]);
  });

  it("should mark only what is added when the rest is the same", () => {
    // Act
    const words = marked("lait\npain", "lait");

    // Assert
    expect(words).toEqual(["\npain"]);
  });

  it("should mark nothing when the text only lost words", () => {
    // Act
    const words = marked("lait", "lait\npain");

    // Assert
    expect(words).toEqual([]);
  });

  it("should mark the line break when it replaces a space", () => {
    // Act
    const words = marked("Payer Paul\nAnnuler", "Payer Paul Annuler");

    // Assert
    expect(words).toEqual(["\n"]);
  });

  it("should mark everything when the texts share nothing", () => {
    // Act
    const parts = textChanges("pain", "lait");

    // Assert
    expect(parts).toEqual([{ text: "pain", changed: true }]);
  });

  it("should not split a character when it takes two code units", () => {
    // Act
    const words = marked("a 😀 b", "a 😁 b");

    // Assert
    expect(words).toEqual(["😀"]);
  });

  it("should give back the whole text when its parts are joined", () => {
    // Arrange
    const text = "  début  milieu\n\nfin ";

    // Act
    const parts = textChanges(text, " début autre\nmilieu fin");

    // Assert
    expect(parts.map((part) => part.text).join("")).toBe(text);
  });

  it("should mark the whole middle when the texts are too long to compare", () => {
    // Arrange
    const words = (letter: string) => Array.from({ length: 2_000 }, () => letter).join(" ");

    // Act
    const parts = marked(`début ${words("a")} fin`, `début ${words("b")} fin`);

    // Assert
    expect(parts).toEqual([words("a")]);
  });
});
