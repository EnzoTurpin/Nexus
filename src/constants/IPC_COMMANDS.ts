/** Noms des commandes exposées par le cœur Rust (src-tauri/src/commands/). */
export const IPC_COMMANDS = {
  appVersion: "app_version",
  listProfiles: "list_profiles",
  createProfile: "create_profile",
  unlockProfile: "unlock_profile",
  lockProfile: "lock_profile",
  activeProfile: "active_profile",
  profileSettings: "profile_settings",
  updateProfileSettings: "update_profile_settings",
  setPin: "set_pin",
  clearPin: "clear_pin",
  resetPin: "reset_pin",
  sendMessage: "send_message",
  cancelTurn: "cancel_turn",
  answerConfirmation: "answer_confirmation",
  newConversation: "new_conversation",
  apiKeyStatus: "api_key_status",
  setApiKey: "set_api_key",
  deleteApiKey: "delete_api_key",
  autostartStatus: "autostart_status",
  setAutostart: "set_autostart",
  conversationHistory: "conversation_history",
  monthlyUsage: "monthly_usage",
  emergencyShortcutStatus: "emergency_shortcut_status",
} as const;

export type IpcCommand = (typeof IPC_COMMANDS)[keyof typeof IPC_COMMANDS];
