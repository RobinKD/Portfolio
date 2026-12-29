/** Names of tags, and the records that have them. */
import type { Tagged } from "./api";
import { isolated } from "./format";
import { firstOf } from "./notes";
import { entities } from "./state.svelte";

/** Characters, as the user counts them: a picture is not two. */
export const lengthOf = (text: string) => Array.from(text).length;

/** For a search, where neither case nor accents matter. */
export const folded = (text: string) =>
  text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase();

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
