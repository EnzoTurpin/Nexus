import { NexusCore } from "../../components/core/NexusCore";
import { t } from "../../i18n/translate";
import { type ConversationCoreState } from "./coreState";

/** Noyau à gauche de la conversation, avec un mot sur ce que fait NEXUS. */
export function ConversationCore({ state }: { readonly state: ConversationCoreState }) {
  return (
    <div className="conversation-core">
      <NexusCore
        state={state}
        label={t("app.header.title")}
        {...(state === "idle" ? {} : { caption: t(`core.state.${state}`) })}
      />
    </div>
  );
}
