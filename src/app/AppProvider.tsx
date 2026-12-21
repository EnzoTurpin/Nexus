import { type ReactNode, useMemo, useReducer } from "react";

import { AppContext } from "./AppContext";
import { INITIAL_APP_STATE, type AppState, appReducer } from "./appReducer";

interface AppProviderProps {
  readonly children: ReactNode;
  /** État de départ, pour les tests. */
  readonly initialState?: AppState;
}

// Ni PIN ni clé n'entrent dans cet état : ils restent dans le formulaire qui les saisit.
export function AppProvider({ children, initialState = INITIAL_APP_STATE }: AppProviderProps) {
  const [state, dispatch] = useReducer(appReducer, initialState);
  const value = useMemo(() => ({ state, dispatch }), [state]);
  return <AppContext value={value}>{children}</AppContext>;
}
