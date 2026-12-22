import { useState } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import type { Application } from "../../types/Ipc.types";
import { AppChoices } from "./AppChoices";
import { searchApps } from "./appSearch";
import { useAllowedAppsForm } from "./useAllowedAppsForm";

interface AllowedAppsFormProps {
  readonly initial: readonly Application[];
  readonly hasPin: boolean;
  readonly labelledBy: string;
  /** Relit la liste de Windows ; les choix non enregistrés sont perdus. */
  readonly onReload: () => void;
}

type FormState = ReturnType<typeof useAllowedAppsForm>;

interface SaveAreaProps {
  readonly form: FormState;
  readonly hasPin: boolean;
  readonly onReload: () => void;
}

/** PIN, refus éventuel et bouton d'enregistrement. */
function SaveArea({ form, hasPin, onReload }: SaveAreaProps) {
  const { pin, tooMany } = form;
  const { pending, error } = form.action;
  return (
    <>
      {hasPin ? (
        <PinField
          label={t("profileSettings.apps.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      {tooMany ? (
        <p className="form-error" role="alert">
          {t("ipc.error.TOO_MANY_APPLICATIONS")}
        </p>
      ) : null}
      <FormError error={error} />
      {form.outdated ? (
        <button type="button" className="button button--quiet" onClick={onReload}>
          {t("profileSettings.apps.retry")}
        </button>
      ) : null}
      <p className="profile-settings__saved" role="status">
        {form.done ? t("profileSettings.apps.saved") : ""}
      </p>
      <div className="form-actions">
        <button type="submit" className="button" aria-disabled={pending || tooMany}>
          {t(pending ? "profileSettings.form.saving" : "profileSettings.apps.save")}
        </button>
      </div>
    </>
  );
}

/** Applications autorisées du profil ouvert ; son PIN est redemandé à chaque enregistrement. */
export function AllowedAppsForm({ initial, hasPin, labelledBy, onReload }: AllowedAppsFormProps) {
  const form = useAllowedAppsForm(initial, hasPin);
  const [query, setQuery] = useState("");
  const found = searchApps(form.apps, query);

  return (
    <div className="pin-settings__fields">
      {/* Hors du formulaire : Entrée dans la recherche ne doit rien enregistrer. */}
      <TextField label={t("profileSettings.apps.search")} value={query} onChange={setQuery} />
      <p className="profile-settings__note" role="status">
        {query.trim() === ""
          ? ""
          : t("profileSettings.apps.found", { count: String(found.length) })}
      </p>
      <form
        className="pin-settings__fields"
        onSubmit={form.submit}
        noValidate
        aria-labelledby={labelledBy}
      >
        <AppChoices key={query} apps={found} selected={form.selected} onToggle={form.toggle} />
        <SaveArea form={form} hasPin={hasPin} onReload={onReload} />
      </form>
    </div>
  );
}
