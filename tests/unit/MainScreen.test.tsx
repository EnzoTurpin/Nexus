import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { pinResetText } from "../../src/features/main/PinResetNotice";
import { ACTIVE_MELVYN, MAMAN, MELVYN } from "./support/fixtures";
import { appBackend } from "./support/appBackend";
import { answer, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const RESET = { resetBy: "maman", at: "2026-12-20T18:30:00Z" };

describe("MainScreen", () => {
  it("should lock the profile and show the profiles when switching profile", async () => {
    // Arrange
    const calls = mockBackend(
      appBackend({
        [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN),
        [IPC_COMMANDS.lockProfile]: answer(null),
      }),
    );
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Changer de profil" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" })).toBeTruthy();
    expect(calls.some((call) => call.command === IPC_COMMANDS.lockProfile)).toBe(true);
  });

  it("should stay on the profile and explain when locking fails", async () => {
    // Arrange
    mockBackend(
      appBackend({
        [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN),
        [IPC_COMMANDS.lockProfile]: reject({ code: "STORAGE" }),
      }),
    );
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Changer de profil" }));

    // Assert
    expect(await screen.findByText("Erreur d'enregistrement des données.")).toBeTruthy();
  });

  it("should tell the profile who reset its PIN when it opens", async () => {
    // Arrange
    mockBackend(
      appBackend({
        [IPC_COMMANDS.activeProfile]: answer({ ...ACTIVE_MELVYN, pinResets: [RESET] }),
      }),
    );

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/réinitialisé par Maman le/)).toBeTruthy();
  });

  it("should show the last reset and the total when there were several", async () => {
    // Arrange
    const older = { resetBy: "maman", at: "2026-11-02T08:00:00Z" };
    mockBackend(
      appBackend({
        [IPC_COMMANDS.activeProfile]: answer({ ...ACTIVE_MELVYN, pinResets: [RESET, older] }),
      }),
    );

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/20 décembre 2026.*2 réinitialisations en tout\./)).toBeTruthy();
  });

  it("should hide the PIN reset notice when dismissed", async () => {
    // Arrange
    mockBackend(
      appBackend({
        [IPC_COMMANDS.activeProfile]: answer({ ...ACTIVE_MELVYN, pinResets: [RESET] }),
      }),
    );
    render(<App />);
    const user = userEvent.setup();
    await screen.findByText(/réinitialisé par Maman/);

    // Act
    await user.click(screen.getByRole("button", { name: "Fermer" }));

    // Assert
    expect(screen.queryByText(/réinitialisé par Maman/)).toBeNull();
  });
});

describe("pinResetText", () => {
  it("should name the author and the local date when the author is known", () => {
    // Act
    const text = pinResetText(RESET, [MELVYN, MAMAN]);

    // Assert
    expect(text).toBe("Ton code PIN a été réinitialisé par Maman le 20 décembre 2026 à 19:30.");
  });

  it("should omit the date when it cannot be read", () => {
    // Act
    const text = pinResetText({ resetBy: "maman", at: "pas une date" }, [MAMAN]);

    // Assert
    expect(text).toBe("Ton code PIN a été réinitialisé par Maman.");
  });

  it("should fall back to a neutral author when the profile no longer exists", () => {
    // Act
    const text = pinResetText(RESET, [MELVYN]);

    // Assert
    expect(text).toMatch(/^Ton code PIN a été réinitialisé par un autre profil le /);
  });
});
