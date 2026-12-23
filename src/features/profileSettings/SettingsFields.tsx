import { useId } from "react";

import { AUTONOMIES, CAPABILITIES } from "../../constants/IPC_VALUES";
import { t } from "../../i18n/translate";
import type { Autonomy, Capability } from "../../types/Ipc.types";
import { SETTINGS_SECTIONS } from "./settingsSections";

/** Capacités qui ont déjà un outil ; les autres sont grisées « bientôt » (décision D2). */
export const AVAILABLE_CAPABILITIES: readonly Capability[] = [
  "memory",
  "organization",
  "files",
  "applications",
  "web",
  "screen",
];

const AUTONOMY_KEYS = {
  cautious: ["profileSettings.autonomy.cautious", "profileSettings.autonomy.cautiousHint"],
  free: ["profileSettings.autonomy.free", "profileSettings.autonomy.freeHint"],
} as const;

const CAPABILITY_KEYS = {
  memory: "profileSettings.capabilities.memory",
  organization: "profileSettings.capabilities.organization",
  files: "profileSettings.capabilities.files",
  applications: "profileSettings.capabilities.applications",
  web: "profileSettings.capabilities.web",
  screen: "profileSettings.capabilities.screen",
  input: "profileSettings.capabilities.input",
} as const;

/** Capacités qui envoient des données à l'extérieur : ce qui part est expliqué sous la liste. */
const CAPABILITY_HINTS = [
  ["files", "profileSettings.capabilities.filesHint"],
  ["web", "profileSettings.capabilities.webHint"],
  ["screen", "profileSettings.capabilities.screenHint"],
] as const;

interface AutonomyFieldsetProps {
  readonly value: Autonomy;
  readonly onChange: (value: Autonomy) => void;
}

/** Deux niveaux d'autonomie (ADR-0009, décision D1), chacun avec ce qu'il permet. */
export function AutonomyFieldset({ value, onChange }: AutonomyFieldsetProps) {
  const name = useId();
  return (
    <fieldset className="choices">
      <legend id={SETTINGS_SECTIONS.autonomy} className="field__label" tabIndex={-1}>
        {t("profileSettings.autonomy.legend")}
      </legend>
      {AUTONOMIES.map((autonomy) => {
        const [label, hint] = AUTONOMY_KEYS[autonomy];
        const hintId = `${name}-${autonomy}-hint`;
        return (
          <div key={autonomy} className="choice">
            <label className="choice__label">
              <input
                type="radio"
                name={name}
                value={autonomy}
                checked={value === autonomy}
                onChange={() => {
                  onChange(autonomy);
                }}
                aria-describedby={hintId}
              />
              {t(label)}
            </label>
            <p id={hintId} className="field__hint choice__hint">
              {t(hint)}
            </p>
          </div>
        );
      })}
    </fieldset>
  );
}

interface CapabilitiesFieldsetProps {
  readonly value: readonly Capability[];
  readonly onChange: (value: readonly Capability[]) => void;
}

function capabilityLabel(capability: Capability): string {
  const label = t(CAPABILITY_KEYS[capability]);
  return AVAILABLE_CAPABILITIES.includes(capability)
    ? label
    : t("profileSettings.capabilities.soon", { label });
}

/** Capacités consenties ; une capacité sans outil garde sa valeur et ne se coche pas encore. */
export function CapabilitiesFieldset({ value, onChange }: CapabilitiesFieldsetProps) {
  const id = useId();
  const hintId = (capability: Capability) =>
    CAPABILITY_HINTS.some(([hinted]) => hinted === capability) ? `${id}-${capability}` : undefined;
  const toggle = (capability: Capability, checked: boolean) => {
    const others = value.filter((known) => known !== capability);
    onChange(checked ? [...others, capability] : others);
  };

  return (
    <fieldset className="choices">
      <legend id={SETTINGS_SECTIONS.capabilities} className="field__label" tabIndex={-1}>
        {t("profileSettings.capabilities.legend")}
      </legend>
      {CAPABILITIES.map((capability) => (
        <label key={capability} className="choice__label">
          <input
            type="checkbox"
            checked={value.includes(capability)}
            disabled={!AVAILABLE_CAPABILITIES.includes(capability)}
            aria-describedby={hintId(capability)}
            onChange={(event) => {
              toggle(capability, event.target.checked);
            }}
          />
          {capabilityLabel(capability)}
        </label>
      ))}
      {CAPABILITY_HINTS.map(([capability, hint]) => (
        <p key={capability} id={hintId(capability)} className="field__hint">
          {t(hint)}
        </p>
      ))}
    </fieldset>
  );
}
