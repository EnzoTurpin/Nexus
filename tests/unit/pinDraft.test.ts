import { describe, expect, it } from "vitest";

import {
  EMPTY_PIN_DRAFT,
  NO_PIN_ERRORS,
  hasPinErrors,
  ownPin,
  pinDraftErrors,
} from "../../src/features/profileSettings/pinDraft";

describe("pinDraftErrors", () => {
  it("should accept a new PIN without a current one when the profile has none", () => {
    // Act
    const errors = pinDraftErrors(
      { ...EMPTY_PIN_DRAFT, next: "4826", confirmation: "4826" },
      false,
    );

    // Assert
    expect(errors).toEqual(NO_PIN_ERRORS);
  });

  it("should require the current PIN when the profile has one", () => {
    // Act
    const errors = pinDraftErrors({ ...EMPTY_PIN_DRAFT, next: "4826", confirmation: "4826" }, true);

    // Assert
    expect(errors.current).toBe("Saisis ton code PIN actuel.");
  });

  it("should flag only the format when the new PIN is malformed", () => {
    // Act
    const errors = pinDraftErrors({ current: "", next: "12a", confirmation: "" }, false);

    // Assert
    expect([errors.next, errors.confirmation]).toEqual([
      "Le code PIN compte de 4 à 8 chiffres.",
      null,
    ]);
  });
});

describe("hasPinErrors", () => {
  it("should be false when no field has an error", () => {
    expect(hasPinErrors(NO_PIN_ERRORS)).toBe(false);
  });

  it("should be true when one field has an error", () => {
    expect(hasPinErrors({ ...NO_PIN_ERRORS, confirmation: "x" })).toBe(true);
  });
});

describe("ownPin", () => {
  it("should send nothing when the profile has no PIN", () => {
    expect(ownPin("1234", false)).toBeNull();
  });

  it("should send the typed PIN when the profile has one", () => {
    expect(ownPin("1234", true)).toBe("1234");
  });
});
