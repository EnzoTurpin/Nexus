import type { RefObject } from "react";

import { PinField } from "../../components/PinField";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { AutonomyFieldset, CapabilitiesFieldset } from "./SettingsFields";
import type { Draft, DraftErrors } from "./settingsDraft";

interface SettingsFormFieldsProps {
  readonly draft: Draft;
  readonly errors: DraftErrors;
  readonly hasPin: boolean;
  readonly onChange: (patch: Partial<Draft>) => void;
  readonly nameInput: RefObject<HTMLInputElement | null>;
  readonly budgetInput: RefObject<HTMLInputElement | null>;
  readonly pinInput: RefObject<HTMLInputElement | null>;
}

/** Champs des réglages : nom, autonomie, capacités, budget, puis le PIN s'il est demandé. */
export function SettingsFormFields(props: SettingsFormFieldsProps) {
  const { draft, errors, hasPin, onChange } = props;
  return (
    <>
      <TextField
        label={t("profileSettings.form.nameLabel")}
        value={draft.displayName}
        onChange={(displayName) => {
          onChange({ displayName });
        }}
        error={errors.displayName}
        inputRef={props.nameInput}
      />
      <AutonomyFieldset
        value={draft.autonomy}
        onChange={(autonomy) => {
          onChange({ autonomy });
        }}
      />
      <CapabilitiesFieldset
        value={draft.capabilities}
        onChange={(capabilities) => {
          onChange({ capabilities });
        }}
      />
      <TextField
        label={t("profileSettings.budget.label")}
        value={draft.budget}
        onChange={(budget) => {
          onChange({ budget });
        }}
        hint={t("profileSettings.budget.hint")}
        error={errors.budget}
        inputRef={props.budgetInput}
      />
      {hasPin ? (
        <PinField
          label={t("profileSettings.form.pinLabel")}
          value={draft.pin}
          onChange={(pin) => {
            onChange({ pin });
          }}
          error={errors.pin}
          inputRef={props.pinInput}
        />
      ) : null}
    </>
  );
}
