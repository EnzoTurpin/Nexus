/** Événements globaux émis par le cœur Rust (ADR-0014) ; les tours passent par un canal. */
export const IPC_EVENTS = {
  /** Arrêt d'urgence traité, sans contenu : l'interface ferme ses demandes de confirmation. */
  emergencyStop: "emergency-stop",
} as const;
