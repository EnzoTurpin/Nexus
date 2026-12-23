import { t } from "../i18n/translate";
import { useAppContext } from "./AppContext";
import "./microphoneNotice.css";

/** Témoin du micro pour les boîtes modales, dont le fond cache celui de la conversation. */
export function MicrophoneNotice() {
  const { microphoneOpen } = useAppContext().state;
  // La zone existe avant son texte : un lecteur d'écran n'annonce que ce qui y change.
  return (
    <div role="status">
      {microphoneOpen ? <p className="microphone-notice">{t("voice.state.listening")}</p> : null}
    </div>
  );
}
