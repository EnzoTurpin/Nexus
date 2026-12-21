import { describe, expect, it } from "vitest";

import { isApiKeyFormat } from "../../src/features/onboarding/apiKeyFormat";
import { isPinFormat } from "../../src/features/profiles/pinFormat";
import { profileId, profileInitials } from "../../src/features/profiles/profileId";

describe("profileId", () => {
  it.each([
    ["accents and spaces", "Hélène Dupré", [], "helene-dupre"],
    ["a taken identifier", "Maman", ["maman"], "maman-2"],
    ["several taken identifiers", "Maman", ["maman", "maman-2"], "maman-3"],
    ["a Windows reserved name", "Con", [], "profil-con"],
    ["a port name", "COM1", [], "profil-com1"],
    ["no usable character", "😀", [], "profil"],
    ["edge punctuation", "--Léo!!", [], "leo"],
  ])("should derive the identifier from %s", (_case, name, taken, expected) => {
    // Act
    const id = profileId(name, taken);

    // Assert
    expect(id).toBe(expected);
  });

  it("should stay within 32 characters when the name is long and taken", () => {
    // Arrange
    const name = "a".repeat(40);
    const taken = ["a".repeat(32)];

    // Act
    const id = profileId(name, taken);

    // Assert
    expect(id).toBe(`${"a".repeat(30)}-2`);
  });

  it("should not end with a hyphen when truncation cuts after one", () => {
    // Arrange
    const name = `${"a".repeat(31)} b`;

    // Act
    const id = profileId(name, []);

    // Assert
    expect(id).toBe("a".repeat(31));
  });
});

describe("profileInitials", () => {
  it.each([
    ["one word", "Melvyn", "ME"],
    ["two words", "Marie Turpin", "MT"],
    ["an accented name", "élodie", "ÉL"],
    ["surrounding spaces", "  Maman  ", "MA"],
  ])("should build the initials from %s", (_case, name, expected) => {
    // Act
    const initials = profileInitials(name);

    // Assert
    expect(initials).toBe(expected);
  });
});

describe("formats", () => {
  it.each([
    ["4826", true],
    ["12345678", true],
    ["123", false],
    ["123456789", false],
    ["12a4", false],
  ])("should judge the PIN %s valid: %s", (pin, expected) => {
    // Act
    const valid = isPinFormat(pin);

    // Assert
    expect(valid).toBe(expected);
  });

  it.each([
    [`sk-ant-${"x".repeat(20)}`, true],
    [`  sk-ant-${"x".repeat(20)}  `, true],
    ["sk-ant-court", false],
    [`sk-other-${"x".repeat(20)}`, false],
    [`sk-ant-${"x".repeat(10)} ${"x".repeat(10)}`, false],
    [`sk-ant-${"x".repeat(12)}`, false],
    [`sk-ant-${"x".repeat(13)}`, true],
    [`sk-ant-${"x".repeat(249)}`, true],
    [`sk-ant-${"x".repeat(250)}`, false],
    [`sk-ant-${"é".repeat(20)}`, false],
  ])("should judge the API key %s valid: %s", (key, expected) => {
    // Act
    const valid = isApiKeyFormat(key);

    // Assert
    expect(valid).toBe(expected);
  });
});
