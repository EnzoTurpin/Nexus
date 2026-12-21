import { describe, expect, it } from "vitest";

import { errorMessage } from "../../src/i18n/errorMessage";

describe("errorMessage", () => {
  it.each([
    [
      "the retry delay",
      { code: "PIN_LOCKED", retryAfterSeconds: 31 },
      "Trop d'essais : réessaie dans 31 s.",
    ],
    ["a vague delay", { code: "PIN_LOCKED" }, "Trop d'essais : réessaie dans un moment."],
    ["the HTTP status", { code: "API_ERROR", status: 529 }, "Erreur de l'API (529)."],
    ["an unreadable response", { code: "API_ERROR" }, "Réponse illisible de l'API."],
    ["the internal error text", new Error("pile technique"), "Erreur interne de NEXUS."],
  ])("should show %s when translating the failure", (_case, error, expected) => {
    // Act
    const message = errorMessage(error);

    // Assert
    expect(message).toBe(expected);
  });
});
