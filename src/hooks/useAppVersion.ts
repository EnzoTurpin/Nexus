import { useEffect, useState } from "react";

import { fetchAppVersion } from "../services/appService";
import type { AsyncValue } from "../types/AsyncValue.types";

/** Version de l'application, lue une fois auprès du cœur Rust. */
export function useAppVersion(): AsyncValue<string> {
  const [version, setVersion] = useState<AsyncValue<string>>({ status: "loading" });

  useEffect(() => {
    // Ignore une réponse arrivée après le démontage (StrictMode monte les effets deux fois).
    let active = true;
    fetchAppVersion().then(
      (value) => {
        if (active) setVersion({ status: "ready", value });
      },
      (error: unknown) => {
        if (active) setVersion({ status: "error", error });
      },
    );
    return () => {
      active = false;
    };
  }, []);

  return version;
}
