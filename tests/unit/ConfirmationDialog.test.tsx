import { emit } from "@tauri-apps/api/event";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { APPROVE_DELAY_MS } from "../../src/features/conversation/ConfirmationDialog";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { IPC_EVENTS } from "../../src/constants/IPC_EVENTS";
import { commandsSent, openProfile, typeMessage } from "./support/conversationScreen";
import { answer, type Handler, reject } from "./support/mockBackend";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const TITLE = "NEXUS demande ton accord";

const FORGET = {
  kind: "confirmationRequested",
  id: 7,
  tool: "forget_memory",
  capability: "memory",
  risk: "sensitive",
  action: "tools.memory.forget",
  detail: "Maman aime le thé",
  expiresInSeconds: 120,
};

const UPDATE = {
  ...FORGET,
  id: 8,
  tool: "update_memory",
  action: "tools.memory.update",
  detail: "Maman aime le café",
  replaced: "Maman aime le thé",
};

/** Tour ouvert dont le test fait arriver la demande quand il veut. */
async function runningTurn(
  overrides: Readonly<Record<string, Handler>> = {},
  wrap: (app: React.JSX.Element) => React.JSX.Element = (app) => app,
) {
  const turn = heldTurn();
  const calls = openProfile({
    [IPC_COMMANDS.sendMessage]: turn.handler,
    [IPC_COMMANDS.answerConfirmation]: answer(null),
    ...overrides,
  });
  render(wrap(<App />));
  const { user, input } = await typeMessage("Oublie ça");
  await user.keyboard("{Enter}");
  await screen.findByRole("button", { name: "Arrêter" });
  return { turn, calls, user, input };
}

function ask(turn: ReturnType<typeof heldTurn>, request: object): HTMLElement {
  act(() => {
    turn.emit([request]);
  });
  return screen.getByRole("alertdialog", { name: TITLE });
}

/** « Autoriser », une fois son délai de sécurité passé. */
async function approveButton(): Promise<HTMLElement> {
  const approve = screen.getByRole("button", { name: "Autoriser" });
  await waitFor(
    () => {
      expect(approve).toHaveProperty("disabled", false);
    },
    { timeout: APPROVE_DELAY_MS * 3 },
  );
  return approve;
}

function answers(calls: readonly { command: string; args: unknown }[]): unknown[] {
  return calls
    .filter((call) => call.command === IPC_COMMANDS.answerConfirmation)
    .map((call) => call.args);
}

describe("ConfirmationDialog content", () => {
  it("should name the action when a confirmation is requested", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    expect(within(dialog).getByText("Oublier un souvenir")).toBeTruthy();
  });

  it("should name the risk when a confirmation is requested", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    expect(within(dialog).getByText("Action sensible")).toBeTruthy();
  });

  it("should quote the detail when a confirmation is requested", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    expect(within(dialog).getByText("Maman aime le thé")).toBeTruthy();
  });

  it("should label the replaced text apart from the new one when a memory is updated", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, UPDATE);

    // Assert
    const labels = within(dialog)
      .getAllByText(/^(Texte actuel|Nouveau texte) :$/)
      .map((label) => label.textContent);
    expect(labels).toEqual(["Texte actuel :", "Nouveau texte :"]);
  });

  it("should show both places when an element is moved", async () => {
    // Arrange
    const { turn } = await runningTurn();
    const move = {
      ...FORGET,
      tool: "move_item",
      action: "tools.files.move",
      place: "C:\\Documents\\a.txt",
      detail: "C:\\Documents\\b.txt",
    };

    // Act
    const dialog = ask(turn, move);

    // Assert
    const quotes = [...dialog.querySelectorAll(".confirmation__quote")].map((q) => q.textContent);
    expect(quotes).toEqual([
      "Emplacement :C:\\Documents\\a.txt",
      "Nouvel emplacement :C:\\Documents\\b.txt",
    ]);
  });

  it.each([
    ["tools.files.createFile", "Contenu :"],
    ["tools.files.append", "Texte ajouté :"],
    ["tools.control.use", "Tâche :"],
    ["tools.control.write", "Texte à écrire :"],
    ["tools.control.press", "Touche :"],
    ["tools.control.click", "Application :"],
    ["tools.control.visit", "Site :"],
    ["tools.control.scroll", "Déjà écrit par NEXUS dans cette tâche :"],
  ])("should name each text when the action is %s", async (action, label) => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, action, place: "C:\\Documents\\a.txt" });

    // Assert
    expect(within(dialog).getByText(label)).toBeTruthy();
  });

  it("should announce the length when a text overflows its frame", async () => {
    // Arrange
    const { turn } = await runningTurn();
    const detail = `début${"\n".repeat(300)}fin`;

    // Act
    const dialog = ask(turn, { ...FORGET, action: "tools.files.createFile", detail });

    // Assert
    expect(within(dialog).getByText(/301 lignes/)).toBeTruthy();
  });

  it("should say the new text is empty when a passage is removed", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...UPDATE, action: "tools.files.edit", detail: "" });

    // Assert
    expect(within(dialog).getByText("(vide)")).toBeTruthy();
  });

  it("should describe the request to screen readers when the dialog opens", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    const body = document.getElementById(dialog.getAttribute("aria-describedby") ?? "");
    expect(body?.textContent).toContain("Oublier un souvenir");
  });

  it("should say when the request expires", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    expect(within(dialog).getByText(/refusée dans 120 s/)).toBeTruthy();
  });

  it("should say the refusal is under way when the delay is over", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, { ...FORGET, expiresInSeconds: 0 });

    // Assert
    expect(within(dialog).getByText("Délai écoulé : refus en cours…")).toBeTruthy();
  });

  it("should say NEXUS waits for an answer while the request is open", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    ask(turn, FORGET);

    // Assert
    expect(screen.getByTestId("conversation-announcement").textContent).toBe(
      "NEXUS attend ton accord…",
    );
  });
});

describe("ConfirmationDialog answers", () => {
  it("should focus Refuse when the dialog opens", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    ask(turn, FORGET);

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Refuser" }));
  });

  it("should approve the request when Allow is clicked", async () => {
    // Arrange
    const { turn, user, calls } = await runningTurn();
    ask(turn, FORGET);

    const approve = await approveButton();

    // Act
    await user.click(approve);

    // Assert
    expect(answers(calls)).toEqual([{ id: 7, approved: true }]);
  });

  it("should ignore Allow when the dialog has just opened", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    ask(turn, FORGET);

    // Assert
    expect(screen.getByRole("button", { name: "Autoriser" })).toHaveProperty("disabled", true);
  });

  it("should reject the request when Refuse is clicked", async () => {
    // Arrange
    const { turn, user, calls } = await runningTurn();
    ask(turn, FORGET);

    // Act
    await user.click(screen.getByRole("button", { name: "Refuser" }));

    // Assert
    expect(answers(calls)).toEqual([{ id: 7, approved: false }]);
  });

  it("should reject the request when Escape is pressed", async () => {
    // Arrange
    const { turn, user, calls } = await runningTurn();
    ask(turn, FORGET);

    // Act
    await user.keyboard("{Escape}");

    // Assert
    expect(answers(calls)).toEqual([{ id: 7, approved: false }]);
  });

  it("should keep the browser from closing the dialog when Escape is pressed", async () => {
    // Arrange
    const { turn } = await runningTurn();
    const dialog = ask(turn, FORGET);

    // Act
    const handled = fireEvent.keyDown(dialog, { key: "Escape" });

    // Assert
    expect(handled).toBe(false);
  });

  it("should reject the request and stay open when the browser asks to close it", async () => {
    // Arrange
    const { turn, calls } = await runningTurn();
    const dialog = ask(turn, FORGET);

    // Act
    const cancel = new Event("cancel", { cancelable: true });
    fireEvent(dialog, cancel);

    // Assert
    await waitFor(() => {
      expect(answers(calls)).toEqual([{ id: 7, approved: false }]);
    });
  });

  it("should prevent the closing when the browser asks to close it", async () => {
    // Arrange
    const { turn } = await runningTurn();
    const dialog = ask(turn, FORGET);

    // Act
    const cancel = new Event("cancel", { cancelable: true });
    fireEvent(dialog, cancel);

    // Assert
    expect(cancel.defaultPrevented).toBe(true);
  });

  it("should reopen when the browser closes it while the request is open", async () => {
    // Arrange
    const { turn } = await runningTurn();
    const dialog = ask(turn, FORGET) as HTMLDialogElement;

    // Act
    act(() => {
      dialog.close();
    });

    // Assert
    expect(dialog.open).toBe(true);
  });

  it("should show the error when the answer is refused by the core", async () => {
    // Arrange
    const { turn, user } = await runningTurn({
      [IPC_COMMANDS.answerConfirmation]: reject({ code: "CONFIRMATION_UNKNOWN" }),
    });
    ask(turn, FORGET);

    const approve = await approveButton();

    // Act
    await user.click(approve);

    // Assert
    expect(
      await screen.findByText("Cette demande a expiré ou a déjà reçu une réponse."),
    ).toBeTruthy();
  });

  it("should not answer twice when both buttons are clicked quickly", async () => {
    // Arrange
    const { turn, user, calls } = await runningTurn({
      [IPC_COMMANDS.answerConfirmation]: () => new Promise(() => undefined),
    });
    ask(turn, FORGET);

    const approve = await approveButton();

    // Act
    await user.click(approve);
    await user.click(screen.getByRole("button", { name: "Refuser" }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.answerConfirmation)).toBe(1);
  });
});

describe("ConfirmationDialog closing", () => {
  it("should close when the core ends the request", async () => {
    // Arrange
    const { turn } = await runningTurn();
    ask(turn, FORGET);

    // Act
    act(() => {
      turn.emit([{ kind: "confirmationClosed", id: 7, reason: "answered" }]);
    });

    // Assert
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("should give the focus back when the dialog closes", async () => {
    // Arrange
    const { turn, input } = await runningTurn();
    input.focus();
    ask(turn, FORGET);

    // Act
    act(() => {
      turn.emit([{ kind: "confirmationClosed", id: 7, reason: "answered" }]);
    });

    // Assert
    expect(document.activeElement).toBe(input);
  });

  it("should explain the refusal when the request expires", async () => {
    // Arrange
    const { turn } = await runningTurn();
    ask(turn, FORGET);

    // Act
    act(() => {
      turn.emit([{ kind: "confirmationClosed", id: 7, reason: "expired" }]);
    });

    // Assert
    expect(screen.getByText(/restée sans réponse/)).toBeTruthy();
  });

  it("should open the dialog once when effects run twice in StrictMode", async () => {
    // Arrange
    const { turn } = await runningTurn({}, (app) => <StrictMode>{app}</StrictMode>);

    // Act
    const dialog = ask(turn, FORGET) as HTMLDialogElement;

    // Assert
    expect(dialog.open).toBe(true);
  });
});

describe("ConfirmationDialog and emergency stop", () => {
  it("should keep the focus in the window when the stop ends the request", async () => {
    // Arrange
    const { turn, user } = await runningTurn();
    ask(turn, FORGET);
    await act(() => emit(IPC_EVENTS.emergencyStop));
    await act(async () => {
      turn.finish("cancelled");
      await Promise.resolve();
    });

    // Act
    await user.click(screen.getByRole("button", { name: "Fermer" }));

    // Assert
    expect(document.activeElement).not.toBe(document.body);
  });

  it("should keep the focus in the window when the stop disables the sending button", async () => {
    // Arrange
    const { turn, user } = await runningTurn();
    screen.getByRole("button", { name: "Arrêter" }).focus();
    await act(() => emit(IPC_EVENTS.emergencyStop));
    await act(async () => {
      turn.finish("cancelled");
      await Promise.resolve();
    });

    // Act
    await user.click(screen.getByRole("button", { name: "Fermer" }));

    // Assert
    expect(document.activeElement?.className).toBe("shell__content");
  });

  it("should show the time left on the core when the request opens", async () => {
    // Arrange
    const { turn } = await runningTurn();

    // Act
    const dialog = ask(turn, FORGET);

    // Assert
    expect(within(dialog).getByText("120 s")).toBeTruthy();
  });
});
