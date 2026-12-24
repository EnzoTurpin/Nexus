import { useCallback, useEffect, useState } from "react";

import { trackAsync } from "../../hooks/trackAsync";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { fetchAutostartStatus, setAutostart } from "../../services/autostartService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { AutostartStatus } from "../../types/Ipc.types";

/** État lu à l'ouverture de l'écran, puis remplacé par celui que rend chaque changement. */
export function useAutostart() {
  const [status, setStatus] = useState<AsyncValue<AutostartStatus>>({ status: "loading" });
  useEffect(() => trackAsync(fetchAutostartStatus, setStatus), []);

  const save = useCallback(async (enabled: boolean) => {
    try {
      setStatus({ status: "ready", value: await setAutostart(enabled) });
    } catch (error) {
      // Windows a pu changer malgré l'échec : la case montre l'état relu, avec l'erreur.
      trackAsync(fetchAutostartStatus, setStatus);
      throw error;
    }
  }, []);
  return { status, change: useAsyncAction(save) };
}
