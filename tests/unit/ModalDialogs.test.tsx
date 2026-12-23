import { emit as emitEvent } from "@tauri-apps/api/event";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { IPC_EVENTS } from "../../src/constants/IPC_EVENTS";
import { APPROVE_DELAY_MS } from "../../src/features/conversation/ConfirmationDialog";
import { openProfile, typeMessage } from "./support/conversationScreen";
import { heldTurn } from "./support/turnStream";
import { voiceBackend } from "./support/voiceBackend";

const MICROPHONE = "Micro ouvert : NEXUS t'écoute.";
const REQUEST = {
  kind: "confirmationRequested",
  id: 1,
  tool: "trash_item",
  capability: "files",
  risk: "sensitive",
  action: "tools.files.trashFile",
  detail: "devis.pdf",
  expiresInSeconds: 120,
};

afterEach(() => {
  cleanup();
  clearMocks();
});

/** Conversation ouverte, voix prête, tour en attente d'un accord. */
async function askingScreen() {
  const turn = heldTurn();
  const { handlers, emit } = voiceBackend({ [IPC_COMMANDS.sendMessage]: turn.handler });
  openProfile(handlers);
  render(<App />);
  const { user } = await typeMessage("Jette le devis");
  await user.keyboard("{Enter}");
  act(() => {
    turn.emit([REQUEST]);
  });
  return { turn, emit, user };
}

const stopEverything = () => act(() => emitEvent(IPC_EVENTS.emergencyStop));

describe("modal dialogs", () => {
  it("should show the open microphone when an agreement is awaited", async () => {
    // Arrange
    const { emit } = await askingScreen();

    // Act
    emit({ kind: "opening" }, { kind: "listening" });

    // Assert
    expect(within(screen.getByRole("alertdialog")).getByText(MICROPHONE)).toBeTruthy();
  });

  it("should stop showing the microphone when it closes", async () => {
    // Arrange
    const { emit } = await askingScreen();
    emit({ kind: "opening" }, { kind: "listening" });

    // Act
    emit({ kind: "stopped", reason: "cancelled" });

    // Assert
    expect(within(screen.getByRole("alertdialog")).queryByText(MICROPHONE)).toBeNull();
  });

  it("should show the open microphone when the emergency stop is displayed", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await screen.findByRole("button", { name: "Parler" });
    await stopEverything();

    // Act
    emit({ kind: "opening" }, { kind: "listening" });

    // Assert
    expect(within(screen.getByRole("dialog")).getByText(MICROPHONE)).toBeTruthy();
  });

  it("should keep approval disabled when keys are still being pressed", async () => {
    // Arrange
    const { user } = await askingScreen();
    const wait = () => new Promise((resolve) => setTimeout(resolve, APPROVE_DELAY_MS * 0.6));

    // Act
    await act(wait);
    await user.keyboard("a");
    await act(wait);

    // Assert
    expect(screen.getByRole("button", { name: "Autoriser" })).toHaveProperty("disabled", true);
  });

  it("should keep the stop dialog open when the request closes after it", async () => {
    // Arrange
    const { turn } = await askingScreen();
    await stopEverything();

    // Act
    act(() => {
      turn.emit([{ kind: "confirmationClosed", id: 1, reason: "cancelled" }]);
    });

    // Assert
    expect(screen.getByText("Arrêt d'urgence effectué.")).toBeTruthy();
  });

  it("should focus the stop dialog when the request closed before it", async () => {
    // Arrange
    const { turn } = await askingScreen();
    act(() => {
      turn.emit([{ kind: "confirmationClosed", id: 1, reason: "cancelled" }]);
    });

    // Act
    await stopEverything();

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Fermer" }));
  });
});
