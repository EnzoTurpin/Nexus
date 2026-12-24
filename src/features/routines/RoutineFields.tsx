import { useId } from "react";

import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { type DraftField, type RoutineDraft, TEXT_MAX_LENGTH } from "./routineDraft";
import { includesDay, toggleDay, WEEKDAYS } from "./schedule";

interface RoutineFieldsProps {
  readonly draft: RoutineDraft;
  readonly invalid: DraftField | null;
  readonly onEdit: (changes: Partial<RoutineDraft>) => void;
}

interface DaysFieldProps {
  readonly days: number;
  readonly invalid: boolean;
  readonly onChange: (days: number) => void;
}

function DaysField({ days, invalid, onChange }: DaysFieldProps) {
  const errorId = useId();
  return (
    <fieldset className="routine-days">
      <legend className="field__label">{t("routines.settings.days")}</legend>
      {WEEKDAYS.map((day) => (
        <label key={day} className="choice__label">
          <input
            type="checkbox"
            checked={includesDay(days, day)}
            aria-invalid={invalid || undefined}
            aria-describedby={invalid ? errorId : undefined}
            onChange={() => {
              onChange(toggleDay(days, day));
            }}
          />
          {t(`routines.day.${day}`)}
        </label>
      ))}
      {invalid ? (
        <p id={errorId} className="field__error" role="alert">
          {t("routines.settings.daysError")}
        </p>
      ) : null}
    </fieldset>
  );
}

/** Demande, jours, heure et plafond d'une nouvelle routine. */
export function RoutineFields({ draft, invalid, onEdit }: RoutineFieldsProps) {
  return (
    <>
      <TextField
        label={t("routines.settings.textLabel")}
        hint={t("routines.settings.textHint")}
        value={draft.text}
        maxLength={TEXT_MAX_LENGTH}
        onChange={(text) => {
          onEdit({ text });
        }}
        error={invalid === "text" ? t("routines.settings.textError") : null}
      />
      <DaysField
        days={draft.days}
        invalid={invalid === "days"}
        onChange={(days) => {
          onEdit({ days });
        }}
      />
      <TextField
        label={t("routines.settings.timeLabel")}
        type="time"
        value={draft.time}
        onChange={(time) => {
          onEdit({ time });
        }}
        error={invalid === "time" ? t("routines.settings.timeError") : null}
      />
      <TextField
        label={t("routines.settings.capLabel")}
        hint={t("routines.settings.capHint")}
        value={draft.cap}
        onChange={(cap) => {
          onEdit({ cap });
        }}
        error={invalid === "cap" ? t("routines.settings.capError") : null}
      />
    </>
  );
}
