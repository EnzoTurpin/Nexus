import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { ACTIVE_MELVYN, MAMAN } from "./support/fixtures";
import { appBackend } from "./support/appBackend";
import { NEVER } from "./support/conversationScreen";
import { answer, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
  vi.useRealTimers();
});

const ACTIVE_MAMAN = { ...MAMAN, pinResets: [] };

async function card(name: string) {
  return within((await screen.findByRole("heading", { name })).closest("li") as HTMLElement);
}

describe("ProfilesScreen", () => {
  it("should unlock without PIN when the profile has none", async () => {
    // Arrange
    const calls = mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: answer(ACTIVE_MELVYN) }));
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Continuer en tant que Melvyn" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Melvyn" })).toBeTruthy();
    expect(calls.find((call) => call.command === IPC_COMMANDS.unlockProfile)?.args).toEqual({
      id: "melvyn",
      pin: null,
    });
  });

  it("should light one segment per digit when a PIN is typed", async () => {
    // Arrange
    mockBackend(appBackend());
    render(<App />);
    const user = userEvent.setup();
    const input = (await card("Maman")).getByLabelText("Code PIN de Maman");

    // Act
    await user.type(input, "482");

    // Assert
    expect(document.querySelectorAll(".profile-face__segment--lit")).toHaveLength(3);
  });

  it("should send the typed PIN when the profile has one", async () => {
    // Arrange
    const calls = mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: answer(ACTIVE_MAMAN) }));
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");

    // Act
    await user.type(maman.getByLabelText("Code PIN de Maman"), "4826");
    await user.click(maman.getByRole("button", { name: "Valider" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Maman" })).toBeTruthy();
    expect(calls.find((call) => call.command === IPC_COMMANDS.unlockProfile)?.args).toEqual({
      id: "maman",
      pin: "4826",
    });
  });

  it("should show the rejection and empty the field when the PIN is wrong", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_REJECTED" }) }));
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");

    // Act
    await user.type(maman.getByLabelText("Code PIN de Maman"), "0000");
    await user.click(maman.getByRole("button", { name: "Valider" }));

    // Assert
    expect(await maman.findByText("Code PIN incorrect.")).toBeTruthy();
    expect(maman.getByLabelText<HTMLInputElement>("Code PIN de Maman").value).toBe("");
  });

  it("should count down and disable the form when the PIN is locked", async () => {
    // Arrange
    mockBackend(
      appBackend({
        [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_LOCKED", retryAfterSeconds: 3 }),
      }),
    );
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");
    await user.type(maman.getByLabelText("Code PIN de Maman"), "0000");

    // Act
    await user.click(maman.getByRole("button", { name: "Valider" }));

    // Assert
    expect(await maman.findByText("Trop d'essais : réessaie dans 3 s.")).toBeTruthy();
    expect(maman.getByRole("button", { name: "Réessayer dans 3 s" })).toHaveProperty(
      "disabled",
      true,
    );
  });

  it("should enable the form again when the lock has expired", async () => {
    // Arrange
    mockBackend(
      appBackend({
        [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_LOCKED", retryAfterSeconds: 1 }),
      }),
    );
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");
    await user.type(maman.getByLabelText("Code PIN de Maman"), "0000");
    await user.click(maman.getByRole("button", { name: "Valider" }));
    await maman.findByText("Trop d'essais : réessaie dans 1 s.");

    // Act
    await act(() => new Promise((resolve) => setTimeout(resolve, 1100)));

    // Assert
    expect(maman.getByRole("button", { name: "Valider" })).toHaveProperty("disabled", false);
    expect(maman.queryByRole("alert")).toBeNull();
  });

  it("should clear the shortcut warning when the core registered it at unlock", async () => {
    // Arrange
    let registered = false;
    mockBackend(
      appBackend({
        [IPC_COMMANDS.emergencyShortcutStatus]: () => ({ registered, shortcut: "x" }),
        [IPC_COMMANDS.unlockProfile]: () => {
          registered = true;
          return ACTIVE_MELVYN;
        },
      }),
    );
    render(<App />);
    const user = userEvent.setup();
    await screen.findByText(/Ctrl\+Alt\+Échap est pris/);

    // Act
    await user.click(await screen.findByRole("button", { name: "Continuer en tant que Melvyn" }));

    // Assert
    await screen.findByRole("heading", { name: "Bonjour Melvyn" });
    expect(screen.queryByText(/Ctrl\+Alt\+Échap est pris/)).toBeNull();
  });

  it("should return the focus to the emptied PIN field when the PIN is rejected", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_REJECTED" }) }));
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");
    await user.type(maman.getByLabelText("Code PIN de Maman"), "0000");

    // Act
    await user.click(maman.getByRole("button", { name: "Valider" }));

    // Assert
    await maman.findByText("Code PIN incorrect.");
    expect(document.activeElement).toBe(maman.getByLabelText("Code PIN de Maman"));
  });

  it("should give a vague delay when the lock has no duration", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: reject({ code: "PIN_LOCKED" }) }));
    render(<App />);
    const user = userEvent.setup();
    const maman = await card("Maman");
    await user.type(maman.getByLabelText("Code PIN de Maman"), "0000");

    // Act
    await user.click(maman.getByRole("button", { name: "Valider" }));

    // Assert
    expect(await maman.findByText("Trop d'essais : réessaie dans un moment.")).toBeTruthy();
  });

  it("should keep the profile open when the shortcut status cannot be read after unlock", async () => {
    // Arrange
    let reads = 0;
    mockBackend(
      appBackend({
        [IPC_COMMANDS.emergencyShortcutStatus]: () =>
          reads++ === 0 ? { registered: true, shortcut: "x" } : Promise.reject(new Error("x")),
        [IPC_COMMANDS.unlockProfile]: answer(ACTIVE_MELVYN),
      }),
    );
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Continuer en tant que Melvyn" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Melvyn" })).toBeTruthy();
    expect(await screen.findByText(/n'a pas pu vérifier Ctrl\+Alt\+Échap/)).toBeTruthy();
  });

  it("should disable the settings while a profile is unlocking", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: NEVER }));
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Continuer en tant que Melvyn" }));

    // Assert
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Paramètres" }).disabled).toBe(
      true,
    );
  });

  it("should disable the other profiles while one is unlocking", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.unlockProfile]: NEVER }));
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Continuer en tant que Melvyn" }));

    // Assert
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Valider" }).disabled).toBe(true);
  });
});
