import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import type { VoiceStatus } from "../../src/types/Ipc.types";
import { commandsSent, NEVER } from "./support/conversationScreen";
import { VOICE_OFF, VOICE_READY } from "./support/fixtures";
import { answer, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
});

const ENABLE = /^Activer la voix et télécharger 672 Mo$/;

/** Cœur simulé dont l'état de la voix change avec les commandes. */
function voiceState(initial: VoiceStatus, afterInstall: Partial<VoiceStatus>) {
  let status = initial;
  return {
    [IPC_COMMANDS.voiceStatus]: () => status,
    [IPC_COMMANDS.setVoiceEnabled]: (args: unknown) => {
      status = { ...status, enabled: (args as { enabled: boolean }).enabled };
      return null;
    },
    [IPC_COMMANDS.installVoice]: () => {
      status = { ...status, ...afterInstall };
      return null;
    },
  };
}

describe("VoiceSettings", () => {
  it("should download the files when voice is enabled for the first time", async () => {
    // Arrange
    const { calls, user } = openSettings(
      voiceState(VOICE_OFF, { installed: true, shortcut: true }),
    );
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(await screen.findByText("La voix est prête.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setVoiceEnabled)).toEqual([{ pin: null, enabled: true }]);
    expect(commandsSent(calls, IPC_COMMANDS.installVoice)).toBe(1);
  });

  it("should ask for the PIN when the profile has one", async () => {
    // Arrange
    const { calls, user } = openSettings(WITH_PIN);
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(document.activeElement).toBe(
      screen.getByLabelText("Ton code PIN, pour changer la voix"),
    );
    expect(commandsSent(calls, IPC_COMMANDS.setVoiceEnabled)).toBe(0);
  });

  it("should turn voice off without downloading when it is on", async () => {
    // Arrange
    const { calls, user } = openSettings(voiceState(VOICE_READY, {}));
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Couper la voix" }));

    // Assert
    expect(await screen.findByText("La voix est coupée pour ce profil.")).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.installVoice)).toBe(0);
  });

  it("should offer the download again when it failed", async () => {
    // Arrange
    const failed = { ...VOICE_OFF, enabled: true, failure: "VOICE_DOWNLOAD_FAILED" };
    const { user } = openSettings({ [IPC_COMMANDS.voiceStatus]: answer(failed) });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByRole("button", { name: "Télécharger 672 Mo" })).toBeTruthy();
    expect(screen.getByText(/Le téléchargement de la voix a échoué/)).toBeTruthy();
  });

  it("should stop the download when asked", async () => {
    // Arrange
    const running = { ...VOICE_OFF, enabled: true, receivedBytes: 100_000_000 };
    const { calls, user } = openSettings({
      [IPC_COMMANDS.voiceStatus]: answer(running),
      [IPC_COMMANDS.cancelVoiceInstallation]: answer(null),
    });
    render(<App />);
    await showSettings(user);
    const progress = await screen.findByRole("progressbar");

    // Act
    await user.click(screen.getByRole("button", { name: "Arrêter le téléchargement" }));

    // Assert
    expect(progress.getAttribute("value")).toBe("100000000");
    expect(screen.getByText("Téléchargement de la voix : 100 Mo sur 672 Mo.")).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.cancelVoiceInstallation)).toBe(1);
  });

  it("should follow the download when it runs", async () => {
    // Arrange
    let started = false;
    const missing = { ...VOICE_OFF, enabled: true };
    const { user } = openSettings({
      [IPC_COMMANDS.voiceStatus]: () => ({
        ...missing,
        receivedBytes: started ? 300_000_000 : null,
      }),
      [IPC_COMMANDS.installVoice]: (args) => {
        started = true;
        return NEVER(args);
      },
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: "Télécharger 672 Mo" }));

    // Assert
    const shown = await screen.findByText(/300 Mo sur 672 Mo/, {}, { timeout: 2500 });
    expect(shown).toBeTruthy();
  });

  it("should say the shortcut is taken when only the button works", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.voiceStatus]: answer({ ...VOICE_READY, shortcut: false }),
    });
    render(<App />);

    // Act
    await showSettings(user);

    // Assert
    expect(await screen.findByText(/Ctrl\+Alt\+N est déjà pris/)).toBeTruthy();
  });

  it("should show the refusal when the PIN is wrong", async () => {
    // Arrange
    const { user } = openSettings({
      ...WITH_PIN,
      [IPC_COMMANDS.setVoiceEnabled]: reject({ code: "PIN_REJECTED" }),
    });
    render(<App />);
    await showSettings(user);
    await user.type(await screen.findByLabelText("Ton code PIN, pour changer la voix"), "0000");

    // Act
    await user.click(screen.getByRole("button", { name: ENABLE }));

    // Assert
    expect(await screen.findByText("Code PIN incorrect.")).toBeTruthy();
  });
});
