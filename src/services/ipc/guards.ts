// Gardes élémentaires pour valider les réponses du cœur Rust à l'exécution.

export type Guard<T> = (value: unknown) => value is T;

export function isRecord(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function isString(value: unknown): value is string {
  return typeof value === "string";
}

export function isBoolean(value: unknown): value is boolean {
  return typeof value === "boolean";
}

export function isNull(value: unknown): value is null {
  return value === null;
}

/** Entier positif ou nul, dans la plage exacte d'un nombre JavaScript. */
export function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function isOneOf<T extends string>(values: readonly T[]): Guard<T> {
  return (value: unknown): value is T => values.some((allowed) => allowed === value);
}

export function isArrayOf<T>(guard: Guard<T>): Guard<readonly T[]> {
  return (value: unknown): value is readonly T[] => Array.isArray(value) && value.every(guard);
}

export function isOptional<T>(guard: Guard<T>): Guard<T | undefined> {
  return (value: unknown): value is T | undefined => value === undefined || guard(value);
}

export function isNullable<T>(guard: Guard<T>): Guard<T | null> {
  return (value: unknown): value is T | null => value === null || guard(value);
}

/** Objet dont chaque champ listé passe sa garde ; les champs en plus sont tolérés. */
export function hasFields(
  value: unknown,
  fields: Readonly<Record<string, Guard<unknown>>>,
): value is Readonly<Record<string, unknown>> {
  return isRecord(value) && Object.entries(fields).every(([name, guard]) => guard(value[name]));
}
