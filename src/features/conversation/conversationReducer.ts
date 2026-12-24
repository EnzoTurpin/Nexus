import type {
  ConfirmationClosedReason,
  HistoryEntry,
  HistoryRole,
  TurnEvent,
  TurnOutcome,
} from "../../types/Ipc.types";

/** Message affiché : relu de l'historique, ou ajouté pendant la session. */
export interface ChatEntry {
  readonly key: string;
  readonly role: HistoryRole;
  readonly text: string;
  /** Instant RFC 3339 ; `null` pour un message dont le cœur n'a pas encore donné l'heure. */
  readonly at: string | null;
  readonly truncated: boolean;
  /** Réponse arrêtée avant sa fin : annulée, ou interrompue par une erreur. */
  readonly interrupted: boolean;
  /** Message que le cœur n'a pas enregistré : NEXUS ne le connaît pas. */
  readonly unsent: boolean;
}

/** Ce que NEXUS fait pendant que la réponse se prépare. */
export type Activity =
  | { readonly kind: "tool"; readonly tool: string }
  | Extract<TurnEvent, { readonly kind: "acting" }>
  | { readonly kind: "compacting" }
  | { readonly kind: "confirmation" };

/** Demande de confirmation en attente de la réponse de l'utilisateur. */
export type ConfirmationRequest = Extract<TurnEvent, { readonly kind: "confirmationRequested" }>;

/** Réponse en cours d'écriture. */
export interface LiveReply {
  readonly text: string;
  readonly activity: Activity | null;
}

/** Avis du dernier tour, affiché sous la conversation. */
export type Notice =
  | "budgetAlert"
  | "incomplete"
  | "confirmationExpired"
  | "restartedCompactionFailed"
  | "restartedHistoryUnreadable"
  | Exclude<TurnOutcome, "completed">;

export type HistoryLoad =
  | { readonly status: "loading" }
  | { readonly status: "ready" }
  | { readonly status: "failed"; readonly error: unknown };

export interface ConversationState {
  readonly load: HistoryLoad;
  readonly entries: readonly ChatEntry[];
  readonly live: LiveReply | null;
  readonly confirmation: ConfirmationRequest | null;
  readonly notices: readonly Notice[];
  readonly turnError: unknown;
  /** Le dernier tour a mené sa réponse à son terme : la région annoncée le dit. */
  readonly replied: boolean;
  /** Le cœur a enregistré le message du dernier tour. */
  readonly stored: boolean;
  /** Compteur des clés des messages ajoutés pendant la session. */
  readonly added: number;
}

export type ConversationAction =
  | { readonly type: "historyRequested" }
  | { readonly type: "historyLoaded"; readonly entries: readonly HistoryEntry[] }
  | { readonly type: "historyFailed"; readonly error: unknown }
  | { readonly type: "turnStarted"; readonly text: string; readonly at: string }
  | { readonly type: "turnEvent"; readonly event: TurnEvent }
  | { readonly type: "invalidEvent" }
  | { readonly type: "turnEnded"; readonly outcome: TurnOutcome; readonly at: string }
  | { readonly type: "turnFailed"; readonly error: unknown; readonly at: string }
  | { readonly type: "conversationCleared" };

export const INITIAL_CONVERSATION: ConversationState = {
  load: { status: "loading" },
  entries: [],
  live: null,
  confirmation: null,
  notices: [],
  turnError: null,
  replied: false,
  stored: false,
  added: 0,
};

export function conversationReducer(
  state: ConversationState,
  action: ConversationAction,
): ConversationState {
  switch (action.type) {
    case "historyRequested":
      return { ...state, load: { status: "loading" } };
    case "historyLoaded":
      return { ...state, load: { status: "ready" }, entries: action.entries.map(fromHistory) };
    case "historyFailed":
      return { ...state, load: { status: "failed", error: action.error } };
    case "turnStarted":
      return startTurn(state, action.text, action.at);
    case "turnEvent":
      return applyEvent(state, action.event);
    case "invalidEvent":
      return withNotice(state, "incomplete");
    case "turnEnded":
      return endTurn(state, action.outcome, action.at);
    case "turnFailed":
      return { ...closeReply(markUnsent(state), true, action.at), turnError: action.error };
    case "conversationCleared":
      // Un tour parti entre-temps garde son message : le cœur l'a reçu dans la nouvelle.
      if (state.live !== null) return state;
      return { ...state, entries: [], notices: [], turnError: null, replied: false };
  }
}

function fromHistory(entry: HistoryEntry): ChatEntry {
  return {
    key: `seq-${String(entry.seq)}`,
    role: entry.role,
    text: entry.text,
    at: entry.at,
    truncated: entry.truncated,
    interrupted: false,
    unsent: false,
  };
}

function startTurn(state: ConversationState, text: string, at: string): ConversationState {
  const entry: ChatEntry = {
    key: `local-${String(state.added)}`,
    role: "user",
    text,
    at,
    truncated: false,
    interrupted: false,
    unsent: false,
  };
  return {
    ...state,
    entries: [...state.entries, entry],
    added: state.added + 1,
    live: { text: "", activity: null },
    notices: [],
    turnError: null,
    // Remis à faux pour que la réponse suivante soit annoncée à nouveau.
    replied: false,
    stored: false,
  };
}

/** Marque le message du tour, si le cœur n'a pas dit l'avoir enregistré. */
function markUnsent(state: ConversationState): ConversationState {
  return state.stored ? state : withUnsent(state, true);
}

/** Change la marque du dernier message de l'utilisateur, celui du tour. */
function withUnsent(state: ConversationState, unsent: boolean): ConversationState {
  const index = state.entries.map((entry) => entry.role).lastIndexOf("user");
  const entries = state.entries.map((entry, rank) =>
    rank === index ? { ...entry, unsent } : entry,
  );
  return { ...state, entries };
}

function applyEvent(state: ConversationState, event: TurnEvent): ConversationState {
  // Peut arriver après l'échec du tour, dont la réponse emprunte un autre chemin.
  if (event.kind === "messageStored") return withUnsent({ ...state, stored: true }, false);
  const live = state.live;
  if (live === null) return state;
  switch (event.kind) {
    case "textDelta":
      // Le texte reprend : l'outil ou le résumé qui l'a précédé est terminé.
      return { ...state, live: { text: live.text + event.text, activity: null } };
    case "toolCall":
      return { ...state, live: { ...live, activity: { kind: "tool", tool: event.tool } } };
    case "acting":
      return { ...state, live: { ...live, activity: event } };
    case "compacting":
      return { ...state, live: { ...live, activity: { kind: "compacting" } } };
    case "budgetAlert":
      return withNotice(state, "budgetAlert");
    case "conversationRestarted":
      return withNotice(
        state,
        event.reason === "compactionFailed"
          ? "restartedCompactionFailed"
          : "restartedHistoryUnreadable",
      );
    case "confirmationRequested":
      return {
        ...state,
        confirmation: event,
        live: { ...live, activity: { kind: "confirmation" } },
      };
    case "confirmationClosed":
      return closeConfirmation(state, live, event.id, event.reason);
  }
}

/** Ferme la boîte de la demande `id` ; une demande plus ancienne ne ferme pas la nouvelle. */
function closeConfirmation(
  state: ConversationState,
  live: LiveReply,
  id: number,
  reason: ConfirmationClosedReason,
): ConversationState {
  if (state.confirmation?.id !== id) return state;
  const closed = { ...state, confirmation: null, live: { ...live, activity: null } };
  return reason === "expired" ? withNotice(closed, "confirmationExpired") : closed;
}

function endTurn(state: ConversationState, outcome: TurnOutcome, at: string): ConversationState {
  // Une réponse coupée par sa longueur ou par la limite d'actions est complète pour le cœur :
  // l'avis du tour dit pourquoi elle s'arrête, seule une annulation la marque interrompue.
  const cancelled = outcome === "cancelled";
  const closed = closeReply(cancelled ? markUnsent(state) : state, cancelled, at);
  if (outcome !== "completed") return withNotice(closed, outcome);
  return { ...closed, replied: true };
}

/** Range la réponse en cours parmi les messages, si elle a du texte, datée de sa fin `at`. */
function closeReply(state: ConversationState, interrupted: boolean, at: string): ConversationState {
  const text = state.live?.text ?? "";
  if (text === "") return { ...state, live: null, confirmation: null };
  const entry: ChatEntry = {
    key: `local-${String(state.added)}`,
    role: "assistant",
    text,
    at,
    truncated: false,
    interrupted,
    unsent: false,
  };
  return {
    ...state,
    entries: [...state.entries, entry],
    added: state.added + 1,
    live: null,
    confirmation: null,
  };
}

function withNotice(state: ConversationState, notice: Notice): ConversationState {
  return state.notices.includes(notice) ? state : { ...state, notices: [...state.notices, notice] };
}
