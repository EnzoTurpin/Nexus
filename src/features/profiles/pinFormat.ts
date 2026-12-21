import { PIN_PATTERN } from "../../constants/PIN";

export function isPinFormat(pin: string): boolean {
  return PIN_PATTERN.test(pin);
}
