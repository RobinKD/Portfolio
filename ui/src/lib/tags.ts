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

/** On one line and without hidden characters, except those that join letters or pictures. */
export const nameOf = (text: string) =>
  text
    .replace(/\s+/g, " ")
    .replace(/(?![\u200c\u200d])[\p{Cc}\p{Cf}]/gu, "")
    .replace(/ +/g, " ")
    .trim();

/** Whether nothing of it would be visible. */
export const isBlank = (text: string) =>
  /^[ \u200c\u200d]*$/.test(nameOf(text));

/** Two names with the same key are the same tag, as in the core. */
export const keyOf = (name: string) =>
  nameOf(name).toLowerCase().normalize("NFC");

export const tagNamed = (name: string) =>
  entities.tags.find((tag) => keyOf(tag.name) === keyOf(name));

export const tagName = (id: string) =>
  isolated(entities.tags.find((tag) => tag.id === id)?.name ?? "?");

export const tagsOf = (kind: Tagged, id: string): string[] =>
  entities.tagged[`${kind}s`][id] ?? [];

/** The first ones, for a row. */
export function tagNames(kind: Tagged, id: string): string {
  const own = new Set(tagsOf(kind, id));
  if (own.size === 0) return "";
  // Once through all tags, which are in the same order, and not once for each.
  const tags = entities.tags.filter((tag) => own.has(tag.id));
  return firstOf(tags.map(({ name }) => isolated(name)));
}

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
