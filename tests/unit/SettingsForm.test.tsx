import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { typeMessage } from "./support/conversationScreen";
import { SETTINGS } from "./support/fixtures";
import { answer, reject } from "./support/mockBackend";
import { WITH_PIN, argsOf, openSettings, showSettings } from "./support/profileSettingsScreen";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const SAVE = { name: "Enregistrer les réglages" };

async function settingsShown(overrides = {}) {
  const opened = openSettings(overrides);
  render(<App />);
  await showSettings(opened.user);
  await screen.findByRole("button", SAVE);
  return opened;
}

function field(label: string): HTMLInputElement {
  return screen.getByLabelText<HTMLInputElement>(label);
}

describe("SettingsForm", () => {
  it("should fill the form with the stored settings when it opens", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    expect([
      field("Nom affiché").value,
      field("Prudent").checked,
      field("Retenir des souvenirs").checked,
      field("Budget mensuel en dollars (facultatif)").value,
    ]).toEqual(["Melvyn", true, true, "15"]);
  });

  it("should offer mouse and keyboard unchecked and say what they do", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    const input = screen.getByRole<HTMLInputElement>("checkbox", { name: "Clavier et souris" });
    expect([input.disabled, input.checked]).toEqual([false, false]);
    expect(screen.getByText(/^Clavier et souris : quand/).id).toBe(
      input.getAttribute("aria-describedby"),
    );
  });

  it("should offer files unchecked and say where they go when their tools exist", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    const files = field("Lire et ranger des fichiers");
    expect([files.disabled, files.checked]).toEqual([false, false]);
    expect(screen.getByText(/^Fichiers : NEXUS lit/).id).toBe(
      files.getAttribute("aria-describedby"),
    );
  });

  it("should offer web search unchecked and say what is sent when its tool exists", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    const web = field("Recherche sur le web");
    expect([web.disabled, web.checked]).toEqual([false, false]);
    expect(screen.getByText(/^Web : NEXUS cherche et lit des pages/).id).toBe(
      web.getAttribute("aria-describedby"),
    );
  });

  it("should offer screen unchecked and say what is sent when its tool exists", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    const look = field("Regarder l'écran");
    expect([look.disabled, look.checked]).toEqual([false, false]);
    expect(screen.getByText(/^Regarder l'écran : quand tu le demandes/).id).toBe(
      look.getAttribute("aria-describedby"),
    );
  });

  it("should offer notes, tasks and reminders when their tools exist", async () => {
    // Arrange
    const opened = openSettings();
    render(<App />);

    // Act
    await showSettings(opened.user);
    await screen.findByRole("button", SAVE);

    // Assert
    expect(field("Notes, tâches et rappels").disabled).toBe(false);
  });

  it("should send the edited settings without PIN when the profile has none", async () => {
    // Arrange
    const { calls, user } = await settingsShown();
    await user.click(field("Libre"));
    await user.click(field("Retenir des souvenirs"));
    await user.clear(field("Budget mensuel en dollars (facultatif)"));
    await user.type(field("Budget mensuel en dollars (facultatif)"), "12,50");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toEqual([
      {
        pin: null,
        settings: {
          displayName: "Melvyn",
          autonomy: "free",
          capabilities: ["organization"],
          monthlyBudgetMicros: 12_500_000,
        },
      },
    ]);
  });

  it("should send no budget when the budget field is emptied", async () => {
    // Arrange
    const { calls, user } = await settingsShown();
    await user.clear(field("Budget mensuel en dollars (facultatif)"));

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toMatchObject([
      { settings: { monthlyBudgetMicros: null } },
    ]);
  });

  it("should refuse a malformed budget without calling the core", async () => {
    // Arrange
    const { calls, user } = await settingsShown();
    await user.clear(field("Budget mensuel en dollars (facultatif)"));
    await user.type(field("Budget mensuel en dollars (facultatif)"), "0");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(screen.getByRole("alert").textContent).toBe(
      "Indique un montant supérieur à 0, avec au plus deux décimales (par exemple 10 ou 12,50).",
    );
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toHaveLength(0);
  });

  it("should refuse an empty name without calling the core", async () => {
    // Arrange
    const { calls, user } = await settingsShown();
    await user.clear(field("Nom affiché"));

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(screen.getByRole("alert").textContent).toBe("Indique un nom de 1 à 40 caractères.");
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toHaveLength(0);
  });

  it("should rename the profile everywhere when the new name is saved", async () => {
    // Arrange
    const { user } = await settingsShown({
      [IPC_COMMANDS.updateProfileSettings]: answer({ ...SETTINGS, displayName: "Mel" }),
    });
    await user.clear(field("Nom affiché"));
    await user.type(field("Nom affiché"), "Mel");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Mel" })).toBeTruthy();
    expect(screen.getByText("Réglages enregistrés.")).toBeTruthy();
  });

  it("should read the usage again when the settings are saved", async () => {
    // Arrange
    const { calls, user } = await settingsShown();
    const before = argsOf(calls, IPC_COMMANDS.monthlyUsage).length;

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    await screen.findByText("Réglages enregistrés.");
    expect(argsOf(calls, IPC_COMMANDS.monthlyUsage)).toHaveLength(before + 1);
  });

  it("should ask for the PIN when the profile has one", async () => {
    // Arrange
    const { calls, user } = await settingsShown({
      ...WITH_PIN,
    });

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(screen.getByRole("alert").textContent).toBe("Saisis ton code PIN.");
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toHaveLength(0);
  });

  it("should send the PIN and empty its field when the profile has one", async () => {
    // Arrange
    const { calls, user } = await settingsShown({
      ...WITH_PIN,
      [IPC_COMMANDS.updateProfileSettings]: answer({ ...SETTINGS, hasPin: true }),
    });
    await user.type(field("Ton code PIN, pour enregistrer"), "4826");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toMatchObject([{ pin: "4826" }]);
    expect(field("Ton code PIN, pour enregistrer").value).toBe("");
  });

  it("should focus the emptied PIN field when the PIN is rejected", async () => {
    // Arrange
    const { user } = await settingsShown({
      ...WITH_PIN,
      [IPC_COMMANDS.updateProfileSettings]: reject({ code: "PIN_REJECTED" }),
    });
    await user.type(field("Ton code PIN, pour enregistrer"), "0000");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    await screen.findByRole("alert");
    expect(document.activeElement).toBe(field("Ton code PIN, pour enregistrer"));
  });

  it("should bring back the conversation when NEXUS asks for approval", async () => {
    // Arrange
    const turn = heldTurn();
    const { user } = openSettings({ [IPC_COMMANDS.sendMessage]: turn.handler });
    render(<App />);
    await typeMessage("Oublie ça");
    await user.keyboard("{Enter}");
    await screen.findByRole("button", { name: "Arrêter" });
    await showSettings(user);

    // Act
    act(() => {
      turn.emit([
        {
          kind: "confirmationRequested",
          id: 7,
          tool: "forget_memory",
          capability: "memory",
          risk: "sensitive",
          action: "tools.memory.forget",
          detail: "Maman aime le thé",
          expiresInSeconds: 120,
        },
      ]);
    });

    // Assert
    expect(
      await screen.findByRole("alertdialog", { name: "NEXUS demande ton accord" }),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Réglages de Melvyn" })).toBeNull();
  });

  it("should keep a stored budget below the cent when its field is untouched", async () => {
    // Arrange
    const { calls, user } = await settingsShown({
      [IPC_COMMANDS.profileSettings]: answer({ ...SETTINGS, monthlyBudgetMicros: 5_000_001 }),
    });

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.updateProfileSettings)).toMatchObject([
      { settings: { monthlyBudgetMicros: 5_000_001 } },
    ]);
  });

  it("should focus the first invalid field when the form is refused", async () => {
    // Arrange
    const { user } = await settingsShown();
    await user.clear(field("Nom affiché"));

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(document.activeElement).toBe(field("Nom affiché"));
  });

  it("should clear a field error when the field is typed again", async () => {
    // Arrange
    const { user } = await settingsShown();
    await user.clear(field("Nom affiché"));
    await user.click(screen.getByRole("button", SAVE));

    // Act
    await user.type(field("Nom affiché"), "M");

    // Assert
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("should leave the PIN field alone when the core refuses for another reason", async () => {
    // Arrange
    const { user } = await settingsShown({
      ...WITH_PIN,
      [IPC_COMMANDS.updateProfileSettings]: reject({ code: "STORAGE" }),
    });
    await user.type(field("Ton code PIN, pour enregistrer"), "4826");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    await screen.findByRole("alert");
    expect(document.activeElement).not.toBe(field("Ton code PIN, pour enregistrer"));
  });

  it("should show the budget as stored when the settings are saved", async () => {
    // Arrange
    const { user } = await settingsShown({
      [IPC_COMMANDS.updateProfileSettings]: answer({
        ...SETTINGS,
        monthlyBudgetMicros: 12_500_000,
      }),
    });
    await user.clear(field("Budget mensuel en dollars (facultatif)"));
    await user.type(field("Budget mensuel en dollars (facultatif)"), "12.5");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    await screen.findByText("Réglages enregistrés.");
    expect(field("Budget mensuel en dollars (facultatif)").value).toBe("12,50");
  });
});
