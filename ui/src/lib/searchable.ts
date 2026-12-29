/** What the filters of the transactions look at. */
import type { Income, Transaction } from "./api";
import { entities } from "./state.svelte";
import { folded, tagsOf } from "./tags";

/** What a search looks at in an operation, ready once for all searches. */
export interface Searchable {
  text: string;
  tags: ReadonlySet<string>;
}

/** The tags of an asset count for its operations too. */
export function searchable(
  kind: "transaction" | "income",
  { id, asset, note }: Transaction | Income,
  names: ReadonlyMap<string, string>,
): Searchable {
  return {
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
