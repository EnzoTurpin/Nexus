import { IPC_ERROR_CODES, VOICE_STOP_REASONS } from "../../constants/IPC_VALUES";
import type { VoiceEvent, VoiceStatus } from "../../types/Ipc.types";
import {
  type Guard,
  hasFields,
  isBoolean,
  isCount,
  isNullable,
  isOneOf,
  isRecord,
  isString,
} from "./guards";

// Gardes de la voix (`crates/nexus-session/src/ipc/voice.rs`).

export function isVoiceStatus(value: unknown): value is VoiceStatus {
  return hasFields(value, {
    enabled: isBoolean,
    installed: isBoolean,
    shortcut: isBoolean,
    totalBytes: isCount,
    receivedBytes: isNullable(isCount),
    failure: isNullable(isOneOf(IPC_ERROR_CODES)),
  });
}

const EVENT_FIELDS: Readonly<Record<VoiceEvent["kind"], Readonly<Record<string, Guard<unknown>>>>> =
  {
    opening: {},
    listening: {},
    writing: {},
    heard: { text: isString, cutShort: isBoolean },
    stopped: { reason: isOneOf(VOICE_STOP_REASONS) },
    failed: { code: isOneOf(IPC_ERROR_CODES) },
  };

function isEventKind(kind: unknown): kind is VoiceEvent["kind"] {
  return isString(kind) && Object.hasOwn(EVENT_FIELDS, kind);
}

export function isVoiceEvent(value: unknown): value is VoiceEvent {
  if (!isRecord(value) || !isEventKind(value.kind)) return false;
  return hasFields(value, EVENT_FIELDS[value.kind]);
}
