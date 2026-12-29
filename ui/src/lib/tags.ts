/** Names of tags, and the records that have them. */
import type { Tag, Tagged } from "./api";
import { isolated } from "./format";
import { firstOf } from "./notes";
import { entities } from "./state.svelte";

/** Characters, as the user counts them: a picture is not two. */
export const lengthOf = (text: string) => Array.from(text).length;

/**
 * For a search, where neither case nor accents matter, nor hidden characters: a name copied from the
 * screen has some around it.
 */
export const folded = (text: string) =>
  text
    .normalize("NFKD")
    .replace(/[\p{M}\p{Cf}]/gu, "")
    .toLowerCase();

/** On one line. */
export const nameOf = (text: string) => text.replace(/\s+/g, " ").trim();

/** Two names with the same key are the same tag, as in the core. */
export const keyOf = (name: string) =>
  nameOf(name.replace(/(?![\u200c\u200d])[\p{Cc}\p{Cf}]/gu, ""))
    .normalize("NFC")
    .toLowerCase();

export const tagNamed = (name: string) =>
  entities.tags.find((tag) => keyOf(tag.name) === keyOf(name));

export const tagName = (id: string) =>
  isolated(entities.tags.find((tag) => tag.id === id)?.name ?? "?");

export const tagsOf = (kind: Tagged, id: string): string[] =>
  entities.tagged[`${kind}s`][id] ?? [];

/** The first ones, for a row. */
export const tagNames = (kind: Tagged, id: string) =>
  firstOf(tagsOf(kind, id).map(tagName));

/** The tags that have the name of another one, together, the one to keep first on every device. */
export function sameNamed(): Tag[][] {
  const groups = new Map<string, Tag[]>();
  for (const tag of entities.tags) {
    const key = keyOf(tag.name);
    groups.set(key, [...(groups.get(key) ?? []), tag]);
  }
  return [...groups.values()]
    .filter(({ length }) => length > 1)
    .map((tags) => tags.toSorted((a, b) => (a.id < b.id ? -1 : 1)));
}
