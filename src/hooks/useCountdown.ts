import { useEffect, useState } from "react";

const TICK_MS = 1000;

function secondsLeft(deadline: number): number {
  return Math.max(0, Math.ceil((deadline - Date.now()) / TICK_MS));
}

/**
 * Secondes restantes jusqu'à `deadline` (horodatage en millisecondes), recalculées chaque
 * seconde ; 0 sans échéance ou une fois passée.
 */
export function useCountdown(deadline: number | null): number {
  const [state, setState] = useState(() => ({
    deadline,
    remaining: deadline === null ? 0 : secondsLeft(deadline),
  }));

  // Nouvelle échéance : la valeur est juste dès ce rendu, sans attendre le premier tick.
  if (state.deadline !== deadline) {
    setState({ deadline, remaining: deadline === null ? 0 : secondsLeft(deadline) });
  }

  useEffect(() => {
    if (deadline === null) return;
    const timer = setInterval(() => {
      setState({ deadline, remaining: secondsLeft(deadline) });
    }, TICK_MS);
    return () => {
      clearInterval(timer);
    };
  }, [deadline]);

  return deadline === null
    ? 0
    : state.deadline === deadline
      ? state.remaining
      : secondsLeft(deadline);
}
