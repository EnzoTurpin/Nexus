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

const LIST = "Un site par ligne, avec tous ses sous-domaines";
const PIN = "Ton code PIN, pour changer les sites interdits";
const SAVE = { name: "Enregistrer les sites" };

describe("RefusedSites", () => {
  it("should show the kept list when sites are saved", async () => {
    // Arrange
    const { calls, user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.refusedSites]: answer(["a.fr"]),
      [IPC_COMMANDS.setRefusedSites]: answer(["a.fr", "b.fr"]),
    });
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText(LIST), "\n\n https://www.b.fr/compte ");
    await user.type(screen.getByLabelText(PIN), "1234");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(await screen.findByText("Sites enregistrés.")).toBeTruthy();
    expect(screen.getByLabelText<HTMLTextAreaElement>(LIST).value).toBe("a.fr\nb.fr");
    expect(argsOf(calls, IPC_COMMANDS.setRefusedSites)).toEqual([
      { pin: "1234", sites: ["a.fr", "https://www.b.fr/compte"] },
    ]);
  });

  it("should send nothing when the PIN is missing", async () => {
    // Arrange
    const { calls, user } = openSettings(WITH_PIN);
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText(LIST), "a.fr");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    expect(document.activeElement).toBe(screen.getByLabelText(PIN));
    expect(argsOf(calls, IPC_COMMANDS.setRefusedSites)).toEqual([]);
  });

  it("should keep the text when a line is not a site", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.setRefusedSites]: reject({ code: "INVALID_SITE" }),
    });
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText(LIST), "ma banque");

    // Act
    await user.click(screen.getByRole("button", SAVE));

    // Assert
    const message = await screen.findByText(/n'est pas le nom d'un site/u);
    const list = screen.getByLabelText<HTMLTextAreaElement>(LIST);
    expect(list.value).toBe("ma banque");
    expect(list.getAttribute("aria-invalid")).toBe("true");
    expect(list.getAttribute("aria-describedby")).toBe(message.id);
  });
});
