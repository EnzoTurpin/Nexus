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
      return (
        <ul className="message__list">
          {block.items.map((item, index) => (
            <MessageItem key={index} item={item} open={open} />
          ))}
        </ul>
      );
    case "heading":
    case "paragraph":
      return (
        <p className={block.kind === "heading" ? "message__heading" : "message__text"}>
          {inline(markdownInline(block.text), open)}
        </p>
      );
  }
}

function MessageItem({ item, open }: { readonly item: ListItem; readonly open: OpenLink }) {
  return (
    <li className={`message__item message__item--depth-${String(item.depth)}`}>
      <span className="message__marker">
        {item.number === null ? "•" : `${String(item.number)}.`}
      </span>
      <span className="message__text">{inline(markdownInline(item.text), open)}</span>
    </li>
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

function Address({ address, open }: AddressProps) {
  return (
    <span
      role="link"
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
