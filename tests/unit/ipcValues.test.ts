import { describe, expect, expectTypeOf, it } from "vitest";

import {
  AUTONOMIES,
  BUDGET_STATUSES,
  HISTORY_ROLES,
  CAPABILITIES,
  CLOSED_REASONS,
  CONFIRMATION_ACTIONS,
  IPC_ERROR_CODES,
  RESTART_REASONS,
  RISK_LEVELS,
  TURN_OUTCOMES,
  VOICE_STOP_REASONS,
} from "../../src/constants/IPC_VALUES";
import { fr } from "../../src/i18n/fr";
import { app } from "../../src/i18n/fr/app";
import { ipc } from "../../src/i18n/fr/ipc";
import { confirmation } from "../../src/i18n/fr/confirmation";
import { core } from "../../src/i18n/fr/core";
import { day } from "../../src/i18n/fr/day";
import { conversation } from "../../src/i18n/fr/conversation";
import { routines } from "../../src/i18n/fr/routines";
import { main } from "../../src/i18n/fr/main";
import { memories } from "../../src/i18n/fr/memories";
import { onboarding } from "../../src/i18n/fr/onboarding";
import { pinSettings } from "../../src/i18n/fr/pinSettings";
import { profileSettings } from "../../src/i18n/fr/profileSettings";
import { profiles } from "../../src/i18n/fr/profiles";
import { settings } from "../../src/i18n/fr/settings";
import { tools } from "../../src/i18n/fr/tools";
import { voice } from "../../src/i18n/fr/voice";
import type {
  HistoryRole,
  Autonomy,
  BudgetStatus,
  Capability,
  ConfirmationAction,
  ConfirmationClosedReason,
  IpcErrorCode,
  RestartReason,
  RiskLevel,
  TurnOutcome,
  VoiceStopReason,
} from "../../src/types/Ipc.types";

describe("IPC_VALUES", () => {
  it("should list every value of each contract type when compiled", () => {
    // Vérifié par `tsc` : une valeur oubliée rend les deux types différents.
    expectTypeOf<(typeof AUTONOMIES)[number]>().toEqualTypeOf<Autonomy>();
    expectTypeOf<(typeof BUDGET_STATUSES)[number]>().toEqualTypeOf<BudgetStatus>();
    expectTypeOf<(typeof HISTORY_ROLES)[number]>().toEqualTypeOf<HistoryRole>();
    expectTypeOf<(typeof CAPABILITIES)[number]>().toEqualTypeOf<Capability>();
    expectTypeOf<(typeof RISK_LEVELS)[number]>().toEqualTypeOf<RiskLevel>();
    expectTypeOf<(typeof TURN_OUTCOMES)[number]>().toEqualTypeOf<TurnOutcome>();
    expectTypeOf<(typeof CLOSED_REASONS)[number]>().toEqualTypeOf<ConfirmationClosedReason>();
    expectTypeOf<(typeof RESTART_REASONS)[number]>().toEqualTypeOf<RestartReason>();
    expectTypeOf<(typeof CONFIRMATION_ACTIONS)[number]>().toEqualTypeOf<ConfirmationAction>();
    expectTypeOf<(typeof VOICE_STOP_REASONS)[number]>().toEqualTypeOf<VoiceStopReason>();
    expectTypeOf<(typeof IPC_ERROR_CODES)[number]>().toEqualTypeOf<IpcErrorCode>();
  });

  it("should translate every confirmation action when the interface shows it", () => {
    // Act
    const missing = CONFIRMATION_ACTIONS.filter((action) => !(action in fr));

    // Assert
    expect(missing).toEqual([]);
  });

  it("should translate every error code when the interface shows it", () => {
    // Act
    const missing = IPC_ERROR_CODES.filter((code) => !(`ipc.error.${code}` in fr));

    // Assert
    expect(missing).toEqual([]);
  });

  it("should keep every key when the translation modules are merged", () => {
    // Arrange
    const modules = [
      app,
      onboarding,
      profiles,
      settings,
      main,
      profileSettings,
      pinSettings,
      conversation,
      confirmation,
      core,
      day,
      memories,
      routines,
      tools,
      voice,
      ipc,
    ];

    // Act
    const declared = modules.reduce((count, module) => count + Object.keys(module).length, 0);

    // Assert
    expect(Object.keys(fr)).toHaveLength(declared);
  });
});
