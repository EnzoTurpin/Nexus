/** Conversation du profil ouvert. */
export const conversation = {
  "conversation.history.label": "Conversation en cours",
  "conversation.history.loading": "Chargement de la conversation…",
  "conversation.history.empty": "Aucun message pour l'instant.",
  "conversation.history.retry": "Réessayer",
  "conversation.history.truncated": "Message trop long, coupé ici.",
  "conversation.author.user": "Toi",
  "conversation.author.assistant": "NEXUS",
  "conversation.message.interrupted": "Réponse interrompue.",
  "conversation.activity.thinking": "NEXUS réfléchit…",
  "conversation.activity.compacting": "NEXUS résume la conversation pour garder de la place…",
  "conversation.activity.tool": "NEXUS utilise un outil…",
  "conversation.activity.confirmation": "NEXUS attend ton accord…",
  "conversation.activity.remember": "NEXUS retient un souvenir…",
  "conversation.activity.searchMemories": "NEXUS cherche dans ses souvenirs…",
  "conversation.activity.updateMemory": "NEXUS modifie un souvenir…",
  "conversation.activity.forgetMemory": "NEXUS oublie un souvenir…",
  "conversation.activity.createNote": "NEXUS écrit une note…",
  "conversation.activity.searchNotes": "NEXUS lit tes notes…",
  "conversation.activity.updateNote": "NEXUS modifie une note…",
  "conversation.activity.deleteNote": "NEXUS supprime une note…",
  "conversation.activity.addTask": "NEXUS ajoute une tâche…",
  "conversation.activity.listTasks": "NEXUS lit tes tâches…",
  "conversation.activity.setTaskDone": "NEXUS met à jour une tâche…",
  "conversation.activity.updateTask": "NEXUS modifie une tâche…",
  "conversation.activity.deleteTask": "NEXUS supprime une tâche…",
  "conversation.live.replied": "NEXUS a répondu.",
  "conversation.composer.label": "Ton message",
  "conversation.composer.send": "Envoyer",
  "conversation.composer.stop": "Arrêter",
  "conversation.toolbar.new": "Nouvelle conversation",
  "conversation.notice.budgetAlert": "Le budget mensuel de ce profil est bientôt atteint.",
  "conversation.notice.incomplete":
    "Une partie de la réponse n'a pas pu être lue : elle peut être incomplète.",
  "conversation.notice.restartedCompactionFailed":
    "La conversation devenait trop longue et n'a pas pu être résumée : NEXUS en a commencé une nouvelle.",
  "conversation.notice.restartedHistoryUnreadable":
    "L'historique ne se relisait plus : NEXUS a commencé une nouvelle conversation.",
  "conversation.notice.truncated": "La réponse a atteint sa longueur maximale et s'arrête là.",
  "conversation.notice.refused":
    "Claude a refusé de répondre. Cette conversation est archivée : la suivante repartira de zéro.",
  "conversation.notice.cancelled": "Réponse arrêtée.",
  "conversation.notice.confirmationExpired":
    "La demande de confirmation est restée sans réponse : l'action a été refusée.",
  "conversation.notice.toolLimitReached":
    "NEXUS a atteint la limite d'actions pour un message : demande-lui de continuer si besoin.",
} as const;
