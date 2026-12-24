import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { ConversationLog } from "../../src/features/conversation/ConversationLog";
import {
  type ConversationAction,
  type ConversationState,
  conversationReducer,
  INITIAL_CONVERSATION,
} from "../../src/features/conversation/conversationReducer";

afterEach(cleanup);

const AT = "2026-12-24T09:00:00Z";
const LOADED: ConversationAction = { type: "historyLoaded", entries: [] };
const STORED: ConversationAction = { type: "turnEvent", event: { kind: "messageStored" } };
const RESTARTED: ConversationAction = {
  type: "turnEvent",
  event: { kind: "conversationRestarted", reason: "compactionFailed" },
};
const REPLIED: ConversationAction = {
  type: "turnEvent",
  event: { kind: "textDelta", text: "Oui." },
};
const ENDED: ConversationAction = { type: "turnEnded", outcome: "completed", at: AT };

function sent(text: string): ConversationAction {
  return { type: "turnStarted", text, at: AT };
}

function after(...actions: ConversationAction[]): ConversationState {
  return actions.reduce(conversationReducer, INITIAL_CONVERSATION);
}

/** Textes des messages qui ouvrent une nouvelle conversation. */
function openings(state: ConversationState): readonly string[] {
  return state.entries.filter((entry) => entry.fresh).map((entry) => entry.text);
}

const FIRST_TURN = [LOADED, sent("un"), STORED, REPLIED, ENDED];

describe("conversation restart", () => {
  it("should start at the message of the turn when it was not stored yet", () => {
    // Act
    const state = after(...FIRST_TURN, sent("deux"), RESTARTED, STORED, REPLIED, ENDED);

    // Assert
    expect(openings(state)).toEqual(["deux"]);
  });

  it("should start at the next message when the turn was already stored", () => {
    // Act
    const state = after(LOADED, sent("un"), STORED, RESTARTED, REPLIED, ENDED, sent("deux"));

    // Assert
    expect(openings(state)).toEqual(["deux"]);
  });

  it("should start only once when messages follow", () => {
    // Act
    const state = after(
      LOADED,
      sent("un"),
      STORED,
      RESTARTED,
      ENDED,
      sent("deux"),
      ENDED,
      sent("trois"),
    );

    // Assert
    expect(openings(state)).toEqual(["deux"]);
  });

  it("should forget the restart when the conversation is cleared", () => {
    // Act
    const state = after(
      LOADED,
      sent("un"),
      STORED,
      RESTARTED,
      ENDED,
      { type: "conversationCleared" },
      sent("deux"),
    );

    // Assert
    expect(openings(state)).toEqual([]);
  });

  it("should tell where NEXUS stops reading when the conversation restarted", () => {
    // Arrange
    const state = after(...FIRST_TURN, sent("deux"), RESTARTED);

    // Act
    render(<ConversationLog entries={state.entries} live={state.live} />);

    // Assert
    expect(screen.getAllByText(/NEXUS ne lit plus les messages au-dessus/)).toHaveLength(1);
  });
});
