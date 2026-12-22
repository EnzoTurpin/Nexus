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

const CALC = {
  id: "calc",
  name: "Calculatrice",
  allowed: false,
  available: true,
  program: null,
  hasArguments: false,
};
const SPOTIFY = { ...CALC, id: "spotify", name: "Spotify", allowed: true };
const EDITOR = { ...CALC, id: "editor", name: "Éditeur" };
const APPS = [CALC, EDITOR, SPOTIFY];

const SAVE = "Enregistrer les applications";
const PIN_LABEL = "Ton code PIN, pour changer les applications";

function appNames(): (string | null)[] {
  const list = screen.getByRole("group", { name: /Applications cochées/ });
  return Array.from(list.querySelectorAll("label"), (label) => label.textContent);
}

describe("AllowedApps", () => {
  it("should list allowed applications first when settings open", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer(APPS) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    await screen.findByLabelText("Spotify");
    expect(appNames()).toEqual(["Spotify", "Calculatrice", "Éditeur"]);
  });

  it("should ignore accents and case when searching", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer(APPS) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.type(await screen.findByLabelText("Chercher une application"), "EDIT");

    // Assert
    expect(appNames()).toEqual(["Éditeur"]);
  });

  it("should send every checked application when saved", async () => {
    // Arrange
    const { calls, user } = openSettings({
      [IPC_COMMANDS.applications]: answer(APPS),
      [IPC_COMMANDS.setAllowedApplications]: answer(APPS),
    });
    render(<App />);
    await showSettings(user);
    await user.click(await screen.findByLabelText("Calculatrice"));

    // Act
    await user.click(screen.getByRole("button", { name: SAVE }));

    // Assert
    expect(await screen.findByText("Applications enregistrées.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setAllowedApplications)).toEqual([
      { pin: null, ids: ["spotify", "calc"] },
    ]);
  });

  it("should keep hidden choices when saving during a search", async () => {
    // Arrange
    const { calls, user } = openSettings({
      [IPC_COMMANDS.applications]: answer(APPS),
      [IPC_COMMANDS.setAllowedApplications]: answer(APPS),
    });
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText("Chercher une application"), "calc");

    // Act
    await user.click(screen.getByRole("button", { name: SAVE }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.setAllowedApplications)).toEqual([
      { pin: null, ids: ["spotify"] },
    ]);
  });

  it("should ask for the PIN when the profile has one", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.applications]: answer(APPS),
    });
    render(<App />);
    await showSettings(user);
    const pin = await screen.findByLabelText(PIN_LABEL);

    // Act
    await user.click(screen.getByRole("button", { name: SAVE }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.setAllowedApplications)).toEqual([]);
    expect(document.activeElement).toBe(pin);
  });

  it("should empty the PIN and keep the choices when the PIN is refused", async () => {
    // Arrange
    const { user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.applications]: answer(APPS),
      [IPC_COMMANDS.setAllowedApplications]: reject({ code: "PIN_REJECTED" }),
    });
    render(<App />);
    await showSettings(user);
    await user.click(await screen.findByLabelText("Calculatrice"));
    const pin = screen.getByLabelText<HTMLInputElement>(PIN_LABEL);
    await user.type(pin, "0000");

    // Act
    await user.click(screen.getByRole("button", { name: SAVE }));

    // Assert
    await screen.findByRole("alert");
    expect(pin.value).toBe("");
    expect(screen.getByLabelText<HTMLInputElement>("Calculatrice").checked).toBe(true);
  });

  it("should show the next applications when asked for more", async () => {
    // Arrange
    const many = Array.from({ length: 60 }, (_, index) => ({
      ...CALC,
      id: `app-${String(index)}`,
      name: `Application ${String(index)}`,
    }));
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer(many) });
    render(<App />);
    await showSettings(user);
    const more = await screen.findByRole("button", { name: "Afficher plus (restantes : 10)" });

    // Act
    await user.click(more);

    // Assert
    expect(appNames()).toHaveLength(60);
    expect(document.activeElement).toBe(
      screen.getAllByRole("checkbox", { name: /^Application / })[50],
    );
  });

  it("should say an allowed application is missing when Windows no longer offers it", async () => {
    // Arrange
    const gone = { ...SPOTIFY, available: false };
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer([gone]) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByLabelText("Spotify (plus proposée sur ce PC)")).toBeTruthy();
  });

  it("should read the list again when retried after a failure", async () => {
    // Arrange
    const replies = [reject({ code: "APPLICATIONS_UNAVAILABLE" }), answer(APPS)];
    const { user } = openSettings({
      [IPC_COMMANDS.applications]: (args) => replies.shift()?.(args),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Relire les applications" }));

    // Assert
    expect(await screen.findByLabelText("Spotify")).toBeTruthy();
  });

  it("should save nothing when Enter is pressed in the search", async () => {
    // Arrange
    const { calls, user } = openSettings({ [IPC_COMMANDS.applications]: answer(APPS) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.type(await screen.findByLabelText("Chercher une application"), "calc{Enter}");

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.setAllowedApplications)).toEqual([]);
  });

  it("should announce how many applications match when searching", async () => {
    // Arrange
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer(APPS) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.type(await screen.findByLabelText("Chercher une application"), "zzz");

    // Assert
    expect(screen.getByText("Applications trouvées : 0").getAttribute("role")).toBe("status");
  });

  it("should show the opened program when it is a shortcut", async () => {
    // Arrange
    const shortcut = { ...CALC, name: "Jeu", program: "chrome.exe", hasArguments: true };
    const { user } = openSettings({ [IPC_COMMANDS.applications]: answer([shortcut]) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(
      await screen.findByLabelText("Jeu (chrome.exe, avec les options du raccourci)"),
    ).toBeTruthy();
  });

  it("should offer to read the list again when an application is no longer known", async () => {
    // Arrange
    const { calls, user } = openSettings({
      [IPC_COMMANDS.applications]: answer(APPS),
      [IPC_COMMANDS.setAllowedApplications]: reject({ code: "UNKNOWN_APPLICATION" }),
    });
    render(<App />);
    await showSettings(user);
    await user.click(await screen.findByRole("button", { name: SAVE }));

    // Act
    await user.click(await screen.findByRole("button", { name: "Relire les applications" }));

    // Assert
    await screen.findByLabelText("Spotify");
    expect(argsOf(calls, IPC_COMMANDS.applications)).toHaveLength(2);
  });

  it("should send nothing when more than 100 applications are checked", async () => {
    // Arrange
    const many = Array.from({ length: 101 }, (_, index) => ({
      ...SPOTIFY,
      id: `app-${String(index)}`,
    }));
    const { calls, user } = openSettings({ [IPC_COMMANDS.applications]: answer(many) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: SAVE }));

    // Assert
    expect(screen.getByText("Tu peux autoriser 100 applications au plus.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setAllowedApplications)).toEqual([]);
  });
});
