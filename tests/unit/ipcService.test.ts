import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { fetchAppVersion } from "../../src/services/ipcService";

afterEach(() => {
  clearMocks();
});

describe("fetchAppVersion", () => {
  it("should call the app_version command when fetching the version", async () => {
    // Arrange
    const calls: string[] = [];
    mockIPC((command) => {
      calls.push(command);
      return "1.0.0";
    });

    // Act
    await fetchAppVersion();

    // Assert
    expect(calls).toEqual([IPC_COMMANDS.appVersion]);
  });

  it("should resolve with the version when the backend returns a string", async () => {
    // Arrange
    mockIPC(() => "1.2.3");

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).resolves.toBe("1.2.3");
  });

  it("should reject when the backend returns a non-string value", async () => {
    // Arrange
    mockIPC(() => 42);

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).rejects.toThrow(TypeError);
  });

  it("should reject when the backend returns an empty version", async () => {
    // Arrange
    mockIPC(() => "");

    // Act
    const version = fetchAppVersion();

    // Assert
    await expect(version).rejects.toThrow(TypeError);
  });
});
