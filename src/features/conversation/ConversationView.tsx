import { type RefObject, useCallback, useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { cancelTurn, newConversation } from "../../services/turnService";
import { MissedRoutines } from "../routines/MissedRoutines";
import { Composer } from "./Composer";
import { ConfirmationDialog } from "./ConfirmationDialog";
import { ConversationCore } from "./ConversationCore";
import { ConversationLog } from "./ConversationLog";
import type { ConversationState } from "./conversationReducer";
import { activityText } from "./conversationText";
import { PlanSteps } from "./PlanSteps";
import { TurnNotices } from "./TurnNotices";
import { coreStateOf, type VoiceActivity } from "./coreState";
import { useConversation } from "./useConversation";
import { useRoutineTurns } from "./useRoutineTurns";
import "./conversation.css";

/**
 * Une demande de confirmation ramène à la conversation : sous les réglages, la boîte resterait
 * cachée et la demande expirerait en refus. Vrai quand la conversation est affichée ; la boîte
 * ne s'ouvre qu'alors, pour que son focus initial ne se perde pas dans une vue cachée.
 */
function useShowOnConfirmation(asking: boolean): boolean {
  const { state, dispatch } = useAppContext();
  const shown = state.screen.name !== "main" || state.screen.view === "chat";
  useEffect(() => {
    if (asking && !shown) dispatch({ type: "conversationNeeded" });
  }, [asking, shown, dispatch]);
  return shown;
}

/** Conversation du profil ouvert : messages, réponse en cours, avis et saisie. */
export function ConversationView() {
  const { state, reload, send, runRoutine, clear } = useConversation();
  const shown = useShowOnConfirmation(state.confirmation !== null);
  const area = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const { stop, fresh } = useTurnControls(clear, input);
  const clearStopError = stop.clearError;
  const [voice, setVoice] = useState<VoiceActivity>(null);
  const busy = state.live !== null;
  const ready = state.load.status === "ready";
  const idle = ready && !busy && !fresh.pending;
  const routines = useRoutineTurns({ idle, shown, runRoutine, area });

  // « Réessayer » disparaît avec l'erreur : le focus reste sur la zone, pas sur body.
  const retry = () => {
    area.current?.focus();
    reload();
  };

  return (
    <div className="conversation-layout">
      <ConversationCore state={coreStateOf(state, voice)} shown={shown} />
      <div ref={area} className="conversation-area" tabIndex={-1}>
        <Toolbar disabled={busy || fresh.pending || !ready} onNew={fresh.run} error={fresh.error} />
        <MissedRoutines routines={routines} busy={!idle} />
        <HistoryContent state={state} onRetry={retry} />
        {state.plan.length === 0 ? null : <PlanSteps steps={state.plan} />}
        {state.confirmation === null || !shown ? null : (
          <ConfirmationDialog key={state.confirmation.id} request={state.confirmation} />
        )}
        <TurnNotices notices={state.notices} error={state.turnError ?? stop.error} />
        <p className="visually-hidden" aria-live="polite" data-testid="conversation-announcement">
          {announcement(state)}
        </p>
        <Composer
          inputRef={input}
          busy={busy}
          disabled={!ready || fresh.pending}
          onSend={(text, dictated) => {
            clearStopError();
            return send(text, dictated);
          }}
          onStop={() => {
            if (!routines.justStarted()) stop.run();
          }}
          onVoice={setVoice}
        />
      </div>
    </div>
  );
}

/** « Arrêter » et « Nouvelle conversation », avec leurs erreurs. */
function useTurnControls(clear: () => void, input: RefObject<HTMLTextAreaElement | null>) {
  const focusInput = useRef(false);
  const stop = useAsyncAction(useCallback(() => cancelTurn().then(() => undefined), []));
  const clearStopError = stop.clearError;

  const startNew = useCallback(async () => {
    await newConversation();
    clear();
    clearStopError();
    focusInput.current = true;
  }, [clear, clearStopError]);
  const fresh = useAsyncAction(startNew);

  // Le bouton, désactivé pendant l'ouverture, a perdu le focus : il passe à la saisie, une fois
  // celle-ci réactivée.
  useEffect(() => {
    if (fresh.pending || !focusInput.current) return;
    focusInput.current = false;
    input.current?.focus();
  }, [fresh.pending, input]);

  return { stop, fresh };
}

/** Ce que la région annoncée dit : l'activité pendant le tour, la réponse une fois terminée. */
function announcement(state: ConversationState): string {
  const live = state.live;
  if (live === null) return state.replied ? t("conversation.live.replied") : "";
  return live.text === "" || live.activity !== null ? activityText(live.activity) : "";
}

interface ToolbarProps {
  readonly disabled: boolean;
  readonly onNew: () => void;
  readonly error: unknown;
}

function Toolbar({ disabled, onNew, error }: ToolbarProps) {
  return (
    <>
      <div className="conversation__toolbar">
        <button type="button" className="button button--quiet" disabled={disabled} onClick={onNew}>
          {t("conversation.toolbar.new")}
        </button>
      </div>
      <FormError error={error} />
    </>
  );
}

interface HistoryContentProps {
  readonly state: ConversationState;
  readonly onRetry: () => void;
}

function HistoryContent({ state, onRetry }: HistoryContentProps) {
  if (state.load.status === "loading") {
    return (
      <p className="conversation__status" role="status">
        {t("conversation.history.loading")}
      </p>
    );
  }
  if (state.load.status === "failed") {
    return (
      <div className="conversation__status">
        <FormError error={state.load.error} />
        <button type="button" className="button button--quiet" onClick={onRetry}>
          {t("conversation.history.retry")}
        </button>
      </div>
    );
  }
  if (state.entries.length === 0 && state.live === null) {
    return (
      <p className="conversation__status" role="status">
        {t("conversation.history.empty")}
      </p>
    );
  }
  return <ConversationLog entries={state.entries} live={state.live} />;
}
