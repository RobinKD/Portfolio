import { getContext, setContext } from "svelte";

export interface Latest<T> {
  /** The last answer, to keep its place on the page. `null` before the first, and after an error. */
  readonly value: T | null;
  readonly failure: { error: unknown } | null;
  /** Otherwise the answer is to an earlier question: it must be hidden. */
  readonly isCurrent: boolean;
}

const BEHIND = Symbol("behind");

/** For what is inside the component that calls this, which can be hidden. */
export const waitBehind = (isBehind: () => boolean) =>
  setContext(BEHIND, isBehind);

/**
 * Follows a promise that is replaced when the question changes, whatever the order of the answers.
 * Behind the page of an asset, the last answer stays, and a new question waits for the way back,
 * unless the answer is wanted there too: a row that opened the page must be ready for the keyboard.
 */
export function latest<T>(
  asked: () => Promise<T>,
  { evenBehind = false } = {},
): Latest<T> {
  let settled = $state.raw<{
    from: Promise<T>;
    value: T | null;
    failure: { error: unknown } | null;
  } | null>(null);
  const waits = getContext<(() => boolean) | undefined>(BEHIND);
  const isBehind = () => !evenBehind && (waits?.() ?? false);
  $effect(() => {
    if (isBehind()) return;
    const from = asked();
    let replaced = false;
    from.then(
      (value) => {
        if (!replaced) settled = { from, value, failure: null };
      },
      (error: unknown) => {
        if (!replaced) settled = { from, value: null, failure: { error } };
      },
    );
    return () => (replaced = true);
  });
  return {
    get value() {
      return settled?.value ?? null;
    },
    get failure() {
      return settled?.failure ?? null;
    },
    get isCurrent() {
      return isBehind() || settled?.from === asked();
    },
  };
}
