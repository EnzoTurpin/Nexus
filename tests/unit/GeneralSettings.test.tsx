import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { appBackend } from "./support/appBackend";
import { NEVER } from "./support/conversationScreen";
import { answer, type Handler, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const KEY = `sk-ant-${"x".repeat(24)}`;

async function openSettings(overrides: Readonly<Record<string, Handler>> = {}) {
  const calls = mockBackend(
    appBackend({
      [IPC_COMMANDS.setApiKey]: answer(null),
      [IPC_COMMANDS.deleteApiKey]: answer(null),
      ...overrides,
    }),
  );
  render(<App />);
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Paramètres" }));
  return { calls, user };
}

function sent(calls: ReturnType<typeof mockBackend>, command: string) {
  return calls.filter((call) => call.command === command);
}

function status() {
  const section = screen.getByRole("region", { name: "Clé d'API Anthropic" });
  return within(section).getByRole("status").textContent;
}

describe("GeneralSettings", () => {
  it("should open the settings without unlocking a profile when chosen", async () => {
    // Arrange
    const calls = mockBackend(appBackend());
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Paramètres" }));

    // Assert
    expect(screen.getByRole("heading", { name: "Paramètres" })).toBeTruthy();
    expect(sent(calls, IPC_COMMANDS.unlockProfile)).toHaveLength(0);
  });

  it("should say a key is stored when one is configured", async () => {
    // Act
    await openSettings();

    // Assert
    expect(
      screen.getByText(
        "Une clé est rangée dans le Gestionnaire d'identifiants Windows. Elle n'est jamais réaffichée.",
      ),
    ).toBeTruthy();
  });

  it("should say no key is stored when none is configured", async () => {
    // Act
    await openSettings({ [IPC_COMMANDS.apiKeyStatus]: answer({ configured: false }) });

    // Assert
    expect(
      screen.getByText("Aucune clé enregistrée : NEXUS ne peut pas parler à Claude."),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Supprimer la clé" })).toBeNull();
  });

  it("should send the trimmed key without PIN when replacing it", async () => {
    // Arrange
    const { calls, user } = await openSettings();
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), ` ${KEY}  `);

    // Act
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Assert
    expect(sent(calls, IPC_COMMANDS.setApiKey).map((call) => call.args)).toEqual([{ key: KEY }]);
  });

  it("should announce the saved key and empty the field when the backend accepts it", async () => {
    // Arrange
    const { user } = await openSettings();
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Assert
    expect(await screen.findByText("Clé enregistrée.")).toBeTruthy();
    expect(screen.getByLabelText<HTMLInputElement>("Nouvelle clé d'API").value).toBe("");
  });

  it("should switch to the stored key wording when the first key is saved", async () => {
    // Arrange
    const { user } = await openSettings({
      [IPC_COMMANDS.apiKeyStatus]: answer({ configured: false }),
    });
    await user.type(screen.getByLabelText("Clé d'API"), KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer la clé" }));

    // Assert
    expect(await screen.findByRole("button", { name: "Supprimer la clé" })).toBeTruthy();
  });

  it("should refuse a malformed key without calling the backend", async () => {
    // Arrange
    const { calls, user } = await openSettings();
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), "pas-une-cle");

    // Act
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Assert
    expect(screen.getByRole("alert").textContent).toBe(
      "Cette clé ne ressemble pas à une clé d'API Anthropic.",
    );
    expect(sent(calls, IPC_COMMANDS.setApiKey)).toHaveLength(0);
  });

  it("should show the backend error when the key cannot be saved", async () => {
    // Arrange
    const { user } = await openSettings({
      [IPC_COMMANDS.setApiKey]: reject({ code: "KEYRING_UNAVAILABLE" }),
    });
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Assert
    expect(
      await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas."),
    ).toBeTruthy();
    expect(status()).toBe("");
  });

  it("should ask before deleting the key when delete is chosen", async () => {
    // Arrange
    const { calls, user } = await openSettings();

    // Act
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Assert
    expect(screen.getByRole("group", { name: /^Supprimer la clé \?/ })).toBeTruthy();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Annuler" }));
    expect(sent(calls, IPC_COMMANDS.deleteApiKey)).toHaveLength(0);
  });

  it("should keep the key and refocus the delete button when cancel is chosen", async () => {
    // Arrange
    const { calls, user } = await openSettings();
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Act
    await user.click(screen.getByRole("button", { name: "Annuler" }));

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Supprimer la clé" }));
    expect(sent(calls, IPC_COMMANDS.deleteApiKey)).toHaveLength(0);
  });

  it("should delete the key and focus the key field when deletion is confirmed", async () => {
    // Arrange
    const { calls, user } = await openSettings();
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Act
    await user.click(screen.getByRole("button", { name: "Supprimer" }));

    // Assert
    expect(await screen.findByText("Clé supprimée.")).toBeTruthy();
    expect(sent(calls, IPC_COMMANDS.deleteApiKey)).toHaveLength(1);
    expect(document.activeElement).toBe(screen.getByLabelText("Clé d'API"));
  });

  it("should keep the question and show the error when deletion fails", async () => {
    // Arrange
    const { user } = await openSettings({
      [IPC_COMMANDS.deleteApiKey]: reject({ code: "KEYRING_UNAVAILABLE" }),
    });
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Act
    await user.click(screen.getByRole("button", { name: "Supprimer" }));

    // Assert
    expect(
      await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas."),
    ).toBeTruthy();
    expect(screen.getByRole("group", { name: /^Supprimer la clé \?/ })).toBeTruthy();
  });

  it("should return to the profiles when back is chosen", async () => {
    // Arrange
    const { user } = await openSettings();

    // Act
    await user.click(screen.getByRole("button", { name: "Retour aux profils" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" })).toBeTruthy();
  });

  it("should stay on the settings when back is chosen during a save", async () => {
    // Arrange
    const { user } = await openSettings({ [IPC_COMMANDS.setApiKey]: NEVER });
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), KEY);
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Act
    await user.click(screen.getByRole("button", { name: "Retour aux profils" }));

    // Assert
    expect(screen.getByRole("heading", { name: "Paramètres" })).toBeTruthy();
  });

  it("should not send a key while the deletion is pending", async () => {
    // Arrange
    const { calls, user } = await openSettings({ [IPC_COMMANDS.deleteApiKey]: NEVER });
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));
    await user.click(screen.getByRole("button", { name: "Supprimer" }));
    await user.type(screen.getByLabelText("Nouvelle clé d'API"), KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Assert
    expect(sent(calls, IPC_COMMANDS.setApiKey)).toHaveLength(0);
  });

  it("should keep the focus on the confirm button while the deletion is pending", async () => {
    // Arrange
    const { user } = await openSettings({ [IPC_COMMANDS.deleteApiKey]: NEVER });
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Act
    await user.click(screen.getByRole("button", { name: "Supprimer" }));

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Suppression…" }));
  });

  it("should clear the notice when a new key is typed", async () => {
    // Arrange
    const { user } = await openSettings();
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));
    await user.click(screen.getByRole("button", { name: "Supprimer" }));
    await screen.findByText("Clé supprimée.");

    // Act
    await user.type(screen.getByLabelText("Clé d'API"), "s");

    // Assert
    expect(status()).toBe("");
  });

  it("should clear the deletion error when the deletion is cancelled", async () => {
    // Arrange
    const { user } = await openSettings({
      [IPC_COMMANDS.deleteApiKey]: reject({ code: "KEYRING_UNAVAILABLE" }),
    });
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));
    await user.click(screen.getByRole("button", { name: "Supprimer" }));
    await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas.");

    // Act
    await user.click(screen.getByRole("button", { name: "Annuler" }));
    await user.click(screen.getByRole("button", { name: "Supprimer la clé" }));

    // Assert
    expect(screen.queryByText("Le Gestionnaire d'identifiants Windows ne répond pas.")).toBeNull();
  });

  it("should clear the format error when the key is typed again", async () => {
    // Arrange
    const { user } = await openSettings();
    const field = screen.getByLabelText("Nouvelle clé d'API");
    await user.type(field, "pas-une-cle");
    await user.click(screen.getByRole("button", { name: "Remplacer la clé" }));

    // Act
    await user.type(field, "x");

    // Assert
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
