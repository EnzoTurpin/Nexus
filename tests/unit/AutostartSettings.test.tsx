import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { AutostartSettings } from "../../src/features/settings/AutostartSettings";
import { useAutostart } from "../../src/features/settings/useAutostart";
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

const ENABLED = { available: true, enabled: true };
const DISABLED = { available: true, enabled: false };
const UNAVAILABLE = { available: false, enabled: false };
const NOT_INSTALLED = "Ce réglage n'existe que dans la version installée de NEXUS.";

/** Le réglage, avec l'état que tient l'écran des paramètres. */
function Autostart() {
  return <AutostartSettings autostart={useAutostart()} />;
}

function renderWith(handlers: Readonly<Record<string, Handler>>) {
  const calls = mockBackend(handlers);
  render(<Autostart />);
  return { calls, user: userEvent.setup() };
}

function box() {
  return screen.getByRole<HTMLInputElement>("checkbox", { name: "Lancer NEXUS avec Windows" });
}

async function readyBox() {
  await waitFor(() => {
    expect(box().disabled).toBe(false);
  });
  return box();
}

describe("AutostartSettings", () => {
  it("should check the box when Windows launches NEXUS", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.autostartStatus]: answer(ENABLED) });

    // Assert
    expect((await readyBox()).checked).toBe(true);
  });

  it("should ask the core to disable when the box is unchecked", async () => {
    // Arrange
    const { calls, user } = renderWith({
      [IPC_COMMANDS.autostartStatus]: answer(ENABLED),
      [IPC_COMMANDS.setAutostart]: answer(DISABLED),
    });

    // Act
    await user.click(await readyBox());

    // Assert
    expect(calls.at(-1)).toEqual({
      command: IPC_COMMANDS.setAutostart,
      args: { enabled: false },
    });
  });

  it("should show the state returned by Windows when changed", async () => {
    // Arrange
    const { user } = renderWith({
      [IPC_COMMANDS.autostartStatus]: answer(DISABLED),
      [IPC_COMMANDS.setAutostart]: answer(ENABLED),
    });

    // Act
    await user.click(await readyBox());

    // Assert
    await waitFor(() => {
      expect(box().checked).toBe(true);
    });
  });

  it("should keep the previous state when Windows refuses the change", async () => {
    // Arrange
    const { user } = renderWith({
      [IPC_COMMANDS.autostartStatus]: answer(DISABLED),
      [IPC_COMMANDS.setAutostart]: reject({ code: "AUTOSTART_UNAVAILABLE" }),
    });

    // Act
    await user.click(await readyBox());

    // Assert
    await screen.findByText(
      "Windows ne permet pas de lire ou de changer le démarrage automatique de NEXUS.",
    );
    expect(box().checked).toBe(false);
  });

  it("should say why when NEXUS is not installed", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.autostartStatus]: answer(UNAVAILABLE) });

    // Assert
    expect(await screen.findByText(NOT_INSTALLED)).toBeTruthy();
  });

  it("should disable the box when NEXUS is not installed", async () => {
    // Arrange
    renderWith({ [IPC_COMMANDS.autostartStatus]: answer(UNAVAILABLE) });

    // Act
    await screen.findByText(NOT_INSTALLED);

    // Assert
    expect(box().disabled).toBe(true);
  });

  it("should show the state read again when a change fails after being applied", async () => {
    // Arrange
    let applied = false;
    const { user } = renderWith({
      [IPC_COMMANDS.autostartStatus]: () => (applied ? ENABLED : DISABLED),
      [IPC_COMMANDS.setAutostart]: () => {
        applied = true;
        return contractRejection({ code: "AUTOSTART_UNAVAILABLE" });
      },
    });

    // Act
    await user.click(await readyBox());

    // Assert
    await waitFor(() => {
      expect(box().checked).toBe(true);
    });
  });

  it("should show the error when the state cannot be read", async () => {
    // Act
    renderWith({ [IPC_COMMANDS.autostartStatus]: reject({ code: "AUTOSTART_UNAVAILABLE" }) });

    // Assert
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});
