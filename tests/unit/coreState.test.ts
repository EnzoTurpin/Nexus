import { describe, expect, it } from "vitest";

import {
  conversationReducer,
  type ConversationState,
  INITIAL_CONVERSATION,
} from "../../src/features/conversation/conversationReducer";
import { coreStateOf } from "../../src/features/conversation/coreState";
import type { TurnEvent } from "../../src/types/Ipc.types";

const AT = "2026-12-23T12:00:00Z";
const STARTED = conversationReducer(INITIAL_CONVERSATION, {
  type: "turnStarted",
  text: "Bonjour",
  at: AT,
});

const TEXT: TurnEvent = { kind: "textDelta", text: "Voilà" };
const TOOL: TurnEvent = { kind: "toolCall", tool: "search_files" };
const REQUEST: TurnEvent = {
  kind: "confirmationRequested",
  id: 1,
  tool: "trash_item",
  capability: "files",
  risk: "sensitive",
  action: "tools.files.trashFile",
  detail: "devis.pdf",
  expiresInSeconds: 120,
};

function after(...events: readonly TurnEvent[]): ConversationState {
  return events.reduce(
    (state, event) => conversationReducer(state, { type: "turnEvent", event }),
    STARTED,
  );
}

describe("coreStateOf", () => {
  it.each([
    ["idle", "no turn runs", INITIAL_CONVERSATION],
    ["thinking", "a turn has just started", STARTED],
    ["replying", "text arrives", after(TEXT)],
    ["thinking", "a tool runs after some text", after(TEXT, TOOL)],
    ["confirming", "an agreement is awaited", after(TEXT, REQUEST)],
    [
      "thinking",
      "the request closes before any text",
      after(REQUEST, { kind: "confirmationClosed", id: 1, reason: "answered" }),
    ],
    [
      "idle",
      "the turn ends",
      conversationReducer(after(TEXT), { type: "turnEnded", outcome: "completed", at: AT }),
    ],
  ])("should be %s when %s", (expected, _, state) => {
    // Act
    const core = coreStateOf(state);

    // Assert
    expect(core).toBe(expected);
  });
});
