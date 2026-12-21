import { type Dispatch, createContext, useContext } from "react";

import type { AppAction, AppState } from "./appReducer";

export interface AppContextValue {
  readonly state: AppState;
  readonly dispatch: Dispatch<AppAction>;
}

export const AppContext = createContext<AppContextValue | null>(null);

/** État global de l'interface ; n'a de sens que sous `AppProvider`. */
export function useAppContext(): AppContextValue {
  const value = useContext(AppContext);
  if (value === null) throw new Error("useAppContext appelé hors de AppProvider");
  return value;
}
