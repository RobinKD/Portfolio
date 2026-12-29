/** What a form changes of the tags and the note of its record. */
import { api, newId, type Noted, type Tag, type Tagged } from "./api";
import { FormError, isAppError } from "./errors";
import { entities } from "./state.svelte";
import { isBlank, keyOf, lengthOf, nameOf, tagNamed, tagsOf } from "./tags";

/** The core refuses more. */
const MAX_NAME = 60;
const MAX_PER_RECORD = 100;
export const MAX_NOTE = 2_000;

type Part = "tags" | "note";

/** The record of a form is saved, but not everything that comes with it. */
export class PartlySaved extends Error {
  readonly code = "partly_saved";
  constructor(
    readonly record: Tagged | Noted,
    readonly missing: Part[],
    /** Why, if it is worth telling. */
    readonly reason: unknown,
  ) {
    super("partly_saved");
  }
}

interface Draft {
  save: (id: string) => Promise<void>;
}

/**
 * Saves the tags and the note of a record that is saved already. Returns what to throw once
 * everything is read again: the record is there, whatever happens to them.
 */
export async function saveParts(
  record: Tagged | Noted,
  id: string,
  parts: Partial<Record<Part, Draft>>,
): Promise<PartlySaved | null> {
  const missing: Part[] = [];
  let reason: unknown = null;
  for (const part of ["note", "tags"] as const) {
    try {
      await parts[part]?.save(id);
    } catch (error) {
      missing.push(part);
      // Its text says that nothing was changed.
      if (isAppError(error) && error.code !== "database") reason = error;
    }
  }
  return missing.length > 0 ? new PartlySaved(record, missing, reason) : null;
}

/** The note of an account or an asset in its form. */
export class NoteDraft {
  readonly #kind: Noted;
  /** `null` once nobody knows. */
  #saved: string | null;
  text: string = $state("");
  readonly length = $derived(lengthOf(this.text.trim()));

  constructor(kind: Noted, id: string) {
    this.#kind = kind;
    this.#saved = this.text = entities.notes[`${kind}s`][id] ?? "";
  }

  /** To call before the record is saved. */
  check(): void {
    if (this.length > MAX_NOTE) throw new FormError("note_too_long");
  }

  async save(id: string): Promise<void> {
    const { text } = this;
    if (text === this.#saved) return;
    this.#saved = null;
    await api.setNote(this.#kind, id, text);
    this.#saved = text;
  }
}

/** The tags of a record in its form. A new one is only created with the record. */
export class TagDraft {
  readonly #kind: Tagged;
  /** Those the user started from. */
  #known: string[];
  /** `null` once nobody knows. */
  #saved: string | null = $state(null);
  /** Typed, but not chosen yet. */
  text: string = $state("");
  chosen: (Tag & { isNew: boolean })[] = $state.raw([]);
  readonly isChanged = $derived(this.#key() !== this.#saved);

  constructor(kind: Tagged, id: string) {
    this.#kind = kind;
    const known = tagsOf(kind, id);
    this.chosen = entities.tags
      .filter((tag) => known.includes(tag.id))
      .map(({ id, name }) => ({ id, name, isNew: false }));
    this.#known = this.chosen.map(({ id }) => id);
    this.#saved = this.#key();
  }

  #key(): string {
    return JSON.stringify(this.chosen.map(({ id }) => id).sort());
  }

  has(name: string): boolean {
    return this.chosen.some((tag) => keyOf(tag.name) === keyOf(name));
  }

  /** Whether this text would be a new tag. */
  isNew(text: string): boolean {
    return !isBlank(text) && !this.has(text) && !tagNamed(text);
  }

  choose({ id, name }: Tag, isNew = false): void {
    const isChosen = this.chosen.some((tag) => tag.id === id);
    if (!isChosen && this.chosen.length >= MAX_PER_RECORD)
      throw new FormError("too_many_tags");
    this.text = "";
    if (isChosen) return;
    this.chosen = [...this.chosen, { id, name, isNew }];
  }

  /** Chooses what is typed, also before the record is saved. Refuses a name that cannot be one. */
  add(): void {
    const name = nameOf(this.text);
    const known = tagNamed(name);
    if (known) this.choose(known);
    else if (this.isNew(name)) {
      if (lengthOf(name) > MAX_NAME || name.includes(";"))
        throw new FormError("invalid_tag");
      this.choose({ id: newId(), name }, true);
    } else this.text = "";
  }

  remove(id: string): void {
    this.chosen = this.chosen.filter((tag) => tag.id !== id);
  }

  async save(id: string): Promise<void> {
    if (!this.isChanged) return;
    const key = this.#key();
    this.#saved = null;
    const ids: string[] = [];
    for (const tag of this.chosen) {
      // Another device or a first try can have created it meanwhile.
      const known = tag.isNew ? tagNamed(tag.name) : undefined;
      if (tag.isNew && !known)
        await api.saveTag({ id: tag.id, name: tag.name }, true);
      ids.push(known?.id ?? tag.id);
    }
    await api.setTags(this.#kind, id, this.#known, ids);
    this.#known = ids;
    this.#saved = key;
  }
}
