import { type SubmitEvent, useId, useState } from "react";

import { PinField } from "../../components/PinField";
import { useWipeWhenSetAside } from "../../hooks/useSettingsSetAside";
import { t } from "../../i18n/translate";
import { clearPin } from "../../services/profileService";
import { PinFormFooter } from "./PinFormFooter";
import type { ExclusiveRun } from "./pinDraft";
import { usePinForm } from "./usePinForm";

interface RemovePinFormProps {
  readonly busy: boolean;
  readonly exclusive: ExclusiveRun;
  readonly onRemoved: () => void;
}

/** Retire le PIN du profil ouvert, qui le redonne pour confirmer. */
export function RemovePinForm({ busy, exclusive, onRemoved }: RemovePinFormProps) {
  const [pin, setPinText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const titleId = useId();
  const { form, action, tried } = usePinForm(exclusive, clearPin, onRemoved);
  useWipeWhenSetAside(() => {
    setPinText("");
  });

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (busy) return;
    tried();
    setError(pin === "" ? t("pinSettings.form.pinError") : null);
    if (pin === "") return;
    setPinText("");
    action.run(pin);
  };

  return (
    <form
      ref={form}
      className="pin-settings__form"
      onSubmit={submit}
      noValidate
      aria-labelledby={titleId}
    >
      <h4 id={titleId} className="pin-settings__subheading">
        {t("pinSettings.remove.title")}
      </h4>
      <PinField
        label={t("pinSettings.remove.pinLabel")}
        value={pin}
        onChange={(value) => {
          setPinText(value);
          setError(null);
        }}
        hint={t("pinSettings.remove.hint")}
        error={error}
      />
      <PinFormFooter
        error={action.error}
        busy={busy}
        label={t(action.pending ? "pinSettings.remove.submitting" : "pinSettings.remove.submit")}
        quiet
      />
    </form>
  );
}
