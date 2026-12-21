import type { Channel } from "@tauri-apps/api/core";

import type { Handler } from "./mockBackend";

interface TauriInternals {
  runCallback: (id: number, data: unknown) => void;
}

/** Fait émettre `messages` par le canal du tour en cours, à partir du rang `from`. */
export function emitOn(channel: Channel, messages: readonly unknown[], from = 0): void {
  const internals = (window as unknown as { __TAURI_INTERNALS__: TauriInternals })
    .__TAURI_INTERNALS__;
  messages.forEach((message, offset) => {
    internals.runCallback(channel.id, { index: from + offset, message });
  });
}

/** Fait émettre `messages` par le canal du tour, dans l'ordre, puis rend `outcome`. */
export function streaming(messages: readonly unknown[], outcome: string): Handler {
  return (args) => {
    emitOn((args as { onEvent: Channel }).onEvent, messages);
    return outcome;
  };
}

/** Tour qui reste ouvert : le test émet ses événements et le termine quand il veut. */
export function heldTurn(): {
  readonly handler: Handler;
  readonly emit: (messages: readonly unknown[]) => void;
  readonly finish: (outcome: string) => void;
  readonly fail: (error: unknown) => void;
} {
  let channel: Channel | null = null;
  let sent = 0;
  let finish: (outcome: string) => void = () => undefined;
  let fail: (error: unknown) => void = () => undefined;
  return {
    handler: (args) => {
      channel = (args as { onEvent: Channel }).onEvent;
      return new Promise((resolve, reject) => {
        finish = resolve;
        fail = reject;
      });
    },
    emit: (messages) => {
      if (channel === null) throw new Error("aucun tour ouvert");
      emitOn(channel, messages, sent);
      sent += messages.length;
    },
    finish: (outcome) => {
      finish(outcome);
    },
    fail: (error) => {
      fail(error);
    },
  };
}
