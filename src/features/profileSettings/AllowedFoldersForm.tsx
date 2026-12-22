import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { t } from "../../i18n/translate";
import type { AllowedFolder } from "../../types/Ipc.types";
import { type FolderChange, useAllowedFoldersForm } from "./useAllowedFoldersForm";

interface AllowedFoldersFormProps {
  readonly initial: readonly AllowedFolder[];
  readonly hasPin: boolean;
  readonly labelledBy: string;
}

interface FolderListProps {
  readonly folders: readonly AllowedFolder[];
  readonly pending: boolean;
  readonly onRemove: (id: number) => void;
}

function changeText(change: FolderChange | null): string {
  return change === null ? "" : t(`profileSettings.folders.${change}`);
}

function FolderList({ folders, pending, onRemove }: FolderListProps) {
  if (folders.length === 0) return <p>{t("profileSettings.folders.empty")}</p>;
  return (
    <ul className="folder-list">
      {folders.map(({ id, path, available }) => (
        <li key={id} className="folder-list__item">
          <span className="folder-list__path">
            {path}
            {available ? null : (
              <span className="app-choices__detail"> ({t("profileSettings.folders.missing")})</span>
            )}
          </span>
          <button
            type="button"
            className="button button--quiet"
            aria-disabled={pending}
            aria-label={t("profileSettings.folders.removeNamed", { path })}
            onClick={() => {
              onRemove(id);
            }}
          >
            {t("profileSettings.folders.remove")}
          </button>
        </li>
      ))}
    </ul>
  );
}

/** Dossiers autorisés du profil ouvert ; son PIN est redemandé à chaque changement. */
export function AllowedFoldersForm({ initial, hasPin, labelledBy }: AllowedFoldersFormProps) {
  const { folders, change, addButton, pin, action, submit, remove } = useAllowedFoldersForm(
    initial,
    hasPin,
  );
  return (
    <form
      className="pin-settings__fields"
      onSubmit={submit}
      noValidate
      aria-labelledby={labelledBy}
    >
      <FolderList folders={folders} pending={action.pending} onRemove={remove} />
      {hasPin ? (
        <PinField
          label={t("profileSettings.folders.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      <FormError error={action.error} />
      <p className="profile-settings__saved" role="status">
        {changeText(change)}
      </p>
      <div className="form-actions">
        <button ref={addButton} type="submit" className="button" aria-disabled={action.pending}>
          {t(action.pending ? "profileSettings.folders.pending" : "profileSettings.folders.add")}
        </button>
      </div>
    </form>
  );
}
