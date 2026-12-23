import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { openLink } from "../../services/linkService";
import { linkParts } from "./linkParts";

/**
 * Réponse de NEXUS, avec ses adresses cliquables. Sans balise `a` : l'adresse ne se charge
 * jamais dans la fenêtre de NEXUS, et le cœur n'ouvre que celles trouvées par une recherche.
 */
export function MessageText({ text }: { readonly text: string }) {
  const { run, error } = useAsyncAction(openLink);
  return (
    <>
      <p className="message__text">
        {linkParts(text).map((part, index) =>
          part.isLink ? (
            <span
              key={index}
              role="link"
              tabIndex={0}
              className="message__link"
              onClick={() => {
                run(part.text);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") run(part.text);
              }}
            >
              {part.text}
            </span>
          ) : (
            part.text
          ),
        )}
      </p>
      <FormError error={error} />
    </>
  );
}
