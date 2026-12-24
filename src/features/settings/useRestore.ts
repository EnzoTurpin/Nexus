import { useCallback, useEffect, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { trackAsync } from "../../hooks/trackAsync";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { fetchProfileBackups, restoreProfile } from "../../services/backupService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { BackupCopy, ProfileSummary } from "../../types/Ipc.types";

interface Restored {
  readonly name: string;
  readonly day: string;
}

/** Profil, copie et PIN choisis pour une restauration. */
export function useRestore() {
  const { profiles } = useAppContext().state;
  const [profile, setProfile] = useState<ProfileSummary | null>(null);
  const [copies, setCopies] = useState<AsyncValue<readonly BackupCopy[]> | null>(null);
  const [rank, setRank] = useState(0);
  const [pin, setPin] = useState("");
  const [restored, setRestored] = useState<Restored | null>(null);

  useEffect(() => {
    if (profile === null) return undefined;
    return trackAsync(() => fetchProfileBackups(profile.id), setCopies);
  }, [profile]);

  const restore = useCallback(
    async (chosen: ProfileSummary, copy: BackupCopy, typed: string | null) => {
      await restoreProfile(chosen.id, copy, typed);
      setRestored({ name: chosen.displayName, day: copy.day });
    },
    [],
  );
  const action = useAsyncAction(restore);
  const copy = copies?.status === "ready" ? (copies.value[rank] ?? null) : null;

  const chooseProfile = (id: string) => {
    setProfile(profiles.find((candidate) => candidate.id === id) ?? null);
    setCopies(null);
    setRank(0);
    setPin("");
    setRestored(null);
    action.clearError();
  };
  const submit = () => {
    if (action.pending || profile === null || copy === null) return;
    setRestored(null);
    setPin("");
    action.run(profile, copy, profile.hasPin ? pin : null);
  };
  return {
    ...{ profiles, profile, chooseProfile, copies, copy, rank, setRank, pin, setPin },
    ...{ action, restored, submit },
  };
}
