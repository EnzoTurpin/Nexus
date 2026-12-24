import { useEffect, useMemo, useRef } from "react";

import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import { type TextPart, textChanges } from "./textChanges";

interface ConfirmationQuoteProps {
  readonly label: TranslationKey;
  readonly text: string;
  /** Texte à comparer : ce qui n'y est pas est surligné. */
  readonly other?: string | undefined;
}

/** Au-delà, le texte dépasse sans doute de son cadre : la suite pourrait passer inaperçue. */
const VISIBLE_LINES = 8;
const VISIBLE_CHARACTERS = 500;

/** Texte d'une demande d'accord, sous son nom, avec ce qui y change. */
export function ConfirmationQuote({ label, text, other }: ConfirmationQuoteProps) {
  const lines = text.split("\n").length;
  const isLong = lines > VISIBLE_LINES || text.length > VISIBLE_CHARACTERS;
  // Le compte à rebours redessine la boîte chaque seconde : la comparaison ne se refait pas.
  const parts = useMemo(
    () => (other === undefined ? [{ text, changed: false }] : textChanges(text, other)),
    [text, other],
  );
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
      <Changes parts={parts} />
      {text === "" ? (
        <p className="confirmation__text">{t("confirmation.dialog.empty")}</p>
      ) : (
        <QuotedText parts={parts} />
      )}
    </div>
  );
}

interface PartsProps {
  readonly parts: readonly TextPart[];
}

/** Nombre de passages changés, et leur texte pour un lecteur d'écran, qui n'annonce pas le surlignage. */
function Changes({ parts }: PartsProps) {
  const passages = parts.filter((part) => part.changed).map((part) => part.text);
  if (passages.length === 0) return null;
  const isRewritten = passages.length === parts.length;
  const names = passages.map((passage) =>
    isBlank(passage)
      ? t("confirmation.dialog.blank")
      : t("confirmation.dialog.passage", { text: passage }),
  );
  return (
    <>
      <p className="confirmation__label">{summary(passages.length, isRewritten)}</p>
      {isRewritten ? null : (
        <p className="visually-hidden">{names.join(t("confirmation.dialog.separator"))}</p>
      )}
    </>
  );
}

function summary(count: number, isRewritten: boolean): string {
  if (isRewritten) return t("confirmation.dialog.rewritten");
  if (count === 1) return t("confirmation.dialog.oneChange");
  return t("confirmation.dialog.changes", { count: String(count) });
}

function isBlank(text: string): boolean {
  return text.trim() === "";
}

/** Texte en entier ; s'il est long, il s'ouvre sur le premier passage changé. */
function QuotedText({ parts }: PartsProps) {
  const frame = useRef<HTMLParagraphElement>(null);

  useEffect(() => {
    // La boîte s'ouvre après cet effet : avant, rien n'a encore de position.
    const opened = requestAnimationFrame(() => {
      const mark = frame.current?.querySelector("mark");
      if (frame.current === null || mark === null || mark === undefined) return;
      frame.current.scrollTop = mark.offsetTop - frame.current.clientHeight / 3;
    });
    return () => {
      cancelAnimationFrame(opened);
    };
  }, [parts]);

  return (
    <p ref={frame} className="confirmation__text">
      {parts.map((part, rank) =>
        part.changed ? (
          <mark key={rank} className={markClass(part.text)}>
            {part.text}
          </mark>
        ) : (
          part.text
        ),
      )}
    </p>
  );
}

/** Un blanc changé n'a pas de largeur visible : le style lui ajoute un signe. */
function markClass(text: string): string {
  if (!isBlank(text)) return "confirmation__changed";
  const sign = text.includes("\n") ? "break" : "space";
  return `confirmation__changed confirmation__changed--${sign}`;
}
