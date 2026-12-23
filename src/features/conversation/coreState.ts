import type { CoreState } from "../../components/core/NexusCore";
import type { ConversationState } from "./conversationReducer";
import type { Voice } from "./useVoice";

/** État du noyau pendant une conversation ; l'arrêt d'urgence a sa propre boîte. */
export type ConversationCoreState = Exclude<CoreState, "stopped">;

/**
 * Ce que la voix fait en ce moment : le micro ouvert passe avant la lecture d'une réponse. L'attente de
 * « Nexus » n'anime pas le noyau, qui bougerait sans fin ; la demande qui suit, oui.
 */
export type VoiceActivity = Extract<CoreState, "listening" | "thinking" | "speaking"> | null;

export function voiceActivityOf({
  phase,
  speaking,
  wake,
}: Pick<Voice, "phase" | "speaking" | "wake">): VoiceActivity {
  if (phase === "opening" || phase === "listening") return "listening";
  if (phase === "writing") return "thinking";
  if (wake === "attentive") return "listening";
  return speaking ? "speaking" : null;
}

/** Ce que fait NEXUS : un accord attendu passe avant tout, puis la voix, puis la réponse. */
export function coreStateOf(
  { confirmation, live }: Pick<ConversationState, "confirmation" | "live">,
  voice: VoiceActivity,
): ConversationCoreState {
  if (confirmation !== null) return "confirming";
  if (voice !== null) return voice;
  if (live === null) return "idle";
  return live.text === "" || live.activity !== null ? "thinking" : "replying";
}
