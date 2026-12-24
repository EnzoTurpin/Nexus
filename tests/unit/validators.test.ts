import { describe, expect, it } from "vitest";

import { isArrayOf, isCount, isOptional, isRecord, isString } from "../../src/services/ipc/guards";
import { isTurnEvent } from "../../src/services/ipc/turnEvent";
import {
  isActiveProfile,
  isDaySummary,
  isMonthlyUsage,
  isProfileSettings,
  isProfileSummary,
  isTurnOutcome,
} from "../../src/services/ipc/validators";
import { ACTIVE_MELVYN, MELVYN, SETTINGS, USAGE } from "./support/fixtures";

const CONFIRMATION = {
  kind: "confirmationRequested",
  id: 3,
  tool: "memory_remember",
  capability: "memory",
  risk: "reversible",
  action: "tools.memory.remember",
  detail: "Préfère les réponses courtes",
  expiresInSeconds: 120,
};

describe("guards", () => {
  it.each([
    ["an array as a record", isRecord, []],
    ["a negative number as a count", isCount, -1],
    ["a fractional number as a count", isCount, 1.5],
    ["an unsafe integer as a count", isCount, 2 ** 53],
    ["a mixed array as an array of strings", isArrayOf(isString), ["a", 1]],
    ["null as an optional string", isOptional(isString), null],
  ])("should reject %s when validated", (_case, guard, value) => {
    // Arrange
    const validate = guard as (candidate: unknown) => boolean;

    // Act
    const accepted = validate(value);

    // Assert
    expect(accepted).toBe(false);
  });

  it("should accept undefined when the value is optional", () => {
    // Arrange
    const validate = isOptional(isString);

    // Act
    const accepted = validate(undefined);

    // Assert
    expect(accepted).toBe(true);
  });
});

describe("profile validators", () => {
  it.each([
    ["a profile summary", isProfileSummary, MELVYN],
    ["an active profile", isActiveProfile, ACTIVE_MELVYN],
    ["settings without budget", isProfileSettings, { ...SETTINGS, monthlyBudgetMicros: null }],
    ["a known outcome", isTurnOutcome, "toolLimitReached"],
    ["a usage without budget", isMonthlyUsage, { ...USAGE, budgetMicros: null }],
  ])("should accept %s when it follows the contract", (_case, guard, value) => {
    // Arrange
    const validate = guard as (candidate: unknown) => boolean;

    // Act
    const accepted = validate(value);

    // Assert
    expect(accepted).toBe(true);
  });

  it.each([
    ["a summary whose hasPin is a string", isProfileSummary, { ...MELVYN, hasPin: "non" }],
    [
      "an active profile with a malformed reset",
      isActiveProfile,
      { ...ACTIVE_MELVYN, pinResets: [{ resetBy: "maman" }] },
    ],
    [
      "settings with an unknown capability",
      isProfileSettings,
      { ...SETTINGS, capabilities: ["x"] },
    ],
    ["settings with an unknown autonomy", isProfileSettings, { ...SETTINGS, autonomy: "balanced" }],
    ["an unknown outcome", isTurnOutcome, "exploded"],
    ["a usage in month 13", isMonthlyUsage, { ...USAGE, month: 13 }],
    ["a usage in month 0", isMonthlyUsage, { ...USAGE, month: 0 }],
    ["a usage with an unknown status", isMonthlyUsage, { ...USAGE, status: "over" }],
  ])("should reject %s when validated", (_case, guard, value) => {
    // Arrange
    const validate = guard as (candidate: unknown) => boolean;

    // Act
    const accepted = validate(value);

    // Assert
    expect(accepted).toBe(false);
  });
});

describe("isTurnEvent", () => {
  it.each([
    ["a text delta", { kind: "textDelta", text: "Bonjour" }],
    ["an event without fields", { kind: "compacting" }],
    ["a gesture", { kind: "acting", application: "Bloc-notes", gesture: "click" }],
    ["a confirmation without replaced text", CONFIRMATION],
    ["a confirmation with replaced text", { ...CONFIRMATION, replaced: "ancien" }],
    ["a confirmation with a place", { ...CONFIRMATION, place: "C:\\Documents\\a.txt" }],
    ["a restart", { kind: "conversationRestarted", reason: "historyUnreadable" }],
  ])("should accept %s when it follows the contract", (_case, value) => {
    // Act
    const accepted = isTurnEvent(value);

    // Assert
    expect(accepted).toBe(true);
  });

  it.each([
    ["a confirmation with an unknown action", { ...CONFIRMATION, action: "tools.files.delete" }],
    ["an unknown kind", { kind: "explode" }],
    ["a kind inherited from Object", { kind: "toString" }],
    [
      "a closed confirmation with an unknown reason",
      { kind: "confirmationClosed", id: 3, reason: "x" },
    ],
    ["a string", "textDelta"],
  ])("should reject %s when validated", (_case, value) => {
    // Act
    const accepted = isTurnEvent(value);

    // Assert
    expect(accepted).toBe(false);
  });
});

describe("isDaySummary", () => {
  it.each([
    ["a full summary", { text: "gâteau", dueAt: "2026-12-23T18:00:00Z" }, "2026-12-24", true],
    ["an empty summary", null, null, true],
    ["a reminder without instant", { text: "gâteau" }, null, false],
    ["a numeric due date", null, 20261224, false],
  ])("should judge %s when validated", (_case, nextReminder, nextTaskDue, expected) => {
    // Act
    const accepted = isDaySummary({ nextReminder, openTasks: 2, nextTaskDue });

    // Assert
    expect(accepted).toBe(expected);
  });
});
