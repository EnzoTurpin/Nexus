import type { CoreState } from "../../components/core/NexusCore";
import type { ConversationState } from "./conversationReducer";

/** État du noyau pendant une conversation ; l'arrêt d'urgence a sa propre boîte. */
export type ConversationCoreState = Exclude<CoreState, "stopped">;

/** Ce que fait NEXUS : un accord attendu passe avant tout, puis l'activité, puis la réponse. */
export function coreStateOf({
  confirmation,
  live,
}: Pick<ConversationState, "confirmation" | "live">): ConversationCoreState {
  if (confirmation !== null) return "confirming";
  if (live === null) return "idle";
  return live.text === "" || live.activity !== null ? "thinking" : "replying";
}
