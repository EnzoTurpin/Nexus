import { useEffect, useRef } from "react";

import { FormError } from "../../components/FormError";
import { LOCALE, TIME_ZONE } from "../../i18n/locale";
import { t } from "../../i18n/translate";
import type { HistoryEntry } from "../../types/Ipc.types";
import { type HistoryState, useConversationHistory } from "./useConversationHistory";
import "./conversation.css";

const TIME_FORMAT = new Intl.DateTimeFormat(LOCALE, {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: TIME_ZONE,
});

/** Date et heure d'un message, ou rien si l'instant est illisible. */
export function entryTime(at: string): string | null {
  const instant = new Date(at);
  return Number.isNaN(instant.getTime()) ? null : TIME_FORMAT.format(instant);
}

/** Conversation ouverte, en texte brut (décision D6), la plus récente en bas. */
export function ConversationHistory() {
  const { state, reload } = useConversationHistory();
  const area = useRef<HTMLDivElement>(null);

  // « Réessayer » disparaît avec l'erreur : le focus reste sur la zone, pas sur body.
  const retry = () => {
    area.current?.focus();
    reload();
  };

  return (
    <div ref={area} className="conversation-area" tabIndex={-1}>
      <HistoryContent state={state} onRetry={retry} />
    </div>
  );
}

interface HistoryContentProps {
  readonly state: HistoryState;
  readonly onRetry: () => void;
}

function HistoryContent({ state, onRetry }: HistoryContentProps) {
  if (state.status === "loading") {
    return (
      <p className="conversation__status" role="status">
        {t("conversation.history.loading")}
      </p>
    );
  }
  if (state.status === "failed") {
    return (
      <div className="conversation__status">
        <FormError error={state.error} />
        <button type="button" className="button button--quiet" onClick={onRetry}>
          {t("conversation.history.retry")}
        </button>
      </div>
    );
  }
  if (state.entries.length === 0) {
    return (
      <p className="conversation__status" role="status">
        {t("conversation.history.empty")}
      </p>
    );
  }
  return <HistoryLog entries={state.entries} />;
}

function HistoryLog({ entries }: { readonly entries: readonly HistoryEntry[] }) {
  const log = useRef<HTMLOListElement>(null);

  // La fin de la conversation est ce qu'on reprend : la liste s'ouvre en bas. WebView2 (Chromium
  // 130 et plus) rend une zone qui défile atteignable au clavier, sans tabIndex.
  useEffect(() => {
    const element = log.current;
    if (element !== null) element.scrollTop = element.scrollHeight;
  }, [entries]);

  return (
    <ol ref={log} className="conversation" aria-label={t("conversation.history.label")}>
      {entries.map((entry) => (
        <HistoryMessage key={entry.seq} entry={entry} />
      ))}
    </ol>
  );
}

function HistoryMessage({ entry }: { readonly entry: HistoryEntry }) {
  const time = entryTime(entry.at);
  return (
    <li className={`message message--${entry.role}`}>
      <p className="message__meta">
        <span className="message__author">{t(`conversation.author.${entry.role}`)}</span>
        {time === null ? null : <time dateTime={entry.at}>{time}</time>}
      </p>
      <p className="message__text">{entry.text}</p>
      {entry.truncated ? (
        <p className="message__truncated">{t("conversation.history.truncated")}</p>
      ) : null}
    </li>
  );
}
