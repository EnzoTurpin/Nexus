import { t } from "../../i18n/translate";
import { fetchVoiceStatus } from "../../services/voiceService";
import { LoadedSection } from "./LoadedSection";
import { SETTINGS_SECTIONS } from "./settingsSections";
import { VoiceForm } from "./VoiceForm";

/** Section de la voix du profil (ADR-0020). */
export function VoiceSettings({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.voice}
      title={t("voice.settings.title")}
      note={t("voice.settings.note")}
      loading={t("voice.settings.loading")}
      retry={t("voice.settings.retry")}
      load={fetchVoiceStatus}
    >
      {(status, titleId) => <VoiceForm initial={status} hasPin={hasPin} labelledBy={titleId} />}
    </LoadedSection>
  );
}
