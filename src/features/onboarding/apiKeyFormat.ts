// Format d'une clé d'API vérifié par le cœur (`crates/nexus-session/src/api_key.rs`) ; l'interface
// le vérifie aussi pour garder la saisie quand elle est manifestement fausse.

const PREFIX = "sk-ant-";
const MIN_LENGTH = 20;
const MAX_LENGTH = 256;
const PRINTABLE_ASCII = /^[\x21-\x7e]+$/;

export function isApiKeyFormat(key: string): boolean {
  const trimmed = key.trim();
  return (
    trimmed.startsWith(PREFIX) &&
    trimmed.length >= MIN_LENGTH &&
    trimmed.length <= MAX_LENGTH &&
    PRINTABLE_ASCII.test(trimmed)
  );
}
