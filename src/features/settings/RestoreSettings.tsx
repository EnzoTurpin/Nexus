import { type SubmitEvent, useId } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { civilDay } from "../../i18n/civilDay";
import { t } from "../../i18n/translate";
import type { BackupCopy, ProfileSummary } from "../../types/Ipc.types";
import type { useRestore } from "./useRestore";

type Restore = ReturnType<typeof useRestore>;

interface RestoreSettingsProps {
  /** Tenue par l'écran, qui ne se quitte pas pendant la restauration. */
  readonly restore: Restore;
}

/** Retour d'un profil à l'une de ses sauvegardes, son PIN redemandé. */
export function RestoreSettings({ restore }: RestoreSettingsProps) {
  const { profile, copies, copy, action, restored, submit } = restore;
  const titleId = useId();
  return (
    <section className="settings__section" aria-labelledby={titleId}>
      <h3 id={titleId} className="settings__heading">
        {t("settings.restore.title")}
      </h3>
      <p className="settings__state">{t("settings.restore.hint")}</p>
      <form
        className="settings__form"
        noValidate
        onSubmit={(event: SubmitEvent<HTMLFormElement>) => {
          event.preventDefault();
          submit();
        }}
      >
        <ProfileChoice restore={restore} />
        {copies?.status === "ready" ? <CopyChoice restore={restore} copies={copies.value} /> : null}
        {profile === null || copy === null ? null : <Confirm restore={restore} profile={profile} />}
        <FormError error={copies?.status === "error" ? copies.error : action.error} />
      </form>
      <p className="settings__notice" role="status">
        {restored === null
          ? ""
          : t("settings.restore.done", { name: restored.name, day: civilDay(restored.day) })}
      </p>
    </section>
  );
}

function ProfileChoice({ restore }: RestoreSettingsProps) {
  const id = useId();
  return (
    <div className="field">
      <label className="field__label" htmlFor={id}>
        {t("settings.restore.profile")}
      </label>
      <select
        id={id}
        className="field__input"
        value={restore.profile?.id ?? ""}
        disabled={restore.action.pending}
        onChange={(event) => {
          restore.chooseProfile(event.target.value);
        }}
      >
        <option value="">{t("settings.restore.chooseProfile")}</option>
        {restore.profiles.map((profile) => (
          <option key={profile.id} value={profile.id}>
            {profile.displayName}
          </option>
        ))}
      </select>
    </div>
  );
}

interface CopyChoiceProps extends RestoreSettingsProps {
  readonly copies: readonly BackupCopy[];
}

function CopyChoice({ restore, copies }: CopyChoiceProps) {
  const id = useId();
  if (copies.length === 0) return <p>{t("settings.restore.none")}</p>;
  return (
    <div className="field">
      <label className="field__label" htmlFor={id}>
        {t("settings.restore.copy")}
      </label>
      <select
        id={id}
        className="field__input"
        value={restore.rank}
        disabled={restore.action.pending}
        onChange={(event) => {
          restore.setRank(Number(event.target.value));
        }}
      >
        {copies.map((copy, rank) => (
          <option key={`${copy.place}-${copy.installation ?? ""}-${copy.day}`} value={rank}>
            {t(originLabel(copy), { day: civilDay(copy.day) })}
          </option>
        ))}
      </select>
    </div>
  );
}

function originLabel({ place, installation }: BackupCopy) {
  if (place === "computer") return "settings.restore.computer";
  return installation === null ? "settings.restore.folder" : "settings.restore.otherInstallation";
}

interface ConfirmProps extends RestoreSettingsProps {
  readonly profile: ProfileSummary;
}

function Confirm({ restore, profile }: ConfirmProps) {
  const name = profile.displayName;
  return (
    <>
      {profile.hasPin ? (
        <PinField
          label={t("settings.restore.pin", { name })}
          value={restore.pin}
          onChange={restore.setPin}
        />
      ) : null}
      <div className="form-actions">
        <button type="submit" className="button" aria-disabled={restore.action.pending}>
          {restore.action.pending
            ? t("settings.restore.pending")
            : t("settings.restore.submit", { name })}
        </button>
      </div>
    </>
  );
}
