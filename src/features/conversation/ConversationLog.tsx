import { useEffect, useRef } from "react";

import { t } from "../../i18n/translate";
import type { ChatEntry, LiveReply } from "./conversationReducer";
import { MessageText } from "./MessageText";
import { activityText, entryTime } from "./conversationText";

/** Distance au bas de la liste, en pixels, en deçà de laquelle on la considère en bas. */
const BOTTOM_SLACK_PX = 24;

interface ConversationLogProps {
  readonly entries: readonly ChatEntry[];
  readonly live: LiveReply | null;
}

/**
 * Messages de la conversation, le plus récent en bas. Les réponses sont mises en forme, les messages de
 * l'utilisateur restent en texte brut (ADR-0015, D6).
 */
export function ConversationLog({ entries, live }: ConversationLogProps) {
  const log = useRef<HTMLOListElement>(null);
  const atBottom = useRef(true);

  // Un message que l'on vient d'envoyer ramène la liste en bas.
  useEffect(() => {
    if (entries.at(-1)?.role === "user") atBottom.current = true;
  }, [entries]);

  // La liste suit la réponse qui s'écrit, sauf si l'on est remonté la relire. WebView2
  // (Chromium 130 et plus) rend une zone qui défile atteignable au clavier, sans tabIndex.
  useEffect(() => {
    const element = log.current;
    if (element !== null && atBottom.current) element.scrollTop = element.scrollHeight;
  }, [entries, live]);

  const onScroll = () => {
    const element = log.current;
    if (element === null) return;
    const gap = element.scrollHeight - element.scrollTop - element.clientHeight;
    atBottom.current = gap <= BOTTOM_SLACK_PX;
  };

  return (
    <ol
      ref={log}
      className="conversation"
      aria-label={t("conversation.history.label")}
      onScroll={onScroll}
    >
      {entries.map((entry) => (
        <Message key={entry.key} entry={entry} />
      ))}
      {live === null ? null : <LiveMessage live={live} />}
    </ol>
  );
}

function Message({ entry }: { readonly entry: ChatEntry }) {
  const time = entryTime(entry.at);
  return (
    <li className={`message message--${entry.role}`}>
      {entry.fresh ? <p className="message__restart">{t("conversation.message.restart")}</p> : null}
      <p className="message__meta">
        <span className="message__author">{t(`conversation.author.${entry.role}`)}</span>
        {time === null || entry.at === null ? null : <time dateTime={entry.at}>{time}</time>}
      </p>
      {entry.role === "assistant" ? (
        <MessageText text={entry.text} />
      ) : (
        <p className="message__text">{entry.text}</p>
      )}
      {entry.truncated ? (
        <p className="message__note">{t("conversation.history.truncated")}</p>
      ) : null}
      {entry.unsent ? <p className="message__note">{t("conversation.message.unsent")}</p> : null}
      {entry.interrupted ? (
        <p className="message__note">{t("conversation.message.interrupted")}</p>
      ) : null}
    </li>
  );
}

/** Réponse en cours ; l'activité est annoncée par la vue, la réponse une fois terminée. */
function LiveMessage({ live }: { readonly live: LiveReply }) {
  return (
    <li className="message message--assistant message--live">
      <p className="message__meta">
        <span className="message__author">{t("conversation.author.assistant")}</span>
      </p>
      {live.text === "" ? null : <MessageText text={live.text} hasLinks={false} />}
      {live.text === "" || live.activity !== null ? (
        <p className="message__note">{activityText(live.activity)}</p>
      ) : null}
    </li>
  );
}
