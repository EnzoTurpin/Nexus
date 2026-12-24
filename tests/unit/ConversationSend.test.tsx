import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { commandsSent, NEVER, openProfile, texts, typeMessage } from "./support/conversationScreen";
import { answer, reject } from "./support/mockBackend";
import { heldTurn, streaming } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

describe("ConversationView sending", () => {
  it("should show the streamed reply when Enter sends", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.sendMessage]: streaming(
        [
          { kind: "textDelta", text: "Sal" },
          { kind: "textDelta", text: "ut !" },
        ],
        "completed",
      ),
    });
    render(<App />);
    const { user } = await typeMessage("Bonjour");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    await waitFor(() => {
      expect(texts()).toEqual(["Bonjour", "Salut !"]);
    });
  });

  it("should empty the field when the message is sent", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: answer("completed") });
    render(<App />);
    const { user, input } = await typeMessage("Bonjour");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(input).toHaveProperty("value", "");
  });

  it("should give the typed text to the core when the message is sent", async () => {
    // Arrange
    const calls = openProfile({ [IPC_COMMANDS.sendMessage]: answer("completed") });
    render(<App />);
    const { user } = await typeMessage("Bonjour");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    await waitFor(() => {
      expect(calls.find((call) => call.command === IPC_COMMANDS.sendMessage)?.args).toMatchObject({
        text: "Bonjour",
      });
    });
  });

  it("should send the message when the send button is clicked", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: answer("completed") });
    render(<App />);
    const { user } = await typeMessage("Par le bouton");

    // Act
    await user.click(screen.getByRole("button", { name: "Envoyer" }));

    // Assert
    await waitFor(() => {
      expect(texts()).toEqual(["Par le bouton"]);
    });
  });

  it("should go to the next line without sending when Shift+Enter is typed", async () => {
    // Arrange
    const calls = openProfile();
    render(<App />);
    const { user, input } = await typeMessage("Ligne 1");

    // Act
    await user.keyboard("{Shift>}{Enter}{/Shift}Ligne 2");

    // Assert
    expect(input).toHaveProperty("value", "Ligne 1\nLigne 2");
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(0);
  });

  it("should not send when Enter confirms a composed character", async () => {
    // Arrange
    const calls = openProfile();
    render(<App />);
    const { input } = await typeMessage("é");

    // Act
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(0);
  });

  it("should not send a blank message when Enter is pressed", async () => {
    // Arrange
    const calls = openProfile();
    render(<App />);
    const { user } = await typeMessage("   ");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(0);
  });

  it("should not send a second message when Enter is pressed during a reply", async () => {
    // Arrange
    const calls = openProfile({ [IPC_COMMANDS.sendMessage]: NEVER });
    render(<App />);
    const { user } = await typeMessage("Premier");
    await user.keyboard("{Enter}");
    await screen.findByRole("button", { name: "Arrêter" });

    // Act
    await user.type(screen.getByLabelText("Ton message"), "Second{Enter}");

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(1);
  });

  it("should say what NEXUS does when a tool runs", async () => {
    // Arrange
    const turn = heldTurn();
    openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
    render(<App />);
    const { user } = await typeMessage("Retiens ça");
    await user.keyboard("{Enter}");
    await screen.findAllByText("NEXUS réfléchit…");

    // Act
    act(() => {
      turn.emit([{ kind: "toolCall", tool: "remember" }]);
    });

    // Assert
    expect(screen.getAllByText("NEXUS retient un souvenir…")).toHaveLength(2);
  });

  it("should cancel the turn when Stop is clicked", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.sendMessage]: NEVER,
      [IPC_COMMANDS.cancelTurn]: answer(true),
    });
    render(<App />);
    const { user } = await typeMessage("Raconte");
    await user.keyboard("{Enter}");

    // Act
    await user.click(await screen.findByRole("button", { name: "Arrêter" }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.cancelTurn)).toBe(1);
  });

  it("should show the error when stopping fails", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.sendMessage]: NEVER,
      [IPC_COMMANDS.cancelTurn]: reject({ code: "NO_ACTIVE_PROFILE" }),
    });
    render(<App />);
    const { user } = await typeMessage("Raconte");
    await user.keyboard("{Enter}");

    // Act
    await user.click(await screen.findByRole("button", { name: "Arrêter" }));

    // Assert
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  it("should keep the messages and explain when Claude refuses", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: answer("refused") });
    render(<App />);
    const { user } = await typeMessage("Question");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(await screen.findByText(/Claude a refusé de répondre/)).toBeTruthy();
    expect(texts()).toEqual(["Question"]);
  });

  it("should show the core error when the turn fails", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: reject({ code: "BUDGET_EXHAUSTED" }) });
    render(<App />);
    const { user } = await typeMessage("Encore une question");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(await screen.findByText("Le budget du mois est épuisé.")).toBeTruthy();
  });

  it("should say the message was not sent when the core refuses it", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: reject({ code: "BUDGET_EXHAUSTED" }) });
    render(<App />);
    const { user } = await typeMessage("Encore une question");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(await screen.findByText(/Message non envoyé/)).toBeTruthy();
  });

  it("should give the text back to the field when the turn fails", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: reject({ code: "BUDGET_EXHAUSTED" }) });
    render(<App />);
    const { user, input } = await typeMessage("Encore une question");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    await waitFor(() => {
      expect(input).toHaveProperty("value", "Encore une question");
    });
  });

  it("should warn that the reply may be incomplete when an event is unreadable", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.sendMessage]: streaming([{ kind: "inconnu" }], "completed") });
    render(<App />);
    const { user } = await typeMessage("Bonjour");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    expect(await screen.findByText(/n'a pas pu être lue/)).toBeTruthy();
  });

  it("should announce that NEXUS replied when the turn completes", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.sendMessage]: streaming([{ kind: "textDelta", text: "Voilà." }], "completed"),
    });
    render(<App />);
    const { user } = await typeMessage("Dis quelque chose");

    // Act
    await user.keyboard("{Enter}");

    // Assert
    await waitFor(() => {
      expect(screen.getByTestId("conversation-announcement").textContent).toBe("NEXUS a répondu.");
    });
  });

  it("should refuse a huge pasted text when it is over twice the limit", async () => {
    // Arrange
    openProfile({});
    render(<App />);
    const { input } = await typeMessage("Bonjour");

    // Act
    fireEvent.change(input, { target: { value: "a".repeat(200_001) } });

    // Assert
    expect(input.getAttribute("aria-invalid")).toBe("true");
  });
});
