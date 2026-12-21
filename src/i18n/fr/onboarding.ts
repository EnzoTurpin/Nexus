/** Premier lancement : saisie de la clé d'API (ADR-0014, décision D12). */
export const onboarding = {
  "onboarding.apiKey.title": "Clé d'API Anthropic",
  "onboarding.apiKey.intro":
    "NEXUS parle à Claude avec ta clé d'API. Elle est rangée dans le Gestionnaire d'identifiants Windows et sert à tous les profils.",
  "onboarding.apiKey.label": "Clé d'API",
  "onboarding.apiKey.hint": "Elle commence par sk-ant-. Tu la trouves dans la console Anthropic.",
  "onboarding.apiKey.submit": "Enregistrer la clé",
  "onboarding.apiKey.submitting": "Enregistrement…",
  "onboarding.apiKey.later": "Plus tard",
  "onboarding.apiKey.laterHint":
    "Sans clé, tu peux déjà créer ton profil : NEXUS te la redemandera au premier message.",
} as const;
