import type { Channel } from "@tauri-apps/api/core";
import { act } from "@testing-library/react";

import { IPC_COMMANDS } from "../../../src/constants/IPC_COMMANDS";
import { VOICE_READY } from "./fixtures";
import { answer, type Handler } from "./mockBackend";
import { emitOn } from "./turnStream";

/** Voix prête, dont le test émet les étapes. */
export function voiceBackend(overrides: Readonly<Record<string, Handler>> = {}) {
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
