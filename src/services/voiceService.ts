import { Channel } from "@tauri-apps/api/core";

import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { VoiceEvent, VoiceStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isNull } from "./ipc/guards";
import { isVoiceEvent, isVoiceStatus } from "./ipc/voice";

export function fetchVoiceStatus(): Promise<VoiceStatus> {
  return call(IPC_COMMANDS.voiceStatus, isVoiceStatus);
}

/** Active ou coupe la voix du profil ouvert. */
export async function setVoiceEnabled(enabled: boolean, pin: string | null): Promise<void> {
  await call(IPC_COMMANDS.setVoiceEnabled, isNull, { pin, enabled });
}

/** Télécharge les fichiers de la voix ; se termine avec le téléchargement. */
export async function installVoice(): Promise<void> {
  await call(IPC_COMMANDS.installVoice, isNull);
}

export async function cancelVoiceInstallation(): Promise<void> {
  await call(IPC_COMMANDS.cancelVoiceInstallation, isNull);
}

/** Choisit la voix du profil ouvert, et si NEXUS lit ses réponses. */
export async function setSpeech(enabled: boolean, voice: number): Promise<void> {
  await call(IPC_COMMANDS.setSpeech, isNull, { enabled, voice });
}

/** Fait entendre une voix. */
export async function previewVoice(voice: number): Promise<void> {
  await call(IPC_COMMANDS.previewVoice, isNull, { voice });
}

/** Fait taire NEXUS. */
export async function stopSpeaking(): Promise<void> {
  await call(IPC_COMMANDS.stopSpeaking, isNull);
}

/** Suit chaque écoute, commencée par le bouton ou par le raccourci, et chaque lecture. */
export async function watchVoice(onEvent: (event: VoiceEvent) => void): Promise<void> {
  const channel = new Channel<unknown>((message) => {
    // Une étape illisible vaut un échec : le témoin du micro ne doit pas rester sur un état faux.
    onEvent(isVoiceEvent(message) ? message : { kind: "failed", code: "INTERNAL" });
  });
  await call(IPC_COMMANDS.watchVoice, isNull, { onEvent: channel });
}

/** Active ou coupe l'appel « Nexus », qui laisse le micro ouvert. */
export async function setWakeEnabled(enabled: boolean, pin: string | null): Promise<void> {
  await call(IPC_COMMANDS.setWakeEnabled, isNull, { pin, enabled });
}

/** Ferme le micro de l'appel « Nexus » jusqu'à ce qu'on le rouvre, ou le rouvre. */
export async function pauseWaking(paused: boolean): Promise<void> {
  await call(IPC_COMMANDS.pauseWaking, isNull, { paused });
}

export async function startListening(): Promise<void> {
  await call(IPC_COMMANDS.startListening, isNull);
}

export async function finishListening(): Promise<void> {
  await call(IPC_COMMANDS.finishListening, isNull);
}

export async function cancelListening(): Promise<void> {
  await call(IPC_COMMANDS.cancelListening, isNull);
}
