import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { deleteApiKey, fetchApiKeyStatus, setApiKey } from "../../src/services/apiKeyService";
import { answer, mockBackend } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

describe("apiKeyService", () => {
  it("should resolve with the status when the backend answers", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.apiKeyStatus]: answer({ configured: false }) });

    // Act
    const status = fetchApiKeyStatus();

    // Assert
    await expect(status).resolves.toEqual({ configured: false });
  });

  it("should send only the key when saving a key", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.setApiKey]: answer(null) });

    // Act
    await setApiKey("sk-ant-test");

    // Assert
    expect(calls[0]?.args).toEqual({ key: "sk-ant-test" });
  });

  it("should call the deletion command when deleting the key", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.deleteApiKey]: answer(null) });

    // Act
    await deleteApiKey();

    // Assert
    expect(calls[0]?.command).toBe(IPC_COMMANDS.deleteApiKey);
  });
});
