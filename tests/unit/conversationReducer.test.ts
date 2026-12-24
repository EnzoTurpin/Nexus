import { describe, expect, it } from "vitest";

import {
  type ConversationAction,
  type ConversationState,
  conversationReducer,
  INITIAL_CONVERSATION,
} from "../../src/features/conversation/conversationReducer";

const AT = "2026-12-21T09:00:00Z";

function after(...actions: ConversationAction[]): ConversationState {
  return actions.reduce(conversationReducer, INITIAL_CONVERSATION);
}

const LOADED: ConversationAction = { type: "historyLoaded", entries: [] };
const STARTED: ConversationAction = { type: "turnStarted", text: "Bonjour", at: AT };

const REQUESTED: ConversationAction = {
  type: "turnEvent",
  event: {
    kind: "confirmationRequested",
    id: 7,
    tool: "forget_memory",
    capability: "memory",
    risk: "sensitive",
    action: "tools.memory.forget",
    detail: "Maman aime le thé",
    expiresInSeconds: 120,
  },
};

function closed(id: number, reason: "answered" | "expired" | "cancelled"): ConversationAction {
  return { type: "turnEvent", event: { kind: "confirmationClosed", id, reason } };
}

function delta(text: string): ConversationAction {
  return { type: "turnEvent", event: { kind: "textDelta", text } };
}

const STORED: ConversationAction = { type: "turnEvent", event: { kind: "messageStored" } };
const FAILED: ConversationAction = { type: "turnFailed", error: new Error("refus"), at: AT };
const CANCELLED: ConversationAction = { type: "turnEnded", outcome: "cancelled", at: AT };

describe("conversationReducer unsent messages", () => {
  it("should mark the message unsent when the turn fails before it is stored", () => {
    // Act
    const state = after(LOADED, STARTED, FAILED);

    // Assert
    expect(state.entries.map((entry) => entry.unsent)).toEqual([true]);
  });

  it("should not mark the message when the turn fails after it is stored", () => {
    // Act
    const state = after(LOADED, STARTED, STORED, FAILED);

    // Assert
    expect(state.entries.map((entry) => entry.unsent)).toEqual([false]);
  });

  it("should mark the message unsent when the turn is cancelled before it is stored", () => {
    // Act
    const state = after(LOADED, STARTED, CANCELLED);

    // Assert
    expect(state.entries.map((entry) => entry.unsent)).toEqual([true]);
  });

  it("should remove the mark when the storage is announced after the failure", () => {
    // Act
    const state = after(LOADED, STARTED, FAILED, STORED);

    // Assert
    expect(state.entries.map((entry) => entry.unsent)).toEqual([false]);
  });

  it("should mark only the last message when a later turn fails", () => {
    // Act
    const state = after(LOADED, STARTED, STORED, CANCELLED, STARTED, FAILED);

    // Assert
    expect(state.entries.map((entry) => entry.unsent)).toEqual([false, true]);
  });
});

describe("conversationReducer", () => {
  it("should key history entries by their rank when the history is loaded", () => {
    // Act
    const state = after({
      type: "historyLoaded",
      entries: [{ seq: 4, role: "user", at: AT, text: "Salut", truncated: false }],
    });

    // Assert
    expect(state.entries.map((entry) => entry.key)).toEqual(["seq-4"]);
    expect(state.load).toEqual({ status: "ready" });
  });

  it("should add the user message and open a live reply when a turn starts", () => {
    // Act
    const state = after(LOADED, STARTED);

    // Assert
    expect(state.entries.map((entry) => [entry.role, entry.text])).toEqual([["user", "Bonjour"]]);
    expect(state.live).toEqual({ text: "", activity: null });
  });

  it("should join text deltas when the reply streams", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Sal"), delta("ut"));

    // Assert
    expect(state.live?.text).toBe("Salut");
  });

  it("should show the tool at work until the text resumes", () => {
    // Arrange
    const tool: ConversationAction = {
      type: "turnEvent",
      event: { kind: "toolCall", tool: "remember" },
    };

    // Act
    const working = after(LOADED, STARTED, tool);
    const resumed = conversationReducer(working, delta("C'est noté."));

    // Assert
    expect(working.live?.activity).toEqual({ kind: "tool", tool: "remember" });
    expect(resumed.live?.activity).toBeNull();
  });

  it("should store the reply when the turn completes", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Salut"), {
      type: "turnEnded",
      outcome: "completed",
      at: AT,
    });

    // Assert
    expect(state.entries.map((entry) => entry.text)).toEqual(["Bonjour", "Salut"]);
  });

  it("should date the reply when the turn ends", () => {
    // Arrange
    const ended = "2026-12-21T09:00:12Z";

    // Act
    const state = after(LOADED, STARTED, delta("Salut"), {
      type: "turnEnded",
      outcome: "completed",
      at: ended,
    });

    // Assert
    expect(state.entries.at(-1)?.at).toBe(ended);
  });

  it("should mark the turn replied when it completes", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Salut"), {
      type: "turnEnded",
      outcome: "completed",
      at: AT,
    });

    // Assert
    expect(state.replied).toBe(true);
  });

  it("should reset the reply mark when a new turn starts", () => {
    // Act
    const state = after(
      LOADED,
      STARTED,
      { type: "turnEnded", outcome: "completed", at: AT },
      STARTED,
    );

    // Assert
    expect(state.replied).toBe(false);
  });

  it("should not mark the turn replied when it is cancelled", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Sal"), {
      type: "turnEnded",
      outcome: "cancelled",
      at: AT,
    });

    // Assert
    expect(state.replied).toBe(false);
  });

  it("should keep a cut reply whole and explain why when the reply reaches its limit", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Long"), {
      type: "turnEnded",
      outcome: "truncated",
      at: AT,
    });

    // Assert
    expect(state.entries.at(-1)).toMatchObject({ text: "Long", interrupted: false });
    expect(state.notices).toEqual(["truncated"]);
  });

  it("should explain when the tool limit stops the turn", () => {
    // Act
    const state = after(LOADED, STARTED, {
      type: "turnEnded",
      outcome: "toolLimitReached",
      at: AT,
    });

    // Assert
    expect(state.notices).toEqual(["toolLimitReached"]);
  });

  it("should add no reply when the turn fails before any text", () => {
    // Act
    const state = after(LOADED, STARTED, {
      type: "turnFailed",
      error: { code: "NETWORK" },
      at: AT,
    });

    // Assert
    expect(state.entries.map((entry) => entry.role)).toEqual(["user"]);
  });

  it("should keep the running turn when the screen is cleared during it", () => {
    // Arrange
    const running = after(LOADED, STARTED);

    // Act
    const state = conversationReducer(running, { type: "conversationCleared" });

    // Assert
    expect(state).toBe(running);
  });

  it("should mark the reply interrupted and add a notice when the turn is cancelled", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Sal"), {
      type: "turnEnded",
      outcome: "cancelled",
      at: AT,
    });

    // Assert
    expect(state.entries.at(-1)?.interrupted).toBe(true);
    expect(state.notices).toEqual(["cancelled"]);
  });

  it("should keep the messages on screen when Claude refuses", () => {
    // Act
    const state = after(LOADED, STARTED, { type: "turnEnded", outcome: "refused", at: AT });

    // Assert
    expect(state.entries.map((entry) => entry.text)).toEqual(["Bonjour"]);
    expect(state.notices).toEqual(["refused"]);
  });

  it("should keep the partial reply and the error when the turn fails", () => {
    // Act
    const state = after(LOADED, STARTED, delta("Sal"), {
      type: "turnFailed",
      error: { code: "NETWORK" },
      at: AT,
    });

    // Assert
    expect(state.entries.at(-1)).toMatchObject({ text: "Sal", interrupted: true });
    expect(state.turnError).toEqual({ code: "NETWORK" });
  });

  it("should list a notice once when the same signal repeats", () => {
    // Act
    const state = after(LOADED, STARTED, { type: "invalidEvent" }, { type: "invalidEvent" });

    // Assert
    expect(state.notices).toEqual(["incomplete"]);
  });

  it("should name the restart reason when the conversation restarts", () => {
    // Act
    const state = after(LOADED, STARTED, {
      type: "turnEvent",
      event: { kind: "conversationRestarted", reason: "historyUnreadable" },
    });

    // Assert
    expect(state.notices).toEqual(["restartedHistoryUnreadable"]);
  });

  it("should show the gesture when NEXUS acts in an application", () => {
    // Arrange
    const event = { kind: "acting", application: "Bloc-notes", gesture: "click" } as const;

    // Act
    const state = after(LOADED, STARTED, { type: "turnEvent", event });

    // Assert
    expect(state.live?.activity).toEqual(event);
  });

  it("should show the summary at work when the conversation is compacted", () => {
    // Act
    const state = after(LOADED, STARTED, { type: "turnEvent", event: { kind: "compacting" } });

    // Assert
    expect(state.live?.activity).toEqual({ kind: "compacting" });
  });

  it("should warn about the budget when the alert threshold is reached", () => {
    // Act
    const state = after(LOADED, STARTED, { type: "turnEvent", event: { kind: "budgetAlert" } });

    // Assert
    expect(state.notices).toEqual(["budgetAlert"]);
  });

  it("should ignore turn events when no turn is running", () => {
    // Act
    const state = after(LOADED, delta("orphelin"));

    // Assert
    expect(state).toEqual(after(LOADED));
  });

  it("should hold the request and wait when a confirmation is requested", () => {
    // Act
    const state = after(LOADED, STARTED, REQUESTED);

    // Assert
    expect(state.confirmation?.id).toBe(7);
    expect(state.live?.activity).toEqual({ kind: "confirmation" });
  });

  it("should drop the request when its confirmation is closed", () => {
    // Act
    const state = after(LOADED, STARTED, REQUESTED, closed(7, "answered"));

    // Assert
    expect(state.confirmation).toBeNull();
    expect(state.live?.activity).toBeNull();
  });

  it("should keep the request when an older confirmation is closed", () => {
    // Arrange
    const waiting = after(LOADED, STARTED, REQUESTED);

    // Act
    const state = conversationReducer(waiting, closed(6, "cancelled"));

    // Assert
    expect(state).toBe(waiting);
  });

  it("should explain the refusal when the confirmation expires", () => {
    // Act
    const state = after(LOADED, STARTED, REQUESTED, closed(7, "expired"));

    // Assert
    expect(state.notices).toEqual(["confirmationExpired"]);
  });

  it("should drop the request when the turn ends", () => {
    // Act
    const state = after(LOADED, STARTED, REQUESTED, {
      type: "turnEnded",
      outcome: "cancelled",
      at: AT,
    });

    // Assert
    expect(state.confirmation).toBeNull();
  });

  it("should give unique keys to messages added during the session", () => {
    // Act
    const state = after(
      LOADED,
      STARTED,
      delta("Un"),
      { type: "turnEnded", outcome: "completed", at: AT },
      STARTED,
    );

    // Assert
    expect(state.entries.map((entry) => entry.key)).toEqual(["local-0", "local-1", "local-2"]);
  });

  it("should empty the screen when the conversation is cleared", () => {
    // Act
    const state = after(
      LOADED,
      STARTED,
      { type: "turnEnded", outcome: "refused", at: AT },
      {
        type: "conversationCleared",
      },
    );

    // Assert
    expect(state).toMatchObject({ entries: [], notices: [], replied: false });
  });
});
