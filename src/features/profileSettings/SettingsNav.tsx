import type { MouseEvent } from "react";

import { NexusCore } from "../../components/core/NexusCore";
import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import type { MonthlyUsage } from "../../types/Ipc.types";
import { SETTINGS_SECTIONS } from "./settingsSections";

interface NavLink {
  readonly target: string;
  readonly label: TranslationKey;
  /** Section du formulaire, absente tant que les réglages ne sont pas lus. */
  readonly inForm?: boolean;
}

const LINKS: readonly NavLink[] = [
  { target: SETTINGS_SECTIONS.usage, label: "profileSettings.usage.title" },
  { target: SETTINGS_SECTIONS.profile, label: "profileSettings.form.title", inForm: true },
  { target: SETTINGS_SECTIONS.autonomy, label: "profileSettings.autonomy.legend", inForm: true },
  {
    target: SETTINGS_SECTIONS.capabilities,
    label: "profileSettings.nav.capabilities",
    inForm: true,
  },
  { target: SETTINGS_SECTIONS.voice, label: "voice.settings.title" },
  { target: SETTINGS_SECTIONS.memories, label: "memories.nav" },
  { target: SETTINGS_SECTIONS.routines, label: "routines.settings.nav" },
  { target: SETTINGS_SECTIONS.folders, label: "profileSettings.nav.folders" },
  { target: SETTINGS_SECTIONS.apps, label: "profileSettings.nav.apps" },
  { target: SETTINGS_SECTIONS.control, label: "profileSettings.nav.control" },
  { target: SETTINGS_SECTIONS.sites, label: "profileSettings.nav.sites" },
  { target: SETTINGS_SECTIONS.pin, label: "pinSettings.section.title" },
];

/** Mène au titre de la section : le défilement et le focus, sans changer l'adresse de la page. */
function goTo(event: MouseEvent<HTMLAnchorElement>, target: string) {
  event.preventDefault();
  const heading = document.getElementById(target);
  heading?.scrollIntoView({ block: "start" });
  heading?.focus({ preventScroll: true });
}

/** Part du budget dépensée ; `null` sans budget. Au-delà de 1, le budget est dépassé. */
export function spentShare(usage: MonthlyUsage | null): number | null {
  if (usage?.budgetMicros == null || usage.budgetMicros === 0) return null;
  return usage.spentMicros / usage.budgetMicros;
}

interface SettingsNavProps {
  readonly usage: MonthlyUsage | null;
  readonly formShown: boolean;
}

/** Sections des réglages, rangées le long du noyau, qui sert de jauge au budget du mois. */
export function SettingsNav({ usage, formShown }: SettingsNavProps) {
  const share = spentShare(usage);
  const overBudget = usage !== null && usage.status !== "under";
  return (
    <nav className="settings-nav" aria-label={t("profileSettings.nav.label")}>
      <NexusCore
        state={overBudget ? "confirming" : "idle"}
        gauge={share ?? undefined}
        className="settings-nav__core"
      />
      {share === null ? null : (
        <span className="settings-nav__share" aria-hidden="true">
          {t("profileSettings.nav.spentShare", { percent: String(Math.round(share * 100)) })}
        </span>
      )}
      <ul className="settings-nav__list">
        {LINKS.map(({ target, label, inForm = false }) => (
          // Une place vide garde l'alignement des autres liens le long du noyau.
          <li
            key={target}
            className="settings-nav__item"
            aria-hidden={inForm && !formShown ? true : undefined}
          >
            {inForm && !formShown ? null : (
              <a
                className="settings-nav__link"
                href={`#${target}`}
                onClick={(event) => {
                  goTo(event, target);
                }}
              >
                {t(label)}
              </a>
            )}
          </li>
        ))}
      </ul>
    </nav>
  );
}
