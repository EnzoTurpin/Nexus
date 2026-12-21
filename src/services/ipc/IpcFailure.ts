import { IPC_ERROR_CODES } from "../../constants/IPC_VALUES";
import type { IpcError, IpcErrorCode } from "../../types/Ipc.types";
import { hasFields, isCount, isOneOf, isOptional } from "./guards";

interface IpcFailureDetails {
  readonly retryAfterSeconds?: number | undefined;
  readonly status?: number | undefined;
}

/**
 * Échec d'une commande du cœur Rust, réduit à son code stable (ADR-0014). Le message technique
 * ne s'affiche jamais : l'interface traduit le code avec `errorMessage`.
 */
export class IpcFailure extends Error {
  readonly code: IpcErrorCode;
  readonly retryAfterSeconds: number | undefined;
  readonly status: number | undefined;

  constructor(code: IpcErrorCode, details: IpcFailureDetails = {}) {
    super(`échec IPC ${code}`);
    this.name = "IpcFailure";
    this.code = code;
    this.retryAfterSeconds = details.retryAfterSeconds;
    this.status = details.status;
  }
}

function isIpcError(value: unknown): value is IpcError {
  return hasFields(value, {
    code: isOneOf(IPC_ERROR_CODES),
    retryAfterSeconds: isOptional(isCount),
    status: isOptional(isCount),
  });
}

/** Ramène tout rejet à un `IpcFailure` ; ce qui n'a pas la forme du contrat devient `INTERNAL`. */
export function toIpcFailure(error: unknown): IpcFailure {
  if (error instanceof IpcFailure) return error;
  if (!isIpcError(error)) return new IpcFailure("INTERNAL");
  return new IpcFailure(error.code, {
    retryAfterSeconds: error.retryAfterSeconds,
    status: error.status,
  });
}
