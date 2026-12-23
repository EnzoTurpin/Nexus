import { IPC_ERROR_CODES, VOICE_STOP_REASONS, WAKE_STATES } from "../../constants/IPC_VALUES";
import type { SpeechStatus, VoiceEvent, VoiceStatus, WakeStatus } from "../../types/Ipc.types";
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

function isSpeechStatus(value: unknown): value is SpeechStatus {
  return hasFields(value, { enabled: isBoolean, voice: isCount, installed: isBoolean });
}

function isWakeStatus(value: unknown): value is WakeStatus {
  return hasFields(value, { enabled: isBoolean, installed: isBoolean });
}

export function isVoiceStatus(value: unknown): value is VoiceStatus {
  return hasFields(value, {
    enabled: isBoolean,
    installed: isBoolean,
    shortcut: isBoolean,
    speech: isSpeechStatus,
    wake: isWakeStatus,
    totalBytes: isCount,
    missingBytes: isCount,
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
    speaking: { active: isBoolean },
    waking: { state: isOneOf(WAKE_STATES) },
    speechFailed: { code: isOneOf(IPC_ERROR_CODES) },
  };

function isEventKind(kind: unknown): kind is VoiceEvent["kind"] {
  return isString(kind) && Object.hasOwn(EVENT_FIELDS, kind);
}

export function isVoiceEvent(value: unknown): value is VoiceEvent {
  if (!isRecord(value) || !isEventKind(value.kind)) return false;
  return hasFields(value, EVENT_FIELDS[value.kind]);
}
