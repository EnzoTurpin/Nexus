import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { t } from "../../i18n/translate";
import { fetchRoutines } from "../../services/routineService";
import type { Routine } from "../../types/Ipc.types";
import { LoadedSection } from "../profileSettings/LoadedSection";
import { SETTINGS_SECTIONS } from "../profileSettings/settingsSections";
import { RoutineFields } from "./RoutineFields";
import { RoutineList } from "./RoutineList";
import { useRoutinesForm } from "./useRoutinesForm";
import "./routines.css";

interface RoutinesFormProps {
  readonly initial: readonly Routine[];
  readonly hasPin: boolean;
  readonly labelledBy: string;
}

function RoutinesForm({ initial, hasPin, labelledBy }: RoutinesFormProps) {
  const { routines, draft, edit, invalid, change, form, addButton, pin, action, submit } =
    useRoutinesForm(initial, hasPin);
  return (
    <form
      ref={form}
      className="pin-settings__fields"
      onSubmit={submit}
      noValidate
      aria-labelledby={labelledBy}
    >
      <RoutineList
        routines={routines}
        pending={action.pending}
        onSetActive={(id, active) => {
          action.run({ kind: "changed", id, active });
        }}
        onDelete={(id) => {
          action.run({ kind: "deleted", id });
        }}
      />
      <RoutineFields draft={draft} invalid={invalid} onEdit={edit} />
      {hasPin ? (
        <PinField
          label={t("routines.settings.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      <FormError error={action.error} />
      <p className="profile-settings__saved" role="status">
        {change === null ? "" : t(`routines.settings.${change}`)}
      </p>
      <div className="form-actions">
        <button ref={addButton} type="submit" className="button" aria-disabled={action.pending}>
          {t(action.pending ? "routines.settings.pending" : "routines.settings.add")}
        </button>
      </div>
    </form>
  );
}

/** Section des demandes que NEXUS fait à heure fixe pour ce profil (ADR-0025). */
export function RoutineSettings({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.routines}
      title={t("routines.settings.title")}
      note={t("routines.settings.note")}
      loading={t("routines.settings.loading")}
      retry={t("routines.settings.retry")}
      load={fetchRoutines}
    >
      {(routines, titleId) => (
        <RoutinesForm initial={routines} hasPin={hasPin} labelledBy={titleId} />
      )}
    </LoadedSection>
  );
}
