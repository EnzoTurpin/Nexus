/** Valeur chargée de façon asynchrone, par exemple auprès du cœur Rust. */
export type AsyncValue<T> =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly value: T }
  | { readonly status: "error"; readonly error: unknown };
