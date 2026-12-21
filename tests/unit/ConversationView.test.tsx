import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { StrictMode } from "react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { entryTime } from "../../src/features/conversation/conversationText";
import { useConversation } from "../../src/features/conversation/useConversation";
import type { HistoryEntry } from "../../src/types/Ipc.types";
import { ACTIVE_MELVYN } from "./support/fixtures";
import { appBackend } from "./support/appBackend";
import {
  answer,
  contractRejection,
  type Handler,
  mockBackend,
  reject,
} from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const EXCHANGE: readonly HistoryEntry[] = [
  { seq: 0, role: "user", at: "2026-12-20T09:15:00Z", text: "Bonjour", truncated: false },
  {
    seq: 1,
    role: "assistant",
    at: "2026-12-20T09:15:04Z",
    text: "Salut Melvyn !\nÇa va ?",
    truncated: false,
  },
];

function openProfile(history: Handler) {
  return mockBackend(
    appBackend({
      [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN),
      [IPC_COMMANDS.conversationHistory]: history,
    }),
  );
}

describe("ConversationView history", () => {
  it("should list the conversation in order when the profile opens", async () => {
    // Arrange
    openProfile(answer(EXCHANGE));

    // Act
    render(<App />);

    // Assert
    const log = await screen.findByRole("list", { name: "Conversation en cours" });
    const messages = within(log).getAllByRole("listitem");
    expect(messages.map((message) => message.textContent)).toEqual([
      "Toi20 déc., 10:15Bonjour",
      "NEXUS20 déc., 10:15Salut Melvyn !\nÇa va ?",
    ]);
  });

  it("should show the message without time when the instant cannot be read", async () => {
    // Arrange
    openProfile(answer([{ seq: 0, role: "user", at: "hier", text: "Coucou", truncated: false }]));

    // Act
    render(<App />);

    // Assert
    const log = await screen.findByRole("list", { name: "Conversation en cours" });
    expect(within(log).getByRole("listitem").textContent).toBe("ToiCoucou");
  });

  it("should say the conversation is empty when nothing was said yet", async () => {
    // Arrange
    openProfile(answer([]));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Aucun message pour l'instant.")).toBeTruthy();
  });

  it("should show the error and read again when retried", async () => {
    // Arrange
    let reads = 0;
    openProfile(() => (reads++ === 0 ? contractRejection({ code: "STORAGE" }) : EXCHANGE));
    render(<App />);
    const user = userEvent.setup();
    await screen.findByRole("alert");

    // Act
    await user.click(screen.getByRole("button", { name: "Réessayer" }));

    // Assert
    expect(await screen.findByRole("list", { name: "Conversation en cours" })).toBeTruthy();
  });

  it("should keep the focus on the conversation when retrying", async () => {
    // Arrange
    let reads = 0;
    openProfile(() => (reads++ === 0 ? contractRejection({ code: "STORAGE" }) : EXCHANGE));
    render(<App />);
    const user = userEvent.setup();
    await screen.findByRole("alert");

    // Act
    await user.click(screen.getByRole("button", { name: "Réessayer" }));

    // Assert
    await screen.findByRole("list", { name: "Conversation en cours" });
    expect(document.activeElement?.className).toBe("conversation-area");
  });

  it("should say a message was cut when the core truncated it", async () => {
    // Arrange
    openProfile(answer([{ seq: 0, role: "user", at: "hier", text: "Très long", truncated: true }]));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Message trop long, coupé ici.")).toBeTruthy();
  });

  it("should refuse an entry outside the contract when the core answers", async () => {
    // Arrange
    openProfile(answer([{ seq: 0, role: "system", at: "", text: "date", truncated: false }]));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("button", { name: "Réessayer" })).toBeTruthy();
  });

  it("should show the core error when the history cannot be read", async () => {
    // Arrange
    openProfile(reject({ code: "STORAGE" }));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});

describe("useConversation", () => {
  /** Chaque lecture attend que le test la termine, dans l'ordre des appels. */
  function deferredReads() {
    const reads: { resolve: (value: unknown) => void; reject: (error: unknown) => void }[] = [];
    mockBackend({
      [IPC_COMMANDS.conversationHistory]: () =>
        new Promise((resolve, rejectRead) => {
          reads.push({ resolve, reject: rejectRead });
        }),
    });
    return reads;
  }

  it("should ignore a stale answer when it arrives after the current one", async () => {
    // Arrange : StrictMode lance l'effet deux fois, la première lecture est périmée.
    const reads = deferredReads();
    const { result } = renderHook(() => useConversation(), { wrapper: StrictMode });
    await waitFor(() => {
      expect(reads).toHaveLength(2);
    });

    // Act
    reads[1]?.resolve(EXCHANGE);
    await waitFor(() => {
      expect(result.current.state.load.status).toBe("ready");
    });
    reads[0]?.resolve([]);
    await Promise.resolve();

    // Assert
    expect(result.current.state.entries.map((entry) => entry.text)).toEqual([
      "Bonjour",
      "Salut Melvyn !\nÇa va ?",
    ]);
  });

  it("should ignore a stale failure when it arrives after the current answer", async () => {
    // Arrange
    const reads = deferredReads();
    const { result } = renderHook(() => useConversation(), { wrapper: StrictMode });
    await waitFor(() => {
      expect(reads).toHaveLength(2);
    });

    // Act
    reads[1]?.resolve(EXCHANGE);
    await waitFor(() => {
      expect(result.current.state.load.status).toBe("ready");
    });
    reads[0]?.reject({ code: "STORAGE" });
    await Promise.resolve();

    // Assert
    expect(result.current.state.entries.map((entry) => entry.text)).toEqual([
      "Bonjour",
      "Salut Melvyn !\nÇa va ?",
    ]);
  });
});

describe("entryTime", () => {
  it("should give the Paris day and time when the instant is valid", () => {
    // Act
    const time = entryTime("2026-07-14T20:05:00Z");

    // Assert
    expect(time).toBe("14 juil., 22:05");
  });

  it("should give nothing when the instant cannot be read", () => {
    // Act
    const time = entryTime("hier");

    // Assert
    expect(time).toBeNull();
  });
});
