import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { BackupSettings } from "../../src/features/settings/BackupSettings";
import { useBackups } from "../../src/features/settings/useBackups";
import { answer, type Handler, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const LOCAL = {
  lastLocal: "2026-12-24",
  notSaved: [],
  folder: null,
  folderAvailable: false,
  lastInFolder: null,
};
const ON_KEY = {
  lastLocal: "2026-12-24",
  notSaved: [],
  folder: "E:\\",
  folderAvailable: true,
  lastInFolder: "2026-12-23",
};

/** Le réglage, avec l'état que tient l'écran des paramètres. */
function Backups() {
  return <BackupSettings backups={useBackups()} />;
}

function renderWith(handlers: Readonly<Record<string, Handler>>) {
  mockBackend(handlers);
  render(<Backups />);
  return userEvent.setup();
}

describe("BackupSettings", () => {
  it("should show the last copy when one exists", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.backupStatus]: answer(LOCAL) });

    // Assert
    expect(await screen.findByText("Dernière copie sur ce PC : 24 décembre 2026.")).toBeTruthy();
  });

  it("should say nothing is saved when no copy exists", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.backupStatus]: answer({ ...LOCAL, lastLocal: null }) });

    // Assert
    expect(await screen.findByText("Aucune sauvegarde pour l'instant.")).toBeTruthy();
  });

  it("should name the profile when it is no longer saved", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.backupStatus]: answer({ ...LOCAL, notSaved: ["Maman"] }) });

    // Assert
    expect(await screen.findByText(/^Maman : données abîmées ou disparues/)).toBeTruthy();
  });

  it("should show the second copy when a folder is chosen", async () => {
    // Arrange
    const user = renderWith({
      [IPC_COMMANDS.backupStatus]: answer(LOCAL),
      [IPC_COMMANDS.chooseBackupFolder]: answer(ON_KEY),
    });

    // Act
    await user.click(screen.getByRole("button", { name: "Choisir un dossier" }));

    // Assert
    expect(await screen.findByText(/Dernière copie dans E:\\ : 23 décembre 2026/)).toBeTruthy();
  });

  it("should keep the state when the folder window is closed", async () => {
    // Arrange
    const user = renderWith({
      [IPC_COMMANDS.backupStatus]: answer(ON_KEY),
      [IPC_COMMANDS.chooseBackupFolder]: answer(null),
    });

    // Act
    await user.click(await screen.findByRole("button", { name: "Changer de dossier" }));

    // Assert
    expect(await screen.findByText(/Dernière copie dans/)).toBeTruthy();
  });

  it("should say the disk is missing when it is unplugged", async () => {
    // Act
    renderWith({
      [IPC_COMMANDS.backupStatus]: answer({
        ...ON_KEY,
        folderAvailable: false,
        lastInFolder: null,
      }),
    });

    // Assert
    expect(await screen.findByText(/n'est pas branché/)).toBeTruthy();
  });

  it("should stop the second copy when asked", async () => {
    // Arrange
    const user = renderWith({
      [IPC_COMMANDS.backupStatus]: answer(ON_KEY),
      [IPC_COMMANDS.forgetBackupFolder]: answer(LOCAL),
    });

    // Act
    await user.click(await screen.findByRole("button", { name: "Ne plus copier ailleurs" }));

    // Assert
    expect(await screen.findByRole("button", { name: "Choisir un dossier" })).toBeTruthy();
  });

  it("should say why when the folder is refused", async () => {
    // Arrange
    const user = renderWith({
      [IPC_COMMANDS.backupStatus]: answer(LOCAL),
      [IPC_COMMANDS.chooseBackupFolder]: reject({ code: "BACKUP_FOLDER_REFUSED" }),
    });

    // Act
    await user.click(screen.getByRole("button", { name: "Choisir un dossier" }));

    // Assert
    expect(await screen.findByText(/NEXUS ne peut pas sauvegarder ici/)).toBeTruthy();
  });
});
