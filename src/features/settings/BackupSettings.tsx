import { useId } from "react";

import { FormError } from "../../components/FormError";
import { civilDay } from "../../i18n/civilDay";
import { t } from "../../i18n/translate";
import type { BackupStatus } from "../../types/Ipc.types";
import type { useBackups } from "./useBackups";

interface BackupSettingsProps {
  /** Tenu par l'écran, qui ne se quitte pas pendant une copie. */
  readonly backups: ReturnType<typeof useBackups>;
}

/** Sauvegardes des bases : la dernière sur le PC, et la seconde copie dans un dossier choisi. */
export function BackupSettings({ backups }: BackupSettingsProps) {
  const { status, change } = backups;
  const titleId = useId();
  const value = status.status === "ready" ? status.value : null;
  const run = (choice: "choose" | "forget") => () => {
    if (!change.pending) change.run(choice);
  };

  return (
    <section className="settings__section" aria-labelledby={titleId}>
      <h3 id={titleId} className="settings__heading">
        {t("settings.backup.title")}
      </h3>
      <p className="settings__state">{t("settings.backup.hint")}</p>
      <div role="status">{value === null ? null : <LastCopies status={value} />}</div>
      <p className="settings__state">{t("settings.backup.unprotected")}</p>
      <FormError error={status.status === "error" ? status.error : change.error} />
      <div className="form-actions">
        <button
          type="button"
          className="button button--quiet"
          aria-disabled={change.pending}
          onClick={run("choose")}
        >
          {t(chooseLabel(value, change.pending))}
        </button>
        {value?.folder == null ? null : (
          <button
            type="button"
            className="button button--quiet"
            aria-disabled={change.pending}
            onClick={run("forget")}
          >
            {t("settings.backup.forget")}
          </button>
        )}
      </div>
    </section>
  );
}

function chooseLabel(status: BackupStatus | null, pending: boolean) {
  if (pending) return "settings.backup.saving";
  return status?.folder == null ? "settings.backup.choose" : "settings.backup.change";
}

function LastCopies({ status }: { readonly status: BackupStatus }) {
  return (
    <>
      <p className="settings__fact">
        {status.lastLocal === null
          ? t("settings.backup.noLocal")
          : t("settings.backup.local", { day: civilDay(status.lastLocal) })}
      </p>
      {status.notSaved.length === 0 ? null : (
        <p className="settings__fact settings__fact--warning">
          {t("settings.backup.notSaved", { names: status.notSaved.join(", ") })}
        </p>
      )}
      {status.folder === null ? null : (
        <p className="settings__fact">{folderText(status, status.folder)}</p>
      )}
    </>
  );
}

function folderText({ folderAvailable, lastInFolder }: BackupStatus, folder: string): string {
  if (!folderAvailable) return t("settings.backup.unplugged", { folder });
  if (lastInFolder === null) return t("settings.backup.emptyFolder", { folder });
  return t("settings.backup.inFolder", { folder, day: civilDay(lastInFolder) });
}
