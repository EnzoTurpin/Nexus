import { describe, expect, it } from "vitest";

import { delayText } from "../../src/i18n/delayText";

describe("delayText", () => {
  it.each([
    [59, "59 s"],
    [60, "1 min"],
    [61, "2 min"],
    [3541, "1 h"],
    [3600, "1 h"],
  ])("should round up when the delay is %i seconds", (seconds, expected) => {
    // Act
    const text = delayText(seconds);

    // Assert
    expect(text).toBe(expected);
  });
});
