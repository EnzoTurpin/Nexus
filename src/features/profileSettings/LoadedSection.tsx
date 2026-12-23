import { type ReactNode, useEffect, useRef, useState } from "react";

import { trackAsync } from "../../hooks/trackAsync";
import { errorMessage } from "../../i18n/errorMessage";
import type { AsyncValue } from "../../types/AsyncValue.types";

interface LoadedSectionProps<T> {
  readonly titleId: string;
  readonly title: string;
  readonly note: string;
  readonly loading: string;
  readonly retry: string;
  /** Lecture des données ; doit rester la même fonction d'un rendu à l'autre. */
  readonly load: () => Promise<T>;
  readonly children: (value: T, titleId: string, reload: () => void) => ReactNode;
}

/** Section des réglages dont le contenu est lu à l'ouverture, et relu après un échec. */
export function LoadedSection<T>(props: LoadedSectionProps<T>) {
  const { titleId, title, note, loading, retry, load, children } = props;
  const [value, setValue] = useState<AsyncValue<T>>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  const heading = useRef<HTMLHeadingElement>(null);

  useEffect(() => trackAsync(load, setValue), [attempt, load]);

  // Le bouton pressé disparaît : le focus revient au titre de la section.
  useEffect(() => {
    if (attempt > 0) heading.current?.focus();
  }, [attempt]);

  const reload = () => {
    setValue({ status: "loading" });
    setAttempt((count) => count + 1);
  };

  return (
    <section className="profile-settings__section" aria-labelledby={titleId}>
      <h3 ref={heading} id={titleId} className="profile-settings__heading" tabIndex={-1}>
        {title}
      </h3>
      <p className="profile-settings__note">{note}</p>
      {value.status === "loading" ? <p role="status">{loading}</p> : null}
      {value.status === "error" ? (
        <div>
          <p role="alert">{errorMessage(value.error)}</p>
          <button type="button" className="button" onClick={reload}>
            {retry}
          </button>
        </div>
      ) : null}
      {value.status === "ready" ? children(value.value, titleId, reload) : null}
    </section>
  );
}
