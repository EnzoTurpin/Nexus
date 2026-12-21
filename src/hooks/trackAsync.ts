import type { AsyncValue } from "../types/AsyncValue.types";

/** Suit une lecture dans un `useEffect` ; rend la fonction qui cesse de la suivre. */
export function trackAsync<T>(
  load: () => Promise<T>,
  set: (value: AsyncValue<T>) => void,
): () => void {
  // Une lecture dépassée par la suivante, ou arrivée après le démontage, est ignorée.
  let current = true;
  load().then(
    (value) => {
      if (current) set({ status: "ready", value });
    },
    (error: unknown) => {
      if (current) set({ status: "error", error });
    },
  );
  return () => {
    current = false;
  };
}
