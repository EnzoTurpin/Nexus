import { type RefObject, type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { useCountdown } from "../../hooks/useCountdown";
import { delayText } from "../../i18n/delayText";
import { t } from "../../i18n/translate";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import type { ProfileSummary } from "../../types/Ipc.types";
import { ProfileFace } from "./ProfileFace";
import { profileInitials } from "./profileId";
import type { Unlock } from "./useUnlock";

const MS_PER_SECOND = 1000;

interface Lock {
  readonly until: number;
  readonly seconds: number;
}

/** Carte d'un profil : un bouton s'il n'a pas de PIN, sinon le champ du PIN. */
export function ProfileCard({
  profile,
  unlock,
  busy,
}: {
  readonly profile: ProfileSummary;
  readonly unlock: Unlock;
  /** Un profil s'ouvre déjà, celui-ci ou un autre. */
  readonly busy: boolean;
}) {
  const [pin, setPin] = useState("");
  const pinInput = useRef<HTMLInputElement>(null);
  const { action, lock, remaining } = useUnlockAttempt(profile.id, unlock, pinInput);
  const locked = remaining > 0;

  const onSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const value = pin;
    setPin("");
    action.run(profile.hasPin ? value : null);
  };

  return (
    <li className="profile-card">
      <ProfileFace
        initials={profileInitials(profile.displayName)}
        digits={profile.hasPin ? pin.length : null}
      />
      <h3 className="profile-card__name">{profile.displayName}</h3>
      <p className="profile-card__meta">
        {t(profile.hasPin ? "profiles.card.withPin" : "profiles.card.withoutPin")}
      </p>
      <form className="profile-card__form" onSubmit={onSubmit}>
        {profile.hasPin ? (
          <PinField
            label={t("profiles.card.pinLabel", { name: profile.displayName })}
            value={pin}
            onChange={setPin}
            disabled={locked}
            inputRef={pinInput}
          />
        ) : null}
        <button type="submit" className="button" disabled={busy || action.pending || locked}>
          {submitLabel(profile, action.pending, remaining)}
        </button>
        <UnlockError error={action.error} lock={locked ? lock : null} />
      </form>
    </li>
  );
}

/**
 * Essai de déverrouillage : un blocage du PIN fixe la fin du décompte ; après un refus, le focus
 * revient au champ vidé, pour retaper le PIN sans chercher.
 */
function useUnlockAttempt(
  id: string,
  unlock: Unlock,
  pinInput: RefObject<HTMLInputElement | null>,
) {
  const [lock, setLock] = useState<Lock | null>(null);
  const remaining = useCountdown(lock?.until ?? null);
  const attempt = useCallback(
    async (value: string | null) => {
      try {
        await unlock(id, value);
      } catch (error: unknown) {
        const { code, retryAfterSeconds } = toIpcFailure(error);
        if (code === "PIN_LOCKED" && retryAfterSeconds !== undefined) {
          setLock({
            until: Date.now() + retryAfterSeconds * MS_PER_SECOND,
            seconds: retryAfterSeconds,
          });
        }
        throw error;
      }
    },
    [unlock, id],
  );
  const action = useAsyncAction(attempt);
  useEffect(() => {
    if (action.error !== null) pinInput.current?.focus();
  }, [action.error, pinInput]);
  return { action, lock, remaining };
}

function submitLabel(profile: ProfileSummary, pending: boolean, remaining: number): string {
  if (pending) return t("profiles.card.unlocking");
  if (remaining > 0) return t("profiles.card.lockedButton", { delay: delayText(remaining) });
  if (profile.hasPin) return t("profiles.card.unlock");
  return t("profiles.card.continue", { name: profile.displayName });
}

interface UnlockErrorProps {
  readonly error: unknown;
  readonly lock: Lock | null;
}

/**
 * Le blocage s'annonce une fois, avec sa durée ; le décompte vit dans le bouton, hors de la
 * région annoncée, pour ne pas être relu chaque seconde. Il disparaît quand le blocage cesse.
 */
function UnlockError({ error, lock }: UnlockErrorProps) {
  if (error === null) return null;
  const { code, retryAfterSeconds } = toIpcFailure(error);
  if (code !== "PIN_LOCKED" || retryAfterSeconds === undefined) return <FormError error={error} />;
  if (lock === null) return null;
  return (
    <p className="form-error" role="alert">
      {t("ipc.error.PIN_LOCKED", { delay: delayText(lock.seconds) })}
    </p>
  );
}
