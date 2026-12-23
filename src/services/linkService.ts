import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import { call } from "./ipc/call";
import { isNull } from "./ipc/guards";

/** Ouvre dans le navigateur une adresse trouvée par une recherche de la conversation. */
export async function openLink(url: string): Promise<void> {
  await call(IPC_COMMANDS.openLink, isNull, { url });
}
