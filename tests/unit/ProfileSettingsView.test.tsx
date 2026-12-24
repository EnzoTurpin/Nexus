import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { NEVER } from "./support/conversationScreen";
import { USAGE } from "./support/fixtures";
import { answer, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.useRealTimers();
});

function spentLine(): string {
  return (document.querySelector(".profile-settings__spent")?.textContent ?? "").replace(
    /\s/g,
    " ",
  );
}

describe("ProfileSettingsView usage", () => {
  it("should show the spend against the budget when the settings open", async () => {
    // Arrange
    const { user } = openSettings();
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    await screen.findByText(/dépensés sur un budget/);
    expect(spentLine()).toBe("décembre 2026 : 9,00 $ dépensés sur un budget de 15,00 $.");
  });

  it("should say no budget is set when the profile has none", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.monthlyUsage]: answer({ ...USAGE, budgetMicros: null }),
    });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    await screen.findByText(/sans budget fixé/);
    expect(spentLine()).toBe("décembre 2026 : 9,00 $ dépensés, sans budget fixé.");
  });

  it.each([
    ["alert", "Plus de 80 % du budget est utilisé."],
    [
      "exhausted",
      "Budget atteint : NEXUS ne répondra plus ce mois-ci, sauf si tu relèves le budget.",
    ],
  ])("should warn in words when the budget status is %s", async (status, warning) => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.monthlyUsage]: answer({ ...USAGE, status }),
    });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText(warning)).toBeTruthy();
  });

  it("should explain the failure when the usage cannot be read", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.monthlyUsage]: reject({ code: "STORAGE" }),
    });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText(/^Consommation illisible :/)).toBeTruthy();
  });
});

describe("ProfileSettingsView navigation", () => {
  it("should go back to the conversation when back is chosen", async () => {
    // Arrange
    const { user } = openSettings();
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(screen.getByRole("button", { name: "Retour à la conversation" }));

    // Assert
    expect(screen.queryByRole("heading", { name: "Réglages de Melvyn" })).toBeNull();
    expect(screen.getByRole("textbox", { name: "Ton message" })).toBeTruthy();
  });

  it("should hide the conversation while the settings are shown", async () => {
    // Arrange
    const { user } = openSettings();
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(screen.queryByRole("textbox", { name: "Ton message" })).toBeNull();
  });

  it("should offer a retry when the settings cannot be read", async () => {
    // Arrange
    const { calls, user } = openSettings({
      [IPC_COMMANDS.profileSettings]: reject({ code: "STORAGE" }),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Réessayer" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.profileSettings)).toHaveLength(2);
  });

  it("should say the settings are loading while the core has not answered", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.profileSettings]: NEVER });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByRole("heading", { name: "Réglages de Melvyn" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Enregistrer les réglages" })).toBeNull();
  });

  it("should focus the settings title when the settings open", async () => {
    // Arrange
    const { user } = openSettings();
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(document.activeElement).toBe(
      screen.getByRole("heading", { name: "Réglages de Melvyn" }),
    );
  });

  it("should read the usage again when the settings stay open", async () => {
    // Arrange
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { calls } = openSettings();
    render(<App />);
    await showSettings(userEvent.setup({ advanceTimers: vi.advanceTimersByTime }));
    await screen.findByText(/dépensé/u);
    const before = calls.filter((call) => call.command === IPC_COMMANDS.monthlyUsage).length;

    // Act
    await act(() => vi.advanceTimersByTimeAsync(30_000));

    // Assert
    const after = calls.filter((call) => call.command === IPC_COMMANDS.monthlyUsage).length;
    expect(after).toBeGreaterThan(before);
  });
});
