<script lang="ts" generics="T">
  import type { Snippet } from "svelte";

  import { t } from "../lib/state.svelte";

  /** Shows a long list in parts: thousands of rows at once freeze the window. */
  interface Props {
    items: T[];
    /** Most items to show at once. */
    size?: number;
    children: Snippet<[T[]]>;
  }

  let { items, size = 100, children }: Props = $props();

  let chosen = $state(0);
  const last = $derived(Math.max(0, Math.ceil(items.length / size) - 1));
  // A deletion can empty the last page.
  const page = $derived(Math.min(chosen, last));
  const from = $derived(page * size);
  const to = $derived(Math.min(from + size, items.length));
</script>

{@render children(items.slice(from, to))}
{#if last > 0}
  <div class="pages">
    <!-- Not to submit the form it can be in. -->
    <button
      type="button"
      disabled={page === 0}
      onclick={() => (chosen = page - 1)}
    >
      {t().pages.previous}
    </button>
    <span role="status">{t().pages.range(from + 1, to, items.length)}</span>
    <button
      type="button"
      disabled={page === last}
      onclick={() => (chosen = page + 1)}
    >
      {t().pages.next}
    </button>
  </div>
{/if}
