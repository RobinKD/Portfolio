/** Pairing and synchronisation with the other devices of the user. */
import { api, type Merge, type SyncState } from "./api";
import { reload } from "./state.svelte";
import { update } from "./update.svelte";

interface Sync {
  /** `null` in the demo. */
  state: SyncState | null;
  /** What the last synchronisation changed here, once it is on screen. */
  received: { number: number; merge: Merge | null } | null;
  /** Number of the last synchronisation whose result the user closed. */
  dismissed: number;
  /** Why the last button did nothing. */
  failure: unknown;
}

export const sync: Sync = $state({
  state: null,
  received: null,
  dismissed: 0,
  failure: null,
});

/** Number of the last synchronisation whose changes were read. */
let read = 0;

/** Starts to follow the state. Nothing listens on the network before a device is paired. */
export function followSync(): void {
  api
    .watchSync((state) => {
      const { last } = state;
      // One that ended since tells more than a button that did nothing.
      if (last !== null && last.number !== sync.state?.last?.number)
        sync.failure = null;
      sync.state = state;
      if (last === null || last.merge === null || last.number === read) return;
      read = last.number;
      void show(last.number, last.merge);
    })
    .catch((error: unknown) => (sync.failure = error));
}

/** Shows the changes everywhere. Forms keep what is typed in them. */
async function show(number: number, id: number): Promise<void> {
  // Another synchronisation may already have replaced it.
  const merge = await api.receivedMerge(id).catch(() => null);
  await reload().catch(() => undefined);
  update.merged += 1;
  sync.received = { number, merge };
}

/** Synchronises with this device. A failure is shown, never thrown. */
export async function startSync(id: string): Promise<void> {
  sync.failure = null;
  try {
    await api.startSync(id);
  } catch (error) {
    sync.failure = error;
  }
}

/**
 * Whether the text of a QR code can come from this application, in any version. The commands check
 * the rest, as for a typed code.
 */
export const canBeOurs = (text: string): boolean => /^PORTFOLIO\d+:/.test(text);

/** Closes the result of the last synchronisation. */
export function dismissSync(): void {
  sync.dismissed = sync.state?.last?.number ?? 0;
  sync.failure = null;
}
