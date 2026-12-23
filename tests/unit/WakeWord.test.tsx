import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import type { VoiceStatus } from "../../src/types/Ipc.types";
import { commandsSent, openProfile } from "./support/conversationScreen";
import { VOICE_READY } from "./support/fixtures";
import { answer, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";
import { voiceBackend } from "./support/voiceBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const WITNESS = "Micro ouvert : dis « Nexus ».";
const ENABLE = "Activer l'appel « Nexus »";

/** Conversation ouverte, voix prête. */
async function conversation() {
  const { handlers, emit } = voiceBackend({ [IPC_COMMANDS.pauseWaking]: answer(null) });
  const calls = openProfile(handlers);
  const view = render(<App />);
  await screen.findByRole("button", { name: "Parler" });
  return { calls, emit, view };
}

/** Réglages ouverts ; l'appel change avec les commandes. */
function wakeState(initial: VoiceStatus) {
  let status = initial;
  return {
    [IPC_COMMANDS.voiceStatus]: () => status,
    [IPC_COMMANDS.setWakeEnabled]: (args: unknown) => {
      const { enabled } = args as { enabled: boolean };
      status = { ...status, wake: { ...status.wake, enabled } };
      return null;
    },
    [IPC_COMMANDS.installVoice]: () => {
      status = { ...status, wake: { ...status.wake, installed: true } };
      return null;
    },
  };
}

describe("wake word", () => {
  it("should show the open microphone when NEXUS waits for its name", async () => {
    // Arrange
    const { emit } = await conversation();

    // Act
    emit({ kind: "waking", state: "listening" });

    // Assert
    expect(screen.getByText(WITNESS)).toBeTruthy();
  });

  it("should replace the hint of the button when NEXUS waits for its name", async () => {
    // Arrange
    const { emit } = await conversation();

    // Act
    emit({ kind: "waking", state: "listening" });

    // Assert
    expect(screen.queryByText(/^Maintiens le bouton/)).toBeNull();
  });

  it("should keep the witness when a listening ends with a notice", async () => {
    // Arrange
    const { emit } = await conversation();
    emit({ kind: "waking", state: "listening" });

    // Act
    emit({ kind: "stopped", reason: "nothingHeard" });

    // Assert
    expect(screen.getByText(WITNESS)).toBeTruthy();
  });

  it("should close the microphone when asked", async () => {
    // Arrange
    const { calls, emit } = await conversation();
    emit({ kind: "waking", state: "listening" });

    // Act
    await userEvent.setup().click(screen.getByRole("button", { name: "Fermer le micro" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.pauseWaking)).toEqual([{ paused: true }]);
  });

  it("should offer to open the microphone again when it is paused", async () => {
    // Arrange
    const { calls, emit } = await conversation();
    emit({ kind: "waking", state: "paused" });

    // Act
    await userEvent.setup().click(screen.getByRole("button", { name: "Rouvrir le micro" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.pauseWaking)).toEqual([{ paused: false }]);
  });

  it("should keep the focus on the controls when the microphone closes by itself", async () => {
    // Arrange
    const { emit } = await conversation();
    emit({ kind: "waking", state: "listening" });
    screen.getByRole("button", { name: "Fermer le micro" }).focus();

    // Act
    emit({ kind: "waking", state: "off" });

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Parler" }));
  });

  it("should still show the open microphone when settings are displayed", async () => {
    // Arrange
    const { emit } = await conversation();
    await userEvent.setup().click(screen.getByRole("button", { name: "Réglages" }));

    // Act
    emit({ kind: "waking", state: "listening" });

    // Assert
    expect(screen.getByText("Micro ouvert : NEXUS t'écoute.")).toBeTruthy();
  });

  it("should animate the core when the request is awaited", async () => {
    // Arrange
    const { emit, view } = await conversation();

    // Act
    emit({ kind: "waking", state: "attentive" });

    // Assert
    expect(view.container.querySelector(".core--listening")).not.toBeNull();
  });

  it("should send the request when it is heard", async () => {
    // Arrange
    const { calls, emit } = await conversation();

    // Act
    emit(
      { kind: "waking", state: "off" },
      { kind: "heard", text: "quelle heure est-il ?", cutShort: false },
    );

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.sendMessage)).toMatchObject([
      { text: "quelle heure est-il ?", dictated: true },
    ]);
  });
});

describe("WakeForm", () => {
  it("should enable the call when asked", async () => {
    // Arrange
    const { calls, user } = openSettings(wakeState(VOICE_READY));
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(await screen.findByText("L'appel « Nexus » est activé.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setWakeEnabled)).toEqual([{ pin: null, enabled: true }]);
    expect(commandsSent(calls, IPC_COMMANDS.installVoice)).toBe(0);
  });

  it("should download the detector when it is missing", async () => {
    // Arrange
    const missing = { ...VOICE_READY, wake: { enabled: false, installed: false } };
    const { calls, user } = openSettings(wakeState(missing));
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(await screen.findByText("L'appel « Nexus » est activé.")).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.installVoice)).toBe(1);
  });

  it("should ask for the PIN when the profile has one", async () => {
    // Arrange
    const { calls, user } = openSettings({ ...WITH_PIN, ...wakeState(VOICE_READY) });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.setWakeEnabled)).toBe(0);
    expect(document.activeElement).toBe(
      screen.getByLabelText("Ton code PIN, pour changer l'appel « Nexus »"),
    );
  });

  it("should show the error when the change is refused", async () => {
    // Arrange
    const { user } = openSettings({
      [IPC_COMMANDS.voiceStatus]: answer(VOICE_READY),
      [IPC_COMMANDS.setWakeEnabled]: reject({ code: "VOICE_DISABLED" }),
    });
    render(<App />);
    await showSettings(user);

    // Act
    await user.click(await screen.findByRole("button", { name: ENABLE }));

    // Assert
    expect(await screen.findByRole("alert")).toBeTruthy();
  });
});
