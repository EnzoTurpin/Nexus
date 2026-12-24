import { useEffect, useRef, useState } from "react";

import { t } from "../../i18n/translate";
import type { Application } from "../../types/Ipc.types";
import type { AppList } from "./appLists";
import { APPS_PAGE } from "./appSearch";

interface AppChoicesProps {
  readonly texts: AppList["texts"];
  readonly apps: readonly Application[];
  readonly selected: ReadonlySet<string>;
  readonly onToggle: (id: string, checked: boolean) => void;
}

/** Ce que l'application ouvre : deux entrées du même nom restent distinctes. */
function appDetail({ available, program, hasArguments }: Application): string | null {
  if (!available) return t("profileSettings.apps.missing");
  if (program === null) return null;
  return hasArguments ? t("profileSettings.apps.withArguments", { program }) : program;
}

function AppLabel({ app }: { readonly app: Application }) {
  const detail = appDetail(app);
  return (
    <span>
      {app.name}
      {detail === null ? null : <span className="app-choices__detail"> ({detail})</span>}
    </span>
  );
}

/** Cases à cocher des applications, montrées par pages. */
export function AppChoices({ texts, apps, selected, onToggle }: AppChoicesProps) {
  const [limit, setLimit] = useState(APPS_PAGE);
  const list = useRef<HTMLDivElement>(null);

  // Le bouton « Afficher plus » peut disparaître : le focus passe à la première case ajoutée.
  useEffect(() => {
    if (limit > APPS_PAGE) list.current?.querySelectorAll("input")[limit - APPS_PAGE]?.focus();
  }, [limit]);

  return (
    <>
      <fieldset className="choices">
        <legend className="field__label">{t(texts.count, { count: String(selected.size) })}</legend>
        <div ref={list} className="app-choices">
          {apps.slice(0, limit).map((app) => (
            <label key={app.id} className="choice__label">
              <input
                type="checkbox"
                checked={selected.has(app.id)}
                onChange={(event) => {
                  onToggle(app.id, event.target.checked);
                }}
              />
              <AppLabel app={app} />
            </label>
          ))}
        </div>
      </fieldset>
      {apps.length > limit ? (
        <button
          type="button"
          className="button button--quiet"
          onClick={() => {
            setLimit((current) => current + APPS_PAGE);
          }}
        >
          {t(texts.more, { count: String(apps.length - limit) })}
        </button>
      ) : null}
    </>
  );
}
