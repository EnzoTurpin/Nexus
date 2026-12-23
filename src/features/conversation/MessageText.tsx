import type { ReactNode } from "react";

import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { openLink } from "../../services/linkService";
import { type Block, type ListItem, markdownBlocks } from "./markdownBlocks";
import { type Inline, markdownInline } from "./markdownInline";

interface MessageTextProps {
  readonly text: string;
  /** Faux tant que la réponse s'écrit : une adresse incomplète ne s'ouvre pas. */
  readonly hasLinks?: boolean;
}

type OpenLink = ((address: string) => void) | null;

/**
 * Réponse de NEXUS, mise en forme d'après son Markdown et avec ses adresses cliquables. Le texte ne
 * devient jamais du HTML, et sans balise `a` l'adresse ne se charge jamais dans la fenêtre de
 * NEXUS : le cœur n'ouvre que celles trouvées par une recherche.
 */
export function MessageText({ text, hasLinks = true }: MessageTextProps) {
  const { run, error } = useAsyncAction(openLink);
  const open = hasLinks ? run : null;
  return (
    <>
      <div className="message__body">
        {markdownBlocks(text).map((block, index) => (
          <MessageBlock key={index} block={block} open={open} />
        ))}
      </div>
      <FormError error={error} />
    </>
  );
}

function MessageBlock({ block, open }: { readonly block: Block; readonly open: OpenLink }) {
  switch (block.kind) {
    case "rule":
      return <hr className="message__rule" />;
    case "code":
      return (
        <pre className="message__code">
          <code>{block.text}</code>
        </pre>
      );
    case "list":
      return <MessageList items={block.items} open={open} />;
    case "heading":
      return (
        <p role="heading" aria-level={3} className="message__heading">
          {inline(markdownInline(block.text), open)}
        </p>
      );
    case "paragraph":
      return <p className="message__text">{inline(markdownInline(block.text), open)}</p>;
  }
}

interface MessageListProps {
  readonly items: readonly ListItem[];
  readonly open: OpenLink;
}

/** Les puces et les numéros sont du texte : une même liste peut mêler les deux. */
function MessageList({ items, open }: MessageListProps) {
  return (
    <ul className="message__list">
      {items.map((item, index) => (
        <li key={index} className="message__item">
          <span className="message__marker">
            {item.number === null ? "•" : `${String(item.number)}.`}
          </span>
          <div>
            <span className="message__text">{inline(markdownInline(item.text), open)}</span>
            {item.children.length === 0 ? null : <MessageList items={item.children} open={open} />}
          </div>
        </li>
      ))}
    </ul>
  );
}

function inline(parts: readonly Inline[], open: OpenLink): ReactNode {
  return parts.map((part, index) => {
    switch (part.kind) {
      case "strong":
        return <strong key={index}>{inline(part.parts, open)}</strong>;
      case "emphasis":
        return <em key={index}>{inline(part.parts, open)}</em>;
      case "code":
        return <code key={index}>{part.text}</code>;
      case "link":
        return open === null ? part.text : <Address key={index} address={part.text} open={open} />;
      case "text":
        return part.text;
    }
  });
}

interface AddressProps {
  readonly address: string;
  readonly open: (address: string) => void;
}

/** `dir` isole l'adresse : un caractère de sens d'écriture dans le titre ne peut pas la renverser. */
function Address({ address, open }: AddressProps) {
  return (
    <span
      role="link"
      dir="ltr"
      tabIndex={0}
      className="message__link"
      onClick={() => {
        open(address);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") open(address);
      }}
    >
      {address}
    </span>
  );
}
