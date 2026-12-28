/** Tells what the user entered in a form from what the application filled in. */

type Field = HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement;

interface Entry {
  /** What the application put there last. */
  original: string;
  /** What the user left there last. */
  entered: string;
}

/** A search finds what a form then holds: its text is nothing to save. */
const isField = (target: unknown): target is Field =>
  (target instanceof HTMLInputElement && target.type !== "search") ||
  target instanceof HTMLSelectElement ||
  target instanceof HTMLTextAreaElement;

const content = (field: Field) =>
  field instanceof HTMLInputElement && /^(checkbox|radio)$/.test(field.type)
    ? String(field.checked)
    : field.value;

/** Follows the fields of this form, also those that appear later. */
export function followInput(form: HTMLElement) {
  const entries = new Map<Field, Entry>();

  function remember(field: Field) {
    const now = content(field);
    // The application changed it since: that is what the user now starts from.
    if (entries.get(field)?.entered !== now)
      entries.set(field, { original: now, entered: now });
  }

  function onbefore({ target }: Event) {
    if (isField(target)) remember(target);
  }

  function onafter({ target }: Event) {
    if (!isField(target)) return;
    const entered = content(target);
    const entry = entries.get(target);
    if (entry) entry.entered = entered;
    else entries.set(target, { original: "", entered });
  }

  form.addEventListener("focusin", onbefore);
  form.addEventListener("beforeinput", onbefore);
  form.addEventListener("input", onafter);
  form.addEventListener("change", onafter);

  return {
    /** To call once the application has filled in the form. */
    start: () => {
      for (const field of form.querySelectorAll("input, select, textarea"))
        if (isField(field)) remember(field);
    },
    /** Whether a field holds something else than before the user changed it. */
    isChanged: () =>
      [...entries].some(
        ([field, { original, entered }]) =>
          // A date or a time without all its parts reads as an empty field.
          field.validity.badInput ||
          (entered !== original && entered === content(field)),
      ),
  };
}
