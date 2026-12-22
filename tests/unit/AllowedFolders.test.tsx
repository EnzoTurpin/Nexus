import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { answer, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
});

const PHOTOS = { id: 1, path: "D:\\Photos", available: true };
const NOTES = { id: 2, path: "D:\\Notes", available: true };

const ADD = "Ajouter un dossier…";
const PIN_LABEL = "Ton code PIN, pour changer les dossiers";

describe("AllowedFolders", () => {
  it("should say no folder is allowed when the profile is new", async () => {
    // Arrange
    const { user } = openSettings();
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText("Aucun dossier autorisé.")).toBeTruthy();
  });

  it("should show the new folder when one is picked", async () => {
    // Arrange
    const { calls, user } = openSettings({ [IPC_COMMANDS.addFolder]: answer([PHOTOS]) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ADD }));

    // Assert
    expect(await screen.findByText("D:\\Photos")).toBeTruthy();
    expect(screen.getByText("Dossier ajouté.").getAttribute("role")).toBe("status");
    expect(argsOf(calls, IPC_COMMANDS.addFolder)).toEqual([{ pin: null }]);
  });

  it("should keep the list when the picker is closed", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.allowedFolders]: answer([PHOTOS]),
      [IPC_COMMANDS.addFolder]: answer(null),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ADD }));

    // Assert
    expect(await screen.findByText("Aucun dossier choisi.")).toBeTruthy();
    expect(screen.getByText("D:\\Photos")).toBeTruthy();
  });

  it("should remove only the chosen folder when asked", async () => {
    // Arrange
    const { calls, user } = openSettings({
      [IPC_COMMANDS.allowedFolders]: answer([NOTES, PHOTOS]),
      [IPC_COMMANDS.removeFolder]: answer([NOTES]),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Retirer D:\\Photos" }));

    // Assert
    expect(await screen.findByText("Dossier retiré.")).toBeTruthy();
    expect(screen.queryByText("D:\\Photos")).toBeNull();
    expect(argsOf(calls, IPC_COMMANDS.removeFolder)).toEqual([{ pin: null, id: 1 }]);
  });

  it("should move the focus to the add button when a folder is removed", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.allowedFolders]: answer([PHOTOS]),
      [IPC_COMMANDS.removeFolder]: answer([]),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Retirer D:\\Photos" }));

    // Assert
    await screen.findByText("Dossier retiré.");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: ADD }));
  });

  it("should ask for the PIN before opening the picker when the profile has one", async () => {
    // Arrange
    const { calls, user } = openSettings(WITH_PIN);
    render(<App />);
    await showSettings(user);
    const pin = await screen.findByLabelText(PIN_LABEL);

    // Act
    await user.click(screen.getByRole("button", { name: ADD }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.addFolder)).toEqual([]);
    expect(document.activeElement).toBe(pin);
  });

  it("should ask for the PIN before removing when the profile has one", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.allowedFolders]: answer([PHOTOS]),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Retirer D:\\Photos" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.removeFolder)).toEqual([]);
    expect(document.activeElement).toBe(screen.getByLabelText(PIN_LABEL));
  });

  it("should empty the PIN when it is refused", async () => {
    // Arrange
    const { user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.addFolder]: reject({ code: "PIN_REJECTED" }),
    });
    render(<App />);
    await showSettings(user);
    const pin = await screen.findByLabelText<HTMLInputElement>(PIN_LABEL);
    await user.type(pin, "0000");

    // Act
    await user.click(screen.getByRole("button", { name: ADD }));

    // Assert
    await screen.findByRole("alert");
    expect(pin.value).toBe("");
    expect(document.activeElement).toBe(pin);
  });

  it("should explain why when the folder is refused", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.addFolder]: reject({ code: "FOLDER_REFUSED" }),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ADD }));

    // Assert
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("NEXUS ne peut pas utiliser ce dossier");
  });

  it("should say a folder is missing when it can no longer be read", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.allowedFolders]: answer([{ ...PHOTOS, available: false }]),
    });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText("(introuvable ou remplacé)")).toBeTruthy();
  });

  it("should read the folders again when retried after a failure", async () => {
    // Arrange
    const replies = [reject({ code: "STORAGE" }), answer([PHOTOS])];
    const { user } = openSettings({
      [IPC_COMMANDS.allowedFolders]: (args) => replies.shift()?.(args),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Relire les dossiers" }));

    // Assert
    expect(await screen.findByText("D:\\Photos")).toBeTruthy();
  });
});
