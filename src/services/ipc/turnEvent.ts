import {
  CAPABILITIES,
  CLOSED_REASONS,
  CONFIRMATION_ACTIONS,
  RESTART_REASONS,
  RISK_LEVELS,
  STEP_STATUSES,
  WINDOW_GESTURES,
} from "../../constants/IPC_VALUES";
import type { PlanStep, TurnEvent } from "../../types/Ipc.types";
import {
  type Guard,
  hasFields,
  isArrayOf,
  isCount,
  isOneOf,
  isOptional,
  isRecord,
  isString,
} from "./guards";

// Garde des événements d'un tour (`crates/nexus-session/src/ipc/events.rs`) : un champ par
// variante, choisie d'après `kind`.

function isPlanStep(value: unknown): value is PlanStep {
  return hasFields(value, { text: isString, status: isOneOf(STEP_STATUSES) });
}

const EVENT_FIELDS: Readonly<Record<TurnEvent["kind"], Readonly<Record<string, Guard<unknown>>>>> =
  {
    messageStored: {},
    textDelta: { text: isString },
    budgetAlert: {},
    toolCall: { tool: isString },
    confirmationRequested: {
      id: isCount,
      tool: isString,
      capability: isOneOf(CAPABILITIES),
      risk: isOneOf(RISK_LEVELS),
      action: isOneOf(CONFIRMATION_ACTIONS),
      detail: isString,
      place: isOptional(isString),
      replaced: isOptional(isString),
      expiresInSeconds: isCount,
    },
    confirmationClosed: { id: isCount, reason: isOneOf(CLOSED_REASONS) },
    acting: { application: isString, gesture: isOneOf(WINDOW_GESTURES) },
    plan: { steps: isArrayOf(isPlanStep) },
    compacting: {},
    conversationRestarted: { reason: isOneOf(RESTART_REASONS) },
  };

function isEventKind(kind: unknown): kind is TurnEvent["kind"] {
  return isString(kind) && Object.hasOwn(EVENT_FIELDS, kind);
}

export function isTurnEvent(value: unknown): value is TurnEvent {
  if (!isRecord(value) || !isEventKind(value.kind)) return false;
  return hasFields(value, EVENT_FIELDS[value.kind]);
}
