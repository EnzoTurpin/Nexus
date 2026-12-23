import { NexusCore } from "../../components/core/NexusCore";
import { t } from "../../i18n/translate";
import { DaySatellites } from "../day/DaySatellites";
import { type ConversationCoreState } from "./coreState";

interface ConversationCoreProps {
  readonly state: ConversationCoreState;
  /** Faux sous les réglages. */
  readonly shown: boolean;
}

/** Noyau à gauche de la conversation, avec un mot sur ce que fait NEXUS et les repères du jour. */
export function ConversationCore({ state, shown }: ConversationCoreProps) {
  return (
    <div className="conversation-core">
      <NexusCore
        state={state}
        label={t("app.header.title")}
        {...(state === "idle" ? {} : { caption: t(`core.state.${state}`) })}
      />
      <DaySatellites paused={state !== "idle" || !shown} />
    </div>
  );
}
