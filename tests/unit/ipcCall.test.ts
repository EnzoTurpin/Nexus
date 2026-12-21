import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { call } from "../../src/services/ipc/call";
import { isString } from "../../src/services/ipc/guards";
import { IpcFailure, toIpcFailure } from "../../src/services/ipc/IpcFailure";
import { answer, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

describe("toIpcFailure", () => {
  it("should keep the code and retry delay when the error follows the contract", () => {
    // Arrange
    const error = { code: "PIN_LOCKED", retryAfterSeconds: 31 };

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure).toMatchObject({ code: "PIN_LOCKED", retryAfterSeconds: 31 });
  });

  it("should keep the HTTP status when the error is an API error", () => {
    // Arrange
    const error = { code: "API_ERROR", status: 529 };

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure.status).toBe(529);
  });

  it("should return an internal failure when the code is unknown", () => {
    // Arrange
    const error = { code: "SOMETHING_ELSE" };

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure.code).toBe("INTERNAL");
  });

  it("should return an internal failure when the error is a plain Error", () => {
    // Arrange
    const error = new Error("détail technique");

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure.code).toBe("INTERNAL");
  });

  it("should return an internal failure when the retry delay is malformed", () => {
    // Arrange
    const error = { code: "PIN_LOCKED", retryAfterSeconds: "31" };

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure.code).toBe("INTERNAL");
  });

  it("should return the same failure when it is already an IpcFailure", () => {
    // Arrange
    const error = new IpcFailure("NETWORK");

    // Act
    const failure = toIpcFailure(error);

    // Assert
    expect(failure).toBe(error);
  });
});

describe("call", () => {
  it("should pass the arguments to the command when invoked with arguments", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.appVersion]: answer("1.0.0") });

    // Act
    await call(IPC_COMMANDS.appVersion, isString, { probe: 1 });

    // Assert
    expect(calls[0]?.args).toEqual({ probe: 1 });
  });

  it("should reject with the contract code when the command fails", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.appVersion]: reject({ code: "STORAGE" }) });

    // Act
    const result = call(IPC_COMMANDS.appVersion, isString);

    // Assert
    await expect(result).rejects.toMatchObject({ code: "STORAGE" });
  });

  it("should reject with an internal failure when the response fails its guard", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.appVersion]: answer({ version: "1.0.0" }) });

    // Act
    const result = call(IPC_COMMANDS.appVersion, isString);

    // Assert
    await expect(result).rejects.toMatchObject({ code: "INTERNAL" });
  });
});
