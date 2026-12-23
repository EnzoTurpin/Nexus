import { Channel } from "@tauri-apps/api/core";

import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { HistoryEntry, TurnEvent, TurnOutcome } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf, isBoolean, isNull } from "./ipc/guards";
import { isTurnEvent } from "./ipc/turnEvent";
import { isHistoryEntry, isTurnOutcome } from "./ipc/validators";

export interface TurnListener {
  /** Événement du tour, dans l'ordre d'émission. */
  readonly onEvent: (event: TurnEvent) => void;
  /**
   * Événement écarté parce qu'il n'a pas la forme du contrat : la réponse affichée peut être
   * incomplète ou une demande de confirmation manquer. Sans contenu, pour ne rien journaliser.
   */
  readonly onInvalidEvent: () => void;
}

/**
 * Envoie un message et relaie les événements du tour jusqu'à son issue. NEXUS peut lire à voix haute
 * la réponse à un message `dictated`.
 */
export function sendMessage(
  text: string,
  dictated: boolean,
  listener: TurnListener,
): Promise<TurnOutcome> {
  const channel = new Channel<unknown>((message) => {
    if (isTurnEvent(message)) listener.onEvent(message);
    else listener.onInvalidEvent();
  });
  return call(IPC_COMMANDS.sendMessage, isTurnOutcome, { text, dictated, onEvent: channel });
}

/** Annule le tour en cours ; rend `false` s'il n'y en avait pas. */
export function cancelTurn(): Promise<boolean> {
  return call(IPC_COMMANDS.cancelTurn, isBoolean);
}

export async function answerConfirmation(id: number, approved: boolean): Promise<void> {
  await call(IPC_COMMANDS.answerConfirmation, isNull, { id, approved });
}

export async function newConversation(): Promise<void> {
  await call(IPC_COMMANDS.newConversation, isNull);
}

/** Les derniers messages de la conversation ouverte, du plus ancien au plus récent. */
export function fetchConversationHistory(): Promise<readonly HistoryEntry[]> {
  return call(IPC_COMMANDS.conversationHistory, isArrayOf(isHistoryEntry));
}
