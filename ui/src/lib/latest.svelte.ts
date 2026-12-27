export interface Latest<T> {
  /** The last answer, to keep its place on the page. `null` before the first, and after an error. */
  readonly value: T | null;
  readonly failure: { error: unknown } | null;
  /** Otherwise the answer is to an earlier question: it must be hidden. */
  readonly isCurrent: boolean;
}

/** Follows a promise that is replaced when the question changes, whatever the order of the answers. */
export function latest<T>(asked: () => Promise<T>): Latest<T> {
  let settled = $state.raw<{
    from: Promise<T>;
    value: T | null;
    failure: { error: unknown } | null;
  } | null>(null);
  $effect(() => {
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
      return settled?.from === asked();
    },
  };
}
