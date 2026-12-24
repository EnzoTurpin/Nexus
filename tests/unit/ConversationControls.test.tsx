import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { MAX_MESSAGE_CHARS } from "../../src/constants/MESSAGE";
import { activityText } from "../../src/features/conversation/conversationText";
import { NEVER, openProfile, texts, typeMessage } from "./support/conversationScreen";
import { answer, reject } from "./support/mockBackend";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

describe("ConversationView scrolling", () => {
  function sizeLog(log: HTMLElement) {
    Object.defineProperty(log, "scrollHeight", { configurable: true, value: 1000 });
    Object.defineProperty(log, "clientHeight", { configurable: true, value: 200 });
  }

  it("should stop following the reply when the user scrolls up", async () => {
    // Arrange
    const turn = heldTurn();
    openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
    render(<App />);
    const { user } = await typeMessage("Raconte");
    await user.keyboard("{Enter}");
    const log = await screen.findByRole("list", { name: "Conversation en cours" });
    sizeLog(log);
    log.scrollTop = 100;
    fireEvent.scroll(log);

    // Act
    act(() => {
      turn.emit([{ kind: "textDelta", text: "Il était une fois" }]);
    });

    // Assert
    await screen.findByText("Il était une fois");
    expect(log.scrollTop).toBe(100);
  });

  it("should follow the reply when the user stays at the bottom", async () => {
    // Arrange
    const turn = heldTurn();
    openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
    render(<App />);
    const { user } = await typeMessage("Raconte");
    await user.keyboard("{Enter}");
    const log = await screen.findByRole("list", { name: "Conversation en cours" });
    sizeLog(log);

    // Act
    act(() => {
      turn.emit([{ kind: "textDelta", text: "Il était une fois" }]);
    });

    // Assert
    await screen.findByText("Il était une fois");
    expect(log.scrollTop).toBe(1000);
  });

  it("should go back to the bottom when the user sends a message", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.conversationHistory]: answer([
        { seq: 0, role: "user", at: "2026-12-21T09:00:00Z", text: "Ancien", truncated: false },
      ]),
      [IPC_COMMANDS.sendMessage]: NEVER,
    });
    render(<App />);
    const user = userEvent.setup();
    const log = await screen.findByRole("list", { name: "Conversation en cours" });
    sizeLog(log);
    log.scrollTop = 100;
    fireEvent.scroll(log);

    // Act
    await user.type(screen.getByLabelText("Ton message"), "Nouveau{Enter}");

    // Assert
    await waitFor(() => {
      expect(log.scrollTop).toBe(1000);
    });
  });
});

describe("ConversationView new conversation", () => {
  it("should empty the screen when a new conversation is opened", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.sendMessage]: answer("refused"),
      [IPC_COMMANDS.newConversation]: answer(null),
    });
    render(<App />);
    const { user } = await typeMessage("Question");
    await user.keyboard("{Enter}");
    await screen.findByText(/Claude a refusé de répondre/);

    // Act
    await user.click(screen.getByRole("button", { name: "Nouvelle conversation" }));

    // Assert
    expect(await screen.findByText("Aucun message pour l'instant.")).toBeTruthy();
  });

  it("should move the focus to the field when the new conversation is open", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.newConversation]: answer(null) });
    render(<App />);
    const user = userEvent.setup();
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    await user.click(screen.getByRole("button", { name: "Nouvelle conversation" }));

    // Assert
    await waitFor(() => {
      expect(document.activeElement).toBe(screen.getByLabelText("Ton message"));
    });
  });

  it("should lock the field while the new conversation opens", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.newConversation]: NEVER });
    render(<App />);
    const user = userEvent.setup();
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    await user.click(screen.getByRole("button", { name: "Nouvelle conversation" }));

    // Assert
    expect(screen.getByLabelText("Ton message")).toHaveProperty("disabled", true);
  });

  it("should keep the messages and explain when the new conversation fails", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.conversationHistory]: answer([
        { seq: 0, role: "user", at: "2026-12-21T09:00:00Z", text: "Ancien", truncated: false },
      ]),
      [IPC_COMMANDS.newConversation]: reject({ code: "TURN_IN_PROGRESS" }),
    });
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Nouvelle conversation" }));

    // Assert
    expect(await screen.findByText("NEXUS répond encore au message précédent.")).toBeTruthy();
    expect(texts()).toEqual(["Ancien"]);
  });
});

describe("Composer limits", () => {
  it("should explain when the message is too long", async () => {
    // Arrange
    openProfile();
    render(<App />);
    const input = await screen.findByLabelText("Ton message");
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    fireEvent.change(input, { target: { value: "a".repeat(MAX_MESSAGE_CHARS + 1) } });

    // Assert
    expect(screen.getByText("Le message est trop long.")).toBeTruthy();
  });

  it("should disable sending when the message is too long", async () => {
    // Arrange
    openProfile();
    render(<App />);
    const input = await screen.findByLabelText("Ton message");
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    fireEvent.change(input, { target: { value: "a".repeat(MAX_MESSAGE_CHARS + 1) } });

    // Assert
    expect(screen.getByRole("button", { name: "Envoyer" })).toHaveProperty("disabled", true);
  });

  it("should accept a message at the limit when its characters span two code units", async () => {
    // Arrange
    openProfile();
    render(<App />);
    const input = await screen.findByLabelText("Ton message");
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    fireEvent.change(input, { target: { value: "😀".repeat(MAX_MESSAGE_CHARS) } });

    // Assert
    expect(screen.queryByText("Le message est trop long.")).toBeNull();
  });

  it("should keep the field locked when the history has not loaded", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.conversationHistory]: NEVER });

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByLabelText("Ton message")).toHaveProperty("disabled", true);
  });
});

describe("activityText", () => {
  it("should describe a tool without a dedicated text generically", () => {
    // Act
    const text = activityText({ kind: "tool", tool: "teleport" });

    // Assert
    expect(text).toBe("NEXUS utilise un outil…");
  });

  it("should say where NEXUS acts and how to stop it when it writes in an application", () => {
    // Act
    const text = activityText({ kind: "acting", application: "Bloc-notes", gesture: "write" });

    // Assert
    expect(text).toBe("NEXUS écrit dans Bloc-notes. Touche la souris pour l'arrêter.");
  });

  it("should describe the summary when the conversation is compacted", () => {
    // Act
    const text = activityText({ kind: "compacting" });

    // Assert
    expect(text).toBe("NEXUS résume la conversation pour garder de la place…");
  });
});
