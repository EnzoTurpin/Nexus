import { useCallback, useEffect, useRef, useState } from "react";

import { fetchDaySummary } from "../../services/dayService";
import { fetchMonthlyUsage } from "../../services/profileService";
import type { DaySummary, MonthlyUsage } from "../../types/Ipc.types";

/** `setTimeout` déborde au-delà de 24,8 jours : l'attente est coupée, puis relue. */
const MAX_WAIT_MS = 24 * 60 * 60 * 1000;

export interface DayView {
  readonly summary: DaySummary | null;
  readonly usage: MonthlyUsage | null;
}

const EMPTY: DayView = { summary: null, usage: null };

/**
 * Repères du jour, relus dès que `paused` cesse (fin d'un tour, retour des réglages : un rappel, une
 * tâche ou le budget a pu changer), au retour dans la fenêtre et quand le rappel montré sonne. Un repère illisible disparaît sans
 * gêner la conversation : la même erreur se dit déjà là où l'on agit.
 */
export function useDaySummary(paused: boolean): DayView {
  const [view, setView] = useState(EMPTY);
  const latest = useRef(0);

  const refresh = useCallback(async () => {
    latest.current += 1;
    const mine = latest.current;
    const [summary, usage] = await Promise.allSettled([fetchDaySummary(), fetchMonthlyUsage()]);
    // Une lecture dépassée par la suivante est ignorée.
    if (mine !== latest.current) return;
    setView({
      summary: summary.status === "fulfilled" ? summary.value : null,
      usage: usage.status === "fulfilled" ? usage.value : null,
    });
  }, []);

  useEffect(() => {
    if (paused) return;
    const onFocus = () => void refresh();
    onFocus();
    window.addEventListener("focus", onFocus);
    return () => {
      window.removeEventListener("focus", onFocus);
      // Une réponse arrivée après le démontage ou pendant une pause ne compte plus.
      latest.current += 1;
    };
  }, [paused, refresh]);

  const dueAt = view.summary?.nextReminder?.dueAt;
  useEffect(() => {
    if (dueAt === undefined) return;
    const wait = new Date(dueAt).getTime() - Date.now();
    // Déjà passé, ou illisible : la prochaine lecture le remplacera.
    if (!(wait > 0)) return;
    const timer = setTimeout(() => void refresh(), Math.min(wait + 1000, MAX_WAIT_MS));
    return () => {
      clearTimeout(timer);
    };
  }, [dueAt, view, refresh]);

  return view;
}
