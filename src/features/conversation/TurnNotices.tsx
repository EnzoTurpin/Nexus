import { FormError } from "../../components/FormError";
import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import type { Notice } from "./conversationReducer";

const NOTICE_TEXT: Readonly<Record<Notice, TranslationKey>> = {
  budgetAlert: "conversation.notice.budgetAlert",
  incomplete: "conversation.notice.incomplete",
  restartedCompactionFailed: "conversation.notice.restartedCompactionFailed",
  restartedHistoryUnreadable: "conversation.notice.restartedHistoryUnreadable",
  truncated: "conversation.notice.truncated",
  refused: "conversation.notice.refused",
  cancelled: "conversation.notice.cancelled",
  confirmationExpired: "conversation.notice.confirmationExpired",
  toolLimitReached: "conversation.notice.toolLimitReached",
  taskCapReached: "conversation.notice.taskCapReached",
  routineCapReached: "conversation.notice.routineCapReached",
  routineRefused: "conversation.notice.routineRefused",
};

interface TurnNoticesProps {
  readonly notices: readonly Notice[];
  readonly error: unknown;
}

/**
 * Avis et erreur du dernier tour, sous la conversation. La région annoncée reste montée, vide
 * ou non : un lecteur d'écran n'annonce que ce qui change dans une région déjà présente.
 */
export function TurnNotices({ notices, error }: TurnNoticesProps) {
  return (
    <div className="turn-notices">
      <div role="status">
        {notices.length === 0 ? null : (
          <ul className="turn-notices__list">
            {notices.map((notice) => (
              <li key={notice}>{t(NOTICE_TEXT[notice])}</li>
            ))}
          </ul>
        )}
      </div>
      <FormError error={error} />
    </div>
  );
}
