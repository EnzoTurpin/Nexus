import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { commandsSent, NEVER, openProfile, texts, typeMessage } from "./support/conversationScreen";
import { answer, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";
import { heldTurn, streaming } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const MORNING = {
  id: 4,
  text: "Résume ma journée",
  days: 0b000_1001,
  minute: 480,
  capMicros: 150_000,
  active: true,
  pending: null,
};
const DUE = { ...MORNING, pending: "due" };
const MISSED = { ...MORNING, pending: "missed" };

const TEXT = "Ta demande";
const PIN = "Ton code PIN, pour ajouter une routine";
const ADD = { name: "Ajouter la routine" };

describe("Routines in the conversation", () => {
  it("should run the routine by itself when it is due", async () => {
    // Arrange
    const replies = [[DUE], [MORNING]];
    const calls = openProfile({
      [IPC_COMMANDS.routines]: () => replies.shift(),
      [IPC_COMMANDS.runRoutine]: streaming(
        [{ kind: "textDelta", text: "Rien de prévu." }],
        "completed",
      ),
    });

    // Act
    render(<App />);

    // Assert
    await waitFor(() => {
      expect(texts()).toEqual(["Routine : Résume ma journée", "Rien de prévu."]);
    });
    expect(commandsSent(calls, IPC_COMMANDS.runRoutine)).toBe(1);
    expect(argsOf(calls, IPC_COMMANDS.runRoutine)).toEqual([expect.objectContaining({ id: 4 })]);
  });

  it("should wait for a decision when the routine was missed", async () => {
    // Arrange
    const calls = openProfile({ [IPC_COMMANDS.routines]: answer([MISSED]) });

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/Une routine n'est pas partie à l'heure/u)).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.runRoutine)).toBe(0);
  });

  it("should run the missed routine when asked to", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.routines]: answer([MISSED]),
      [IPC_COMMANDS.runRoutine]: NEVER,
    });
    render(<App />);

    // Act
    await userEvent.click(
      await screen.findByRole("button", { name: "Lancer la routine : Résume ma journée" }),
    );

    // Assert
    await waitFor(() => {
      expect(commandsSent(calls, IPC_COMMANDS.runRoutine)).toBe(1);
    });
    expect(screen.queryByRole("button", { name: "Ignorer" })).toBeNull();
    expect(document.activeElement?.className).toBe("conversation-area");
  });

  it("should try only once when the routine fails before it starts", async () => {
    // Arrange
    const turn = heldTurn();
    const calls = openProfile({
      [IPC_COMMANDS.routines]: answer([DUE]),
      [IPC_COMMANDS.runRoutine]: turn.handler,
    });
    render(<App />);
    await screen.findByRole("button", { name: "Arrêter" });

    // Act
    act(() => {
      turn.fail({ code: "STORAGE" });
    });

    // Assert
    await screen.findByText("Erreur d'enregistrement des données.");
    await waitFor(() => {
      expect(commandsSent(calls, IPC_COMMANDS.routines)).toBe(2);
    });
    expect(commandsSent(calls, IPC_COMMANDS.runRoutine)).toBe(1);
  });

  it("should keep the banner when NEXUS is answering", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.routines]: answer([MISSED]),
      [IPC_COMMANDS.sendMessage]: NEVER,
    });
    render(<App />);
    const { user } = await typeMessage("Bonjour");
    const banner = await screen.findByText(/n'est pas partie/u);

    // Act
    await user.keyboard("{Enter}");

    // Assert
    await screen.findByRole("button", { name: "Arrêter" });
    expect(banner.isConnected).toBe(true);
  });

  it("should ignore a click on Stop when the routine has just started", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.routines]: answer([DUE]),
      [IPC_COMMANDS.runRoutine]: NEVER,
    });
    render(<App />);

    // Act
    fireEvent.click(await screen.findByRole("button", { name: "Arrêter" }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.cancelTurn)).toBe(0);
  });

  it("should forget the missed routine when it is dismissed", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.routines]: answer([MISSED]),
      [IPC_COMMANDS.dismissRoutines]: answer([MORNING]),
    });
    render(<App />);

    // Act
    await userEvent.click(await screen.findByRole("button", { name: "Ignorer" }));

    // Assert
    await waitFor(() => {
      expect(screen.queryByRole("button", { name: "Ignorer" })).toBeNull();
    });
    expect(argsOf(calls, IPC_COMMANDS.dismissRoutines)).toEqual([{ ids: [4] }]);
  });

  it("should say so when the routine reached its cap", async () => {
    // Arrange
    const replies = [[DUE], [MORNING]];
    openProfile({
      [IPC_COMMANDS.routines]: () => replies.shift(),
      [IPC_COMMANDS.runRoutine]: answer("routineCapReached"),
    });

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/a atteint son plafond de dépense/u)).toBeTruthy();
  });
});

describe("Routines in the settings", () => {
  it("should describe each routine when the settings open", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.routines]: answer([MORNING]) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText("Lundi, jeudi à 08:00, 0,15 $ au plus")).toBeTruthy();
  });

  it("should add the routine when the form is complete", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.addRoutine]: answer([MORNING]),
    });
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText(TEXT), "Résume ma journée");
    await user.click(screen.getByLabelText("dimanche"));
    await user.type(screen.getByLabelText(PIN), "1234");

    // Act
    await user.click(screen.getByRole("button", ADD));

    // Assert
    expect(await screen.findByText("Routine ajoutée.")).toBeTruthy();
    const routine = { text: "Résume ma journée", days: 63, minute: 480, capMicros: 150_000 };
    expect(argsOf(calls, IPC_COMMANDS.addRoutine)).toEqual([{ pin: "1234", routine }]);
  });

  it("should send nothing when the cap is out of bounds", async () => {
    // Arrange
    const { calls, user } = openSettings();
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText(TEXT), "Résume ma journée");
    const cap = screen.getByLabelText("Plafond par exécution, en dollars");
    await user.clear(cap);
    await user.type(cap, "5");

    // Act
    await user.click(screen.getByRole("button", ADD));

    // Assert
    expect(await screen.findByText("Indique un montant de 0,05 à 1 $.")).toBeTruthy();
    expect(document.activeElement).toBe(cap);
    expect(argsOf(calls, IPC_COMMANDS.addRoutine)).toEqual([]);
  });

  it("should suspend the routine without the PIN when asked to", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.routines]: answer([MORNING]),
      [IPC_COMMANDS.setRoutineActive]: answer([{ ...MORNING, active: false }]),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(
      await screen.findByRole("button", { name: "Suspendre la routine : Résume ma journée" }),
    );

    // Assert
    expect(await screen.findByText(/\(suspendue\)/u)).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setRoutineActive)).toEqual([{ id: 4, active: false }]);
  });

  it("should keep the focus in the section when a routine is deleted", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.routines]: answer([MORNING]),
      [IPC_COMMANDS.deleteRoutine]: answer([]),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(
      await screen.findByRole("button", { name: "Supprimer la routine : Résume ma journée" }),
    );

    // Assert
    expect(await screen.findByText("Routine supprimée.")).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("button", ADD));
  });

  it("should keep the request when the core refuses it", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.addRoutine]: reject({ code: "TOO_MANY_ROUTINES" }),
    });
    render(<App />);
    await showSettings(user);
    const text = await screen.findByLabelText<HTMLInputElement>(TEXT);
    await user.type(text, "Résume ma journée");

    // Act
    await user.click(screen.getByRole("button", ADD));

    // Assert
    expect(await screen.findByText(/déjà 10 routines/u)).toBeTruthy();
    expect(text.value).toBe("Résume ma journée");
  });
});
