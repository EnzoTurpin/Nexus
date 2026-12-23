import { describe, expect, it } from "vitest";

import {
  budgetText,
  monthLabel,
  parseBudget,
} from "../../src/features/profileSettings/budgetFormat";
import { formatDollars } from "../../src/i18n/formatDollars";

describe("parseBudget", () => {
  it.each([
    ["an empty field as no budget", "  ", null],
    ["whole dollars", "15", 15_000_000],
    ["cents after a comma", "12,50", 12_500_000],
    ["cents after a dot", "12.5", 12_500_000],
    ["one cent", "0,01", 10_000],
    ["the largest amount", "99999,99", 99_999_990_000],
  ])("should read %s when typed", (_case, text, micros) => {
    // Act
    const budget = parseBudget(text);

    // Assert
    expect(budget).toEqual({ valid: true, micros });
  });

  it.each([
    ["zero", "0"],
    ["zero cents", "0,00"],
    ["three decimals", "1,005"],
    ["a negative amount", "-5"],
    ["six digits", "100000"],
    ["a currency sign", "15 $"],
    ["letters", "dix"],
  ])("should refuse %s when typed", (_case, text) => {
    // Act
    const budget = parseBudget(text);

    // Assert
    expect(budget).toEqual({ valid: false });
  });
});

describe("budgetText", () => {
  it.each([
    ["no budget", null, ""],
    ["whole dollars", 15_000_000, "15"],
    ["cents", 12_500_000, "12,50"],
  ])("should write %s as it is typed", (_case, micros, text) => {
    // Act
    const written = budgetText(micros);

    // Assert
    expect(written).toBe(text);
  });
});

describe("formatDollars", () => {
  it("should show dollars with two decimals in French", () => {
    // Act
    const shown = formatDollars(9_000_000);

    // Assert
    expect(shown).toMatch(/^9,00\s\$$/);
  });
});

describe("monthLabel", () => {
  it("should name the month and the year in French", () => {
    // Act
    const label = monthLabel(2026, 12);

    // Assert
    expect(label).toBe("décembre 2026");
  });
});
