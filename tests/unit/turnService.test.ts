import type { Channel } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import {
  answerConfirmation,
  cancelTurn,
  newConversation,
  sendMessage,
  type TurnListener,
} from "../../src/services/turnService";
import type { TurnEvent } from "../../src/types/Ipc.types";
import { answer, type Handler, mockBackend } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

interface TauriInternals {
  runCallback: (id: number, data: unknown) => void;
}

/** Fait émettre `messages` par le canal du tour, dans l'ordre, puis rend `outcome`. */
function streaming(messages: readonly unknown[], outcome: string): Handler {
  return (args) => {
    const channel = (args as { onEvent: Channel }).onEvent;
    const internals = (window as unknown as { __TAURI_INTERNALS__: TauriInternals })
      .__TAURI_INTERNALS__;
    messages.forEach((message, index) => {
      internals.runCallback(channel.id, { index, message });
    });
    return outcome;
  };
}

const IGNORE: TurnListener = { onEvent: () => undefined, onInvalidEvent: () => undefined };

function collector(events: TurnEvent[], invalid: { count: number } = { count: 0 }): TurnListener {
  return {
    onEvent: (event) => events.push(event),
    onInvalidEvent: () => {
      invalid.count += 1;
    },
  };
}

describe("sendMessage", () => {
  it("should report each invalid event when the backend sends one", async () => {
    // Arrange
    const invalid = { count: 0 };
    mockBackend({
      [IPC_COMMANDS.sendMessage]: streaming(
        [{ kind: "explode" }, { kind: "textDelta" }],
        "completed",
      ),
    });

    // Act
    await sendMessage("Salut", collector([], invalid));

    // Assert
    expect(invalid.count).toBe(2);
  });

  it("should relay the turn events in order when the backend streams them", async () => {
    // Arrange
    const events: TurnEvent[] = [];
    mockBackend({
      [IPC_COMMANDS.sendMessage]: streaming(
        [
          { kind: "textDelta", text: "Bon" },
          { kind: "textDelta", text: "jour" },
        ],
        "completed",
      ),
    });

    // Act
    await sendMessage("Salut", collector(events));

    // Assert
    expect(events).toEqual([
      { kind: "textDelta", text: "Bon" },
      { kind: "textDelta", text: "jour" },
    ]);
  });

  it("should drop an event when it does not match the contract", async () => {
    // Arrange
    const events: TurnEvent[] = [];
    mockBackend({
      [IPC_COMMANDS.sendMessage]: streaming(
        [{ kind: "explode" }, { kind: "compacting" }],
        "completed",
      ),
    });

    // Act
    await sendMessage("Salut", collector(events));

    // Assert
    expect(events).toEqual([{ kind: "compacting" }]);
  });

  it("should resolve with the outcome when the turn ends", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.sendMessage]: streaming([], "cancelled") });

    // Act
    const outcome = sendMessage("Salut", IGNORE);

    // Assert
    await expect(outcome).resolves.toBe("cancelled");
  });

  it("should send the text when sending a message", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.sendMessage]: streaming([], "completed") });

    // Act
    await sendMessage("Salut", IGNORE);

    // Assert
    expect(calls[0]?.args).toMatchObject({ text: "Salut" });
  });
});

describe("turn commands", () => {
  it("should resolve with false when there was no turn to cancel", async () => {
    // Arrange
    mockBackend({ [IPC_COMMANDS.cancelTurn]: answer(false) });

    // Act
    const cancelled = cancelTurn();

    // Assert
    await expect(cancelled).resolves.toBe(false);
  });

  it("should send the id and the answer when answering a confirmation", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.answerConfirmation]: answer(null) });

    // Act
    await answerConfirmation(7, true);

    // Assert
    expect(calls[0]?.args).toEqual({ id: 7, approved: true });
  });

  it("should call new_conversation when starting a new conversation", async () => {
    // Arrange
    const calls = mockBackend({ [IPC_COMMANDS.newConversation]: answer(null) });

    // Act
    await newConversation();

    // Assert
    expect(calls.map((call) => call.command)).toEqual([IPC_COMMANDS.newConversation]);
  });
});
