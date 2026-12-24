import type { TranslationKey } from "../../i18n/fr";
import { LOCALE, TIME_ZONE } from "../../i18n/locale";
import { t } from "../../i18n/translate";
import type { WindowGesture } from "../../types/Ipc.types";
import type { Activity } from "./conversationReducer";

const TIME_FORMAT = new Intl.DateTimeFormat(LOCALE, {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: TIME_ZONE,
});

const TOOL_LABELS: Readonly<Record<string, TranslationKey>> = {
  remember: "conversation.activity.remember",
  search_memories: "conversation.activity.searchMemories",
  update_memory: "conversation.activity.updateMemory",
  forget_memory: "conversation.activity.forgetMemory",
  create_note: "conversation.activity.createNote",
  search_notes: "conversation.activity.searchNotes",
  update_note: "conversation.activity.updateNote",
  delete_note: "conversation.activity.deleteNote",
  add_task: "conversation.activity.addTask",
  list_tasks: "conversation.activity.listTasks",
  set_task_done: "conversation.activity.setTaskDone",
  update_task: "conversation.activity.updateTask",
  delete_task: "conversation.activity.deleteTask",
  set_reminder: "conversation.activity.setReminder",
  list_reminders: "conversation.activity.listReminders",
  cancel_reminder: "conversation.activity.cancelReminder",
  search_applications: "conversation.activity.searchApplications",
  open_application: "conversation.activity.openApplication",
  list_folder: "conversation.activity.listFolder",
  search_files: "conversation.activity.searchFiles",
  read_file: "conversation.activity.readFile",
  create_folder: "conversation.activity.createFolder",
  create_file: "conversation.activity.createFile",
  move_item: "conversation.activity.moveItem",
  edit_file: "conversation.activity.editFile",
  trash_item: "conversation.activity.trashItem",
  search_web: "conversation.activity.searchWeb",
  read_web_page: "conversation.activity.readWebPage",
  look_at_screen: "conversation.activity.lookAtScreen",
  use_application: "conversation.activity.useApplication",
};

const GESTURE_LABELS = {
  click: "conversation.acting.click",
  scroll: "conversation.acting.scroll",
  press: "conversation.acting.press",
  write: "conversation.acting.write",
} as const satisfies Record<WindowGesture, TranslationKey>;

/** Date et heure d'un message, ou rien si l'instant est absent ou illisible. */
export function entryTime(at: string | null): string | null {
  if (at === null) return null;
  const instant = new Date(at);
  return Number.isNaN(instant.getTime()) ? null : TIME_FORMAT.format(instant);
}

/** Ce que fait NEXUS avant que le texte de sa réponse arrive. */
export function activityText(activity: Activity | null): string {
  if (activity === null) return t("conversation.activity.thinking");
  if (activity.kind === "compacting") return t("conversation.activity.compacting");
  if (activity.kind === "confirmation") return t("conversation.activity.confirmation");
  if (activity.kind === "acting") {
    return t(GESTURE_LABELS[activity.gesture], { application: activity.application });
  }
  return t(TOOL_LABELS[activity.tool] ?? "conversation.activity.tool");
}
