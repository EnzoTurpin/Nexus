import { describe, expect, it } from "vitest";

import {
  conversationReducer,
  type ConversationState,
  INITIAL_CONVERSATION,
} from "../../src/features/conversation/conversationReducer";
import { coreStateOf, voiceActivityOf } from "../../src/features/conversation/coreState";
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
    const core = coreStateOf(state, null);

    // Assert
    expect(core).toBe(expected);
  });

  it.each([
    ["listening", "the microphone is open while a reply arrives", after(TEXT), "listening"],
    ["speaking", "the reply is read while it arrives", after(TEXT), "speaking"],
    ["speaking", "the reply is read after the turn", INITIAL_CONVERSATION, "speaking"],
    ["confirming", "an agreement is awaited while NEXUS speaks", after(REQUEST), "speaking"],
  ] as const)("should be %s when %s", (expected, _, state, voice) => {
    // Act
    const core = coreStateOf(state, voice);

    // Assert
    expect(core).toBe(expected);
  });
});

describe("voiceActivityOf", () => {
  it.each([
    [null, "idle", false, "off"],
    [null, "idle", false, "listening"],
    ["listening", "idle", false, "attentive"],
    ["speaking", "idle", true, "off"],
    ["listening", "opening", false, "off"],
    ["listening", "listening", true, "off"],
    ["thinking", "writing", false, "off"],
  ] as const)(
    "should be %s when the phase is %s, speaking is %s and the call is %s",
    (expected, phase, speaking, wake) => {
      // Act
      const activity = voiceActivityOf({ phase, speaking, wake });

      // Assert
      expect(activity).toBe(expected);
    },
  );
});
