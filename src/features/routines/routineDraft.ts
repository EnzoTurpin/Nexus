import type { RoutineInput } from "../../types/Ipc.types";
import { parseBudget } from "../profileSettings/budgetFormat";
import { EVERY_DAY, parseTime } from "./schedule";

/** Limites du cœur (`crates/nexus-session/src/ipc/routines.rs`). */
export const TEXT_MAX_LENGTH = 500;
const MIN_CAP_MICROS = 50_000;
const MAX_CAP_MICROS = 1_000_000;

/** Routine en cours de saisie. */
export interface RoutineDraft {
  readonly text: string;
  readonly days: number;
  readonly time: string;
  readonly cap: string;
}

export type DraftField = keyof RoutineDraft;

export const EMPTY_DRAFT: RoutineDraft = { text: "", days: EVERY_DAY, time: "08:00", cap: "0,15" };

export type CheckedDraft =
  | { readonly valid: true; readonly routine: RoutineInput }
  | { readonly valid: false; readonly field: DraftField };

/** Routine à envoyer, ou le premier champ à corriger. */
export function validateDraft({ text, days, time, cap }: RoutineDraft): CheckedDraft {
  if (text.trim() === "") return { valid: false, field: "text" };
  if (days === 0) return { valid: false, field: "days" };
  const minute = parseTime(time);
  if (minute === null) return { valid: false, field: "time" };
  const budget = parseBudget(cap);
  const capMicros = budget.valid ? budget.micros : null;
  if (capMicros === null || capMicros < MIN_CAP_MICROS || capMicros > MAX_CAP_MICROS) {
    return { valid: false, field: "cap" };
  }
  return { valid: true, routine: { text: text.trim(), days, minute, capMicros } };
}
