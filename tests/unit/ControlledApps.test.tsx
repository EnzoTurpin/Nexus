import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { answer } from "./support/mockBackend";
import { argsOf, openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
});

const NOTEPAD = {
  id: "notepad",
  name: "Bloc-notes",
  selected: false,
  available: true,
  program: null,
  hasArguments: false,
};

describe("ControlledApps", () => {
  it("should start with no application checked when nothing was chosen", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.controllableApplications]: answer([NOTEPAD]) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect((await screen.findByLabelText<HTMLInputElement>("Bloc-notes")).checked).toBe(false);
    expect(screen.getByText("Applications autorisées : 0")).toBeTruthy();
  });

  it("should save only this list when an application is allowed", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.controllableApplications]: answer([NOTEPAD]),
      [IPC_COMMANDS.setControlledApplications]: answer([{ ...NOTEPAD, selected: true }]),
    });
    render(<App />);
    await showSettings(user);
    await user.click(await screen.findByLabelText("Bloc-notes"));
    await user.type(
      screen.getByLabelText("Ton code PIN, pour changer les applications autorisées"),
      "1234",
    );

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer les autorisations" }));

    // Assert
    expect(await screen.findByText("Autorisations enregistrées.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setControlledApplications)).toEqual([
      { pin: "1234", ids: ["notepad"] },
    ]);
    expect(argsOf(calls, IPC_COMMANDS.setBlockedApplications)).toEqual([]);
  });
});
