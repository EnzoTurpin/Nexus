import { emit } from "@tauri-apps/api/event";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { IPC_EVENTS } from "../../src/constants/IPC_EVENTS";
import { ACTIVE_MELVYN, MAMAN, MELVYN } from "./support/fixtures";
import {
  answer,
  contractRejection,
  type Handler,
  mockBackend,
  reject,
} from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

function backend(overrides: Readonly<Record<string, Handler>> = {}): Record<string, Handler> {
  return {
    [IPC_COMMANDS.appVersion]: answer("0.1.0"),
    [IPC_COMMANDS.apiKeyStatus]: answer({ configured: true }),
    [IPC_COMMANDS.activeProfile]: answer(null),
    [IPC_COMMANDS.listProfiles]: answer([MELVYN, MAMAN]),
    [IPC_COMMANDS.emergencyShortcutStatus]: answer({
      registered: true,
      shortcut: "control+alt+Escape",
    }),
    ...overrides,
  };
}

describe("App", () => {
  it("should expose the product name as the main heading when rendered", () => {
    // Arrange
    mockBackend(backend());

    // Act
    render(<App />);

    // Assert
    expect(screen.getByRole("heading", { level: 1, name: "NEXUS" })).toBeTruthy();
  });

  it("should show the boot message when the backend has not answered yet", () => {
    // Arrange
    mockBackend(
      backend({ [IPC_COMMANDS.listProfiles]: () => new Promise<never>(() => undefined) }),
    );

    // Act
    render(<App />);

    // Assert
    expect(screen.getByText("Démarrage de NEXUS…")).toBeTruthy();
  });

  it("should display the application version when the backend answers", async () => {
    // Arrange
    mockBackend(backend());

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Version 0.1.0")).toBeTruthy();
  });

  it("should display a fallback version when the backend fails", async () => {
    // Arrange
    mockBackend(backend({ [IPC_COMMANDS.appVersion]: reject({ code: "INTERNAL" }) }));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Version indisponible")).toBeTruthy();
  });

  it("should show the profile choice when no profile is active", async () => {
    // Arrange
    mockBackend(backend());

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" })).toBeTruthy();
  });

  it("should ask for the API key when launched for the first time", async () => {
    // Arrange
    mockBackend(
      backend({
        [IPC_COMMANDS.apiKeyStatus]: answer({ configured: false }),
        [IPC_COMMANDS.listProfiles]: answer([]),
      }),
    );

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("heading", { name: "Clé d'API Anthropic" })).toBeTruthy();
  });

  it("should greet the active profile when a session is already open", async () => {
    // Arrange
    mockBackend(backend({ [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN) }));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Melvyn" })).toBeTruthy();
  });

  it("should explain the failure when booting fails", async () => {
    // Arrange
    mockBackend(backend({ [IPC_COMMANDS.listProfiles]: reject({ code: "STORAGE" }) }));

    // Act
    render(<App />);

    // Assert
    expect(
      await screen.findByText("NEXUS n'a pas pu démarrer : Erreur d'enregistrement des données."),
    ).toBeTruthy();
  });

  it("should boot again when retry is pressed after a failure", async () => {
    // Arrange
    let failures = 1;
    mockBackend(
      backend({
        [IPC_COMMANDS.listProfiles]: () => {
          return failures-- > 0 ? contractRejection({ code: "STORAGE" }) : [MELVYN];
        },
      }),
    );
    render(<App />);

    // Act
    fireEvent.click(await screen.findByRole("button", { name: "Réessayer" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" })).toBeTruthy();
  });

  it("should warn when another application holds the emergency shortcut", async () => {
    // Arrange
    mockBackend(
      backend({
        [IPC_COMMANDS.emergencyShortcutStatus]: answer({
          registered: false,
          shortcut: "control+alt+Escape",
        }),
      }),
    );

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/Ctrl\+Alt\+Échap est pris/)).toBeTruthy();
  });

  it("should confirm the emergency stop when the backend emits it", async () => {
    // Arrange
    mockBackend(backend());
    render(<App />);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });

    // Act
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Assert
    expect(screen.getByText("Arrêt d'urgence effectué.")).toBeTruthy();
  });

  it("should hide the emergency stop notice when it is dismissed", async () => {
    // Arrange
    mockBackend(backend());
    render(<App />);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Act
    fireEvent.click(screen.getByRole("button", { name: "Fermer" }));

    // Assert
    expect(screen.queryByText("Arrêt d'urgence effectué.")).toBeNull();
  });

  it("should close the emergency stop notice when Escape is pressed", async () => {
    // Arrange
    mockBackend(backend());
    render(<App />);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Act
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });

    // Assert
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("should focus the closing button when the emergency stop notice opens", async () => {
    // Arrange
    mockBackend(backend());
    render(<App />);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });

    // Act
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Fermer" }));
  });

  it("should show the notice again when a second stop follows a dismissal", async () => {
    // Arrange
    mockBackend(backend());
    render(<App />);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });
    await act(() => emit(IPC_EVENTS.emergencyStop));
    fireEvent.click(screen.getByRole("button", { name: "Fermer" }));

    // Act
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Assert
    expect(screen.getByRole("alert")).toBeTruthy();
  });

  it("should move the focus to the new screen when retry replaces the button", async () => {
    // Arrange
    let failures = 1;
    mockBackend(
      backend({
        [IPC_COMMANDS.listProfiles]: () =>
          failures-- > 0 ? contractRejection({ code: "STORAGE" }) : [MELVYN],
      }),
    );
    render(<App />);
    const retry = await screen.findByRole("button", { name: "Réessayer" });
    retry.focus();

    // Act
    fireEvent.click(retry);
    await screen.findByRole("heading", { name: "Qui utilise NEXUS ?" });

    // Assert
    expect(document.activeElement?.className).toBe("shell__content");
  });

  it("should warn when the interface cannot listen to emergency stops", async () => {
    // Arrange
    mockBackend(backend(), { events: false });

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(/ne reçoit pas les arrêts d'urgence/)).toBeTruthy();
  });
});
