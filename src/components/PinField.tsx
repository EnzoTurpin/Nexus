import type { Ref } from "react";

import { PIN_MAX_LENGTH } from "../constants/PIN";
import { TextField } from "./TextField";

interface PinFieldProps {
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly hint?: string;
  readonly error?: string | null;
  readonly disabled?: boolean;
  readonly inputRef?: Ref<HTMLInputElement>;
}

/**
 * Saisie d'un code PIN : masquée, pavé numérique, jamais mémorisée par la webview. La valeur
 * reste dans l'état du formulaire qui l'affiche, vidée après l'envoi.
 */
export function PinField(props: PinFieldProps) {
  return (
    <TextField
      {...props}
      type="password"
      inputMode="numeric"
      autoComplete="off"
      maxLength={PIN_MAX_LENGTH}
    />
  );
}
