import { clearMocks } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { IPC_EVENTS } from "../../src/constants/IPC_EVENTS";
import {
  fetchAppVersion,
  fetchEmergencyShortcutStatus,
  onEmergencyStop,
} from "../../src/services/appService";
import { IpcFailure } from "../../src/services/ipc/IpcFailure";
import { answer, mockBackend } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

describe("fetchAppVersion", () => {
  it("should call the app_version command when fetching the version", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.appVersion]: answer("1.0.0") });

    // Act
    await fetchAppVersion();

    // Assert
    expect(calls.map((call) => call.command)).toEqual([IPC_COMMANDS.appVersion]);
  });

  it("should resolve with the version when the backend returns a string", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.appVersion]: answer("1.2.3") });

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).resolves.toBe("1.2.3");
  });

  it("should reject with an internal failure when the backend returns a non-string value", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.appVersion]: answer(42) });

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).rejects.toMatchObject({ code: "INTERNAL" });
  });

  it("should reject with an IpcFailure when the backend returns an empty version", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.appVersion]: answer("") });

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).rejects.toBeInstanceOf(IpcFailure);
  });
});

describe("fetchEmergencyShortcutStatus", () => {
  it("should resolve with the status when the backend answers", async () => {
    // Arrange
    const status = { registered: false, shortcut: "control+alt+Escape" };
    mockBackend({ [IPC_COMMANDS.emergencyShortcutStatus]: answer(status) });

    // Act
    const result = fetchEmergencyShortcutStatus();

    // Assert
    await expect(result).resolves.toEqual(status);
  });
});

describe("onEmergencyStop", () => {
  it("should call the handler when the emergency stop event is emitted", async () => {
    // Arrange
    mockBackend({});
    const handler = vi.fn();
    await onEmergencyStop(handler);

    // Act
    await emit(IPC_EVENTS.emergencyStop);

    // Assert
    expect(handler).toHaveBeenCalledOnce();
  });

  it("should stop calling the handler when unsubscribed", async () => {
    // Arrange
    mockBackend({});
    const handler = vi.fn();
    const unlisten = await onEmergencyStop(handler);

    // Act
    unlisten();
    await emit(IPC_EVENTS.emergencyStop);

    // Assert
    expect(handler).not.toHaveBeenCalled();
  });
});
