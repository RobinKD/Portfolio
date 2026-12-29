/** What the filters of the transactions look at. */
import type { Income, Transaction } from "./api";
import { entities } from "./state.svelte";
import { folded, tagsOf } from "./tags";

/** An operation with what a search looks at, ready once for all searches. */
export type Searchable<T> = T & { text: string; tags: ReadonlySet<string> };

/** The tags of an asset count for its operations too. */
export function searchable<T extends object>(
  shown: T,
  kind: "transaction" | "income",
  { id, asset, note }: Transaction | Income,
  names: ReadonlyMap<string, string>,
): Searchable<T> {
  return {
    ...shown,
    text: folded(`${names.get(asset ?? "") ?? ""}\n${note ?? ""}`),
    tags: new Set([
      ...tagsOf(kind, id),
      ...(asset === null ? [] : tagsOf("asset", asset)),
    ]),
  };
}

/** The name and the symbol of each asset. */
export const searchedNames = (): ReadonlyMap<string, string> =>
  new Map(
    entities.assets.map(({ id, name, symbol }) => [
      id,
      `${name}\n${symbol ?? ""}`,
    ]),
  );
