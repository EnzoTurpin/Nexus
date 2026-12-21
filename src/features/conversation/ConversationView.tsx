import { type RefObject, useCallback, useEffect, useRef } from "react";

import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { cancelTurn, newConversation } from "../../services/turnService";
import { Composer } from "./Composer";
import { ConfirmationDialog } from "./ConfirmationDialog";
import { ConversationLog } from "./ConversationLog";
import type { ConversationState } from "./conversationReducer";
import { activityText } from "./conversationText";
import { TurnNotices } from "./TurnNotices";
import { useConversation } from "./useConversation";
import "./conversation.css";

/** Conversation du profil ouvert : messages, réponse en cours, avis et saisie. */
export function ConversationView() {
  const { state, reload, send, clear } = useConversation();
  const area = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const { stop, fresh } = useTurnControls(clear, input);
  const clearStopError = stop.clearError;
  const busy = state.live !== null;
  const ready = state.load.status === "ready";

  // « Réessayer » disparaît avec l'erreur : le focus reste sur la zone, pas sur body.
  const retry = () => {
    area.current?.focus();
    reload();
  };

  return (
    <div ref={area} className="conversation-area" tabIndex={-1}>
      <Toolbar disabled={busy || fresh.pending || !ready} onNew={fresh.run} error={fresh.error} />
      <HistoryContent state={state} onRetry={retry} />
      {state.confirmation === null ? null : (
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
        onSend={(text) => {
          clearStopError();
          return send(text);
        }}
        onStop={stop.run}
      />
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
