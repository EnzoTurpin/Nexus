import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import {
  clearPin,
  createProfile,
  fetchActiveProfile,
  fetchMonthlyUsage,
  fetchProfileSettings,
  listProfiles,
  lockProfile,
  resetPin,
  setPin,
  unlockProfile,
  updateProfileSettings,
} from "../../src/services/profileService";
import { ACTIVE_MELVYN, MAMAN, MELVYN, SETTINGS, USAGE } from "./support/fixtures";
import { answer, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

describe("profileService", () => {
  it("should resolve with the profiles when the backend lists them", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.listProfiles]: answer([MELVYN, MAMAN]) });

    // Act
    const profiles = listProfiles();

    // Assert
    await expect(profiles).resolves.toEqual([MELVYN, MAMAN]);
  });

  it("should send id, display name and PIN when creating a profile", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.createProfile]: answer(MAMAN) });

    // Act
    await createProfile("maman", "Maman", "4826");

    // Assert
    expect(calls[0]?.args).toEqual({ id: "maman", displayName: "Maman", pin: "4826" });
  });

  it("should send a null PIN when unlocking a profile without PIN", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.unlockProfile]: answer(ACTIVE_MELVYN) });

    // Act
    await unlockProfile("melvyn", null);

    // Assert
    expect(calls[0]?.args).toEqual({ id: "melvyn", pin: null });
  });

  it("should reject with the lockout delay when the PIN is locked", async () => {
    // Arrange
    mockBackend({
      [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_LOCKED", retryAfterSeconds: 30 }),
    });

    // Act
    const result = unlockProfile("maman", "0000");

    // Assert
    await expect(result).rejects.toMatchObject({ code: "PIN_LOCKED", retryAfterSeconds: 30 });
  });

  it("should resolve with null when no profile is active", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.activeProfile]: answer(null) });

    // Act
    const profile = fetchActiveProfile();

    // Assert
    await expect(profile).resolves.toBeNull();
  });

  it("should call lock_profile when locking", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.lockProfile]: answer(null) });

    // Act
    await lockProfile();

    // Assert
    expect(calls.map((call) => call.command)).toEqual([IPC_COMMANDS.lockProfile]);
  });

  it("should resolve with the monthly usage when the backend answers", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.monthlyUsage]: answer(USAGE) });

    // Act
    const usage = fetchMonthlyUsage();

    // Assert
    await expect(usage).resolves.toEqual(USAGE);
  });

  it("should resolve with the settings when the backend answers", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.profileSettings]: answer(SETTINGS) });

    // Act
    const settings = fetchProfileSettings();

    // Assert
    await expect(settings).resolves.toEqual(SETTINGS);
  });

  it("should send the settings and the PIN when updating settings", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.updateProfileSettings]: answer(SETTINGS) });
    const input = {
      displayName: "Melvyn",
      autonomy: "free" as const,
      capabilities: ["memory" as const],
      monthlyBudgetMicros: null,
    };

    // Act
    await updateProfileSettings(input, "1234");

    // Assert
    expect(calls[0]?.args).toEqual({ pin: "1234", settings: input });
  });

  it("should send the current and new PIN when setting a PIN", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.setPin]: answer(null) });

    // Act
    await setPin(null, "4826");

    // Assert
    expect(calls[0]?.args).toEqual({ currentPin: null, newPin: "4826" });
  });

  it("should send the current PIN when clearing the PIN", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.clearPin]: answer(null) });

    // Act
    await clearPin("4826");

    // Assert
    expect(calls[0]?.args).toEqual({ currentPin: "4826" });
  });

  it("should send the target and the PIN when resetting another PIN", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.resetPin]: answer(null) });

    // Act
    await resetPin("maman", null);

    // Assert
    expect(calls[0]?.args).toEqual({ targetId: "maman", pin: null });
  });
});
