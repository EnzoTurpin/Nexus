import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { openProfile, typeMessage } from "./support/conversationScreen";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const UPDATE = {
  kind: "confirmationRequested",
  id: 8,
  tool: "update_memory",
  capability: "memory",
  risk: "sensitive",
  action: "tools.memory.update",
  detail: "Maman aime le café",
  replaced: "Maman aime le thé",
  expiresInSeconds: 120,
};

async function runningTurn() {
  const turn = heldTurn();
  openProfile({ [IPC_COMMANDS.sendMessage]: turn.handler });
  render(<App />);
  const { user } = await typeMessage("Change ça");
  await user.keyboard("{Enter}");
  await screen.findByRole("button", { name: "Arrêter" });
  return { turn };
}

function ask(turn: ReturnType<typeof heldTurn>, request: object): HTMLElement {
  act(() => {
    turn.emit([request]);
  });
  return screen.getByRole("alertdialog");
}

describe("ConfirmationDialog changes", () => {
  it("should mark what changes in both texts when a memory is updated", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, UPDATE);

    // Assert
    const marks = [...dialog.querySelectorAll("mark")].map((mark) => mark.textContent);
    expect(marks).toEqual(["thé", "café"]);
  });

  it("should name the changed passages when a screen reader reads the request", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, UPDATE);

    // Assert
    expect(within(dialog).getByText("« café »")).toBeTruthy();
  });

  it("should say to read everything when the whole text changes", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, detail: "Papa" });

    // Assert
    expect(within(dialog).getAllByText(/relis-le en entier/)).not.toHaveLength(0);
  });

  it("should say so when only invisible signs change", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, detail: "Maman aime le thé" });

    // Assert
    expect(within(dialog).getByText(/seuls des signes invisibles changent/)).toBeTruthy();
  });

  it("should count the passages when several change", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, detail: "Papa aime le café" });

    // Assert
    expect(within(dialog).getAllByText("2 passages changés, surlignés :")).toHaveLength(2);
  });

  it("should mark nothing when the text already written is not replaced", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, action: "tools.control.write" });

    // Assert
    expect(dialog.querySelectorAll("mark")).toHaveLength(0);
  });
});
