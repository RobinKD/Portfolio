/** Changes that later sales block. */
import { api, type Blockers, type Change } from "./api";
import { isAppError } from "./errors";

/** What blocks a refused change, or `null` if there is nothing to propose. */
export async function blockersOf(
  change: Change,
  refusal: unknown,
): Promise<Blockers | null> {
  if (!isAppError(refusal) || refusal.code !== "oversell") return null;
  const blockers = await api.blockers(change, []);
  return blockers.own === null && blockers.sales.length === 0 ? null : blockers;
}
