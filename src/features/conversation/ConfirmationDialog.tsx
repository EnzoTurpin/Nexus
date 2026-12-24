import {
  type RefObject,
  type SyntheticEvent,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";

import { MicrophoneNotice } from "../../app/MicrophoneNotice";
import { NexusCore } from "../../components/core/NexusCore";
import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { useCountdown } from "../../hooks/useCountdown";
import { useModal } from "../../hooks/useModal";
import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import { answerConfirmation } from "../../services/turnService";
import type { ConfirmationAction } from "../../types/Ipc.types";
import type { ConfirmationRequest } from "./conversationReducer";

const MS_PER_SECOND = 1000;

/**
 * Délai avant qu'« Autoriser » réponde : la boîte s'ouvre quand le cœur le décide, et un clic
 * lancé avant (double clic dans la conversation) ne doit pas tomber sur l'approbation. Une frappe
 * le relance : l'utilisateur tapait peut-être ailleurs.
 */
export const APPROVE_DELAY_MS = 800;

/**
 * Demande d'accord pour une action de NEXUS (décision D10) : boîte modale, focus sur
 * « Refuser », Échap vaut refus. Elle ne se ferme que quand le cœur annonce la fin de la
 * demande : le composant est alors démonté.
 */
export function ConfirmationDialog({ request }: { readonly request: ConfirmationRequest }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const reject = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const bodyId = useId();
  const [deadline] = useState(() => Date.now() + request.expiresInSeconds * MS_PER_SECOND);
  const remaining = useCountdown(deadline);
  const answer = useAsyncAction(
    useCallback((approved: boolean) => answerConfirmation(request.id, approved), [request.id]),
  );
  const refuse = answer.run;
  const approveReady = useQuietDelay(APPROVE_DELAY_MS);
  const { reopen } = useModal(dialog, reject, () => {
    refuse(false);
  });

  // Toute autre demande de fermeture par le navigateur vaut refus, boîte maintenue ouverte.
  const onCancel = (event: SyntheticEvent<HTMLDialogElement>) => {
    event.preventDefault();
    refuse(false);
  };

  return (
    <dialog
      ref={dialog}
      role="alertdialog"
      className="confirmation"
      aria-labelledby={titleId}
      aria-describedby={bodyId}
      onCancel={onCancel}
      onClose={reopen}
    >
      <CountdownCore remaining={remaining} total={request.expiresInSeconds} />
      <div className="confirmation__panel">
        <h2 id={titleId} className="confirmation__title">
          {t("confirmation.dialog.title")}
        </h2>
        <div id={bodyId}>
          <p className="confirmation__action">{t(request.action)}</p>
          <p className={`confirmation__risk confirmation__risk--${request.risk}`}>
            {t(`confirmation.risk.${request.risk}`)}
          </p>
          <RequestText request={request} />
        </div>
        <p className="confirmation__expiry">{expiryText(remaining)}</p>
        <MicrophoneNotice />
        <FormError error={answer.error} />
        <Answers rejectRef={reject} onAnswer={answer.run} approveReady={approveReady} />
      </div>
    </dialog>
  );
}

interface CountdownCoreProps {
  readonly remaining: number;
  readonly total: number;
}

/** Le délai restant, sur l'anneau du noyau ; il est aussi écrit sous la demande. */
function CountdownCore({ remaining, total }: CountdownCoreProps) {
  return (
    <NexusCore
      state="confirming"
      gauge={remaining / total}
      label={t("core.countdown.value", { seconds: String(remaining) })}
      caption={t("core.countdown.caption")}
      className="confirmation__core"
    />
  );
}

function expiryText(remaining: number): string {
  // À 0, le refus vient du cœur, qui ferme la demande : la boîte attend son annonce.
  if (remaining === 0) return t("confirmation.dialog.expiring");
  return t("confirmation.dialog.expires", { seconds: String(remaining) });
}

/** Vrai après `delay` millisecondes sans frappe, comptées depuis que la fenêtre a le clavier. */
function useQuietDelay(delay: number): boolean {
  const [passed, setPassed] = useState(false);
  useEffect(() => {
    if (passed) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const restart = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        setPassed(true);
      }, delay);
    };
    restart();
    window.addEventListener("keydown", restart, true);
    window.addEventListener("focus", restart);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", restart, true);
      window.removeEventListener("focus", restart);
    };
  }, [delay, passed]);
  return passed;
}

interface AnswersProps {
  readonly rejectRef: RefObject<HTMLButtonElement | null>;
  readonly onAnswer: (approved: boolean) => void;
  readonly approveReady: boolean;
}

function Answers({ rejectRef, onAnswer, approveReady }: AnswersProps) {
  return (
    <div className="confirmation__actions">
      <button
        ref={rejectRef}
        type="button"
        className="button button--quiet"
        onClick={() => {
          onAnswer(false);
        }}
      >
        {t("confirmation.dialog.reject")}
      </button>
      <button
        type="button"
        className="button"
        disabled={!approveReady}
        onClick={() => {
          onAnswer(true);
        }}
      >
        {t("confirmation.dialog.approve")}
      </button>
    </div>
  );
}

/** Ce que contient le détail, quand ce n'est pas simplement l'élément concerné. */
const DETAIL_LABELS: Readonly<Partial<Record<ConfirmationAction, TranslationKey>>> = {
  "tools.files.createFile": "confirmation.dialog.content",
  "tools.files.move": "confirmation.dialog.destination",
  "tools.files.moveFolder": "confirmation.dialog.destination",
  "tools.files.append": "confirmation.dialog.added",
  "tools.control.use": "confirmation.dialog.task",
  "tools.control.extend": "confirmation.dialog.task",
  "tools.control.visit": "confirmation.dialog.site",
  "tools.control.click": "confirmation.dialog.detail",
  "tools.control.scroll": "confirmation.dialog.detail",
  "tools.control.press": "confirmation.dialog.key",
  "tools.control.write": "confirmation.dialog.written",
};

/** Une tâche dans une application montre où elle agit, et ce que NEXUS y a déjà écrit. */
function contextLabels(action: ConfirmationAction): Record<"place" | "replaced", TranslationKey> {
  return action.startsWith("tools.control.")
    ? { place: "confirmation.dialog.application", replaced: "confirmation.dialog.alreadyWritten" }
    : { place: "confirmation.dialog.place", replaced: "confirmation.dialog.replaced" };
}

/**
 * Texte concerné. L'emplacement et le texte remplacé s'affichent à part, pour que le nouveau texte
 * ne s'y fasse pas passer.
 */
function RequestText({ request }: { readonly request: ConfirmationRequest }) {
  const { action, place, replaced, detail } = request;
  const labels = contextLabels(action);
  const usual =
    replaced === undefined ? "confirmation.dialog.detail" : "confirmation.dialog.newText";
  return (
    <>
      {place !== undefined && <Quote label={labels.place} text={place} />}
      {replaced !== undefined && <Quote label={labels.replaced} text={replaced} />}
      <Quote label={DETAIL_LABELS[action] ?? usual} text={detail} />
    </>
  );
}

interface QuoteProps {
  readonly label: TranslationKey;
  readonly text: string;
}

/** Au-delà, le texte dépasse sans doute de son cadre : la suite pourrait passer inaperçue. */
const VISIBLE_LINES = 8;
const VISIBLE_CHARACTERS = 500;

function Quote({ label, text }: QuoteProps) {
  const lines = text.split("\n").length;
  const isLong = lines > VISIBLE_LINES || text.length > VISIBLE_CHARACTERS;
  return (
    <div className="confirmation__quote">
      <p className="confirmation__label">{t(label)}</p>
      {isLong && (
        <p className="confirmation__label">
          {t("confirmation.dialog.length", {
            lines: String(lines),
            characters: String(text.length),
          })}
        </p>
      )}
      <p className="confirmation__text">{text === "" ? t("confirmation.dialog.empty") : text}</p>
    </div>
  );
}
