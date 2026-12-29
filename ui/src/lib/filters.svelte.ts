/** What the list and the calendar of the transactions are narrowed to. No figure follows it. */
import type { Operation } from "./calendar";
import { entities } from "./state.svelte";
import { folded } from "./tags";

/** `trades` and `incomes` are several kinds together. */
export type KindFilter = "all" | "trades" | "incomes" | Operation;

const NONE = { text: "", kind: "all" as KindFilter, asset: "", tags: [] };

/** Remembered while the application is open, not after. */
export const filters: {
  text: string;
  kind: KindFilter;
  asset: string;
  /** An operation needs all of them. */
  tags: string[];
} = $state({ ...NONE });

export function clearFilters(): void {
  Object.assign(filters, NONE);
}

/** What is still there of the choices: another device can delete the asset or a tag. */
export const activeFilters = () => ({
  words: folded(filters.text).split(/\s+/).filter(Boolean),
  asset: entities.assets.find(({ id }) => id === filters.asset),
  tags: filters.tags.filter((id) => entities.tags.some((tag) => tag.id === id)),
});
