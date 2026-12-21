import { PinField } from "../../components/PinField";
import { t } from "../../i18n/translate";
import type { PinDraft, PinDraftErrors } from "./pinDraft";

interface ChangePinFieldsProps {
  readonly hasPin: boolean;
  readonly draft: PinDraft;
  readonly errors: PinDraftErrors;
  readonly onChange: (field: keyof PinDraft, value: string) => void;
}

/** PIN actuel s'il y en a un, puis le nouveau saisi deux fois. */
export function ChangePinFields({ hasPin, draft, errors, onChange }: ChangePinFieldsProps) {
  return (
    <>
      {hasPin ? (
        <PinField
          label={t("pinSettings.change.currentLabel")}
          value={draft.current}
          onChange={(value) => {
            onChange("current", value);
          }}
          error={errors.current}
        />
      ) : null}
      <PinField
        label={t("pinSettings.change.newLabel")}
        value={draft.next}
        onChange={(value) => {
          onChange("next", value);
        }}
        hint={t("pinSettings.change.newHint")}
        error={errors.next}
      />
      <PinField
        label={t("pinSettings.change.confirmLabel")}
        value={draft.confirmation}
        onChange={(value) => {
          onChange("confirmation", value);
        }}
        error={errors.confirmation}
      />
    </>
  );
}
