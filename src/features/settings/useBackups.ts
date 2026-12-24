import { useCallback, useEffect, useState } from "react";

import { trackAsync } from "../../hooks/trackAsync";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import {
  chooseBackupFolder,
  fetchBackupStatus,
  forgetBackupFolder,
} from "../../services/backupService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { BackupStatus } from "../../types/Ipc.types";

/** Dernières sauvegardes, lues à l'ouverture de l'écran puis rendues par chaque changement. */
export function useBackups() {
  const [status, setStatus] = useState<AsyncValue<BackupStatus>>({ status: "loading" });
  useEffect(() => trackAsync(fetchBackupStatus, setStatus), []);

  const run = useCallback(async (choice: "choose" | "forget") => {
    try {
      const value = await (choice === "choose" ? chooseBackupFolder() : forgetBackupFolder());
      if (value !== null) setStatus({ status: "ready", value });
    } catch (error) {
      // Le dossier a pu être retenu avant l'échec de la copie : l'écran montre l'état relu.
      trackAsync(fetchBackupStatus, setStatus);
      throw error;
    }
  }, []);
  return { status, change: useAsyncAction(run) };
}
