import type { Channel } from "@tauri-apps/api/core";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { commandsSent, NEVER, openProfile, texts, typeMessage } from "./support/conversationScreen";
import { VOICE_OFF, VOICE_READY } from "./support/fixtures";
import { answer, type Handler, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings } from "./support/profileSettingsScreen";
import { emitOn } from "./support/turnStream";

beforeAll(() => {
  // jsdom ne capture pas le pointeur.
  HTMLElement.prototype.setPointerCapture = () => undefined;
});

afterEach(() => {
  cleanup();
  clearMocks();
});

/** Voix prête, dont le test émet les étapes. */
function voiceBackend(overrides: Readonly<Record<string, Handler>> = {}) {
  let channel: Channel | null = null;
  let sent = 0;
  const handlers = {
    [IPC_COMMANDS.voiceStatus]: answer(VOICE_READY),
    [IPC_COMMANDS.watchVoice]: ((args) => {
      channel = (args as { onEvent: Channel }).onEvent;
      return null;
    }) satisfies Handler,
    [IPC_COMMANDS.startListening]: answer(null),
    [IPC_COMMANDS.finishListening]: answer(null),
    [IPC_COMMANDS.cancelListening]: answer(null),
    [IPC_COMMANDS.sendMessage]: answer("completed"),
    ...overrides,
  };
  const emit = (...events: readonly unknown[]) => {
    act(() => {
      if (channel === null) throw new Error("voix non suivie");
      emitOn(channel, events, sent);
      sent += events.length;
    });
  };
  return { handlers, emit };
}

const talkButton = () => screen.findByRole("button", { name: "Parler" });

describe("VoiceControls", () => {
  it("should hide the button when voice is off", async () => {
    // Arrange
    openProfile();

    // Act
    render(<App />);

    // Assert
    await screen.findByText("Aucun message pour l'instant.");
    expect(screen.queryByRole("button", { name: "Parler" })).toBeNull();
  });

  it("should open then close the microphone when the button is held", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    const button = await talkButton();

    // Act
    fireEvent.pointerDown(button, { button: 0, timeStamp: 0 });
    emit({ kind: "opening" }, { kind: "listening" });
    const shown = screen.getByText("Micro ouvert : NEXUS t'écoute.");
    await new Promise((resolve) => setTimeout(resolve, 450));
    fireEvent.pointerUp(button);

    // Assert
    expect(shown.getAttribute("role")).toBe("status");
    expect(commandsSent(calls, IPC_COMMANDS.startListening)).toBe(1);
    expect(commandsSent(calls, IPC_COMMANDS.finishListening)).toBe(1);
  });

  it("should keep the microphone open until the next press when the button is tapped", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    const button = await talkButton();
    fireEvent.pointerDown(button, { button: 0 });
    fireEvent.pointerUp(button);
    emit({ kind: "opening" }, { kind: "listening" });
    const afterTap = commandsSent(calls, IPC_COMMANDS.finishListening);

    // Act
    fireEvent.pointerDown(button, { button: 0 });
    fireEvent.pointerUp(button);

    // Assert
    expect(afterTap).toBe(0);
    expect(commandsSent(calls, IPC_COMMANDS.finishListening)).toBe(1);
  });

  it("should open the microphone when space is pressed on the button", async () => {
    // Arrange
    const { handlers } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    const button = await talkButton();

    // Act
    fireEvent.keyDown(button, { key: " " });
    fireEvent.keyDown(button, { key: " ", repeat: true });

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.startListening)).toBe(1);
  });

  it("should send the heard text when NEXUS is free", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    await talkButton();

    // Act
    emit({ kind: "heard", text: "Quelle heure est-il ?", cutShort: false });

    // Assert
    expect(await screen.findByText("Quelle heure est-il ?")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.sendMessage)).toMatchObject([
      { text: "Quelle heure est-il ?", dictated: true },
    ]);
  });

  it("should keep the heard text in the field when NEXUS is answering", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend({ [IPC_COMMANDS.sendMessage]: NEVER });
    const calls = openProfile(handlers);
    render(<App />);
    const { user, input } = await typeMessage("Bonjour");
    await user.click(screen.getByRole("button", { name: "Envoyer" }));

    // Act
    emit({ kind: "heard", text: "Et demain ?", cutShort: false });

    // Assert
    expect((input as HTMLTextAreaElement).value).toBe("Et demain ?");
    expect(texts()[0]).toBe("Bonjour");
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(1);
  });

  it("should show the open microphone when voice did not seem ready", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend({ [IPC_COMMANDS.voiceStatus]: answer(VOICE_OFF) });
    openProfile(handlers);
    render(<App />);
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    emit({ kind: "opening" }, { kind: "listening" });

    // Assert
    expect(screen.getByText("Micro ouvert : NEXUS t'écoute.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Annuler" })).toBeTruthy();
  });

  it("should close the microphone after it opens when released before it starts", async () => {
    // Arrange
    let opened: (value: null) => void = () => undefined;
    const { handlers } = voiceBackend({
      [IPC_COMMANDS.startListening]: () =>
        new Promise((resolve) => {
          opened = resolve;
        }),
    });
    const calls = openProfile(handlers);
    render(<App />);
    const button = await talkButton();
    fireEvent.pointerDown(button, { button: 0 });
    fireEvent.blur(button);
    const early = commandsSent(calls, IPC_COMMANDS.finishListening);

    // Act
    opened(null);

    // Assert
    await waitFor(() => {
      expect(commandsSent(calls, IPC_COMMANDS.finishListening)).toBe(1);
    });
    expect(early).toBe(0);
  });

  it("should open the microphone when the button is clicked without a pointer", async () => {
    // Arrange
    const { handlers } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);

    // Act
    fireEvent.click(await talkButton(), { detail: 0 });

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.startListening)).toBe(1);
  });

  it("should keep the heard text in the field when the time limit cut it short", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    await talkButton();

    // Act
    emit({ kind: "heard", text: "Bruit de fond", cutShort: true });

    // Assert
    expect(screen.getByDisplayValue("Bruit de fond")).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.sendMessage)).toBe(0);
  });

  it("should add the heard text to the draft when sending fails", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend({
      [IPC_COMMANDS.sendMessage]: reject({ code: "INTERNAL" }),
    });
    openProfile(handlers);
    render(<App />);
    const { input } = await typeMessage("Brouillon");

    // Act
    emit({ kind: "heard", text: "Bonjour", cutShort: false });

    // Assert
    await waitFor(() => {
      expect((input as HTMLTextAreaElement).value).toBe("Brouillon Bonjour");
    });
  });

  it("should say nothing was heard when nobody spoke", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();

    // Act
    emit({ kind: "stopped", reason: "nothingHeard" });

    // Assert
    expect(screen.getByText("NEXUS n'a rien entendu.")).toBeTruthy();
  });

  it("should explain the refusal when Windows denies the microphone", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();

    // Act
    emit({ kind: "failed", code: "MICROPHONE_DENIED" });

    // Assert
    expect(screen.getByRole("alert").textContent).toContain("Windows refuse le micro");
  });

  it("should report an error when an event is malformed", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();
    emit({ kind: "listening" });

    // Act
    emit({ kind: "inconnu" });

    // Assert
    expect(screen.getByRole("alert").textContent).toBe("Erreur interne de NEXUS.");
    expect(screen.queryByText("Micro ouvert : NEXUS t'écoute.")).toBeNull();
  });

  it("should forget the sound when cancelled", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const calls = openProfile(handlers);
    render(<App />);
    await talkButton();
    emit({ kind: "listening" });

    // Act
    fireEvent.click(screen.getByRole("button", { name: "Annuler" }));

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.cancelListening)).toBe(1);
  });

  it("should show the refusal when the microphone cannot start", async () => {
    // Arrange
    const { handlers } = voiceBackend({
      [IPC_COMMANDS.startListening]: reject({ code: "NO_ACTIVE_PROFILE" }),
    });
    openProfile(handlers);
    render(<App />);

    // Act
    fireEvent.pointerDown(await talkButton(), { button: 0 });

    // Assert
    expect((await screen.findByRole("alert")).textContent).toBe("Choisis d'abord un profil.");
  });

  it("should silence NEXUS when asked while it speaks", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend({ [IPC_COMMANDS.stopSpeaking]: answer(null) });
    const calls = openProfile(handlers);
    render(<App />);
    await talkButton();
    emit({ kind: "speaking", active: true });
    const shown = screen.getByText("NEXUS te répond à voix haute.");

    // Act
    fireEvent.click(screen.getByRole("button", { name: "Silence" }));
    emit({ kind: "speaking", active: false });

    // Assert
    expect(shown).toBeTruthy();
    expect(commandsSent(calls, IPC_COMMANDS.stopSpeaking)).toBe(1);
    expect(screen.queryByRole("button", { name: "Silence" })).toBeNull();
  });

  it("should move the core when NEXUS speaks", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    const { container } = render(<App />);
    await talkButton();

    // Act
    emit({ kind: "speaking", active: true });

    // Assert
    expect(container.querySelector(".core--speaking")).not.toBeNull();
  });

  it("should move the focus to the talk button when reading ends by itself", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    const talk = await talkButton();
    emit({ kind: "speaking", active: true });
    screen.getByRole("button", { name: "Silence" }).focus();

    // Act
    emit({ kind: "speaking", active: false });

    // Assert
    expect(document.activeElement).toBe(talk);
  });

  it("should forget the reading failure when the next answer is read", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();
    emit({ kind: "speechFailed", code: "READING_FAILED" });

    // Act
    emit({ kind: "speaking", active: true });

    // Assert
    expect(screen.getByText("NEXUS te répond à voix haute.")).toBeTruthy();
    expect(screen.queryByText(/pas réussi à lire/)).toBeNull();
  });

  it("should show the failure in the settings when a voice cannot be tried", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const { user } = openSettings(handlers);
    render(<App />);
    await showSettings(user);
    const voice = await screen.findByRole("group", { name: "Réponses à voix haute" });

    // Act
    emit({ kind: "speechFailed", code: "LOUDSPEAKER_UNAVAILABLE" });

    // Assert
    expect(voice.textContent).toContain("haut-parleur");
  });

  it("should keep showing the open microphone when NEXUS stops speaking", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();
    emit({ kind: "speaking", active: true }, { kind: "opening" });

    // Act
    emit({ kind: "speaking", active: false }, { kind: "listening" });

    // Assert
    expect(screen.getByText("Micro ouvert : NEXUS t'écoute.")).toBeTruthy();
  });

  it("should explain the failure when no loudspeaker works", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    openProfile(handlers);
    render(<App />);
    await talkButton();

    // Act
    emit({ kind: "speechFailed", code: "LOUDSPEAKER_UNAVAILABLE" });

    // Assert
    expect(screen.getByRole("alert").textContent).toContain("haut-parleur");
  });

  it("should stay in the settings when a voice is tried", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const { user } = openSettings(handlers);
    render(<App />);
    await showSettings(user);

    // Act
    emit({ kind: "speaking", active: true });

    // Assert
    expect(await screen.findByRole("button", { name: "Écouter" })).toBeTruthy();
  });

  it("should come back to the conversation when the shortcut opens the microphone", async () => {
    // Arrange
    const { handlers, emit } = voiceBackend();
    const { user } = openSettings(handlers);
    render(<App />);
    await showSettings(user);

    // Act
    emit({ kind: "opening" }, { kind: "listening" });

    // Assert
    expect(await screen.findByRole("button", { name: "Réglages" })).toBeTruthy();
    expect(screen.getByText("Micro ouvert : NEXUS t'écoute.")).toBeTruthy();
  });
});
