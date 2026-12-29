<script lang="ts">
  import type { Noted, Tagged } from "../lib/api";
  import { entities, t } from "../lib/state.svelte";
  import { tagNames } from "../lib/tags";

  /** Under the name of a record: the beginning of its note, if it has commands of its own, and its tags. */
  let { kind, id }: { kind: Tagged | Noted; id: string } = $props();

  const note = $derived(
    kind === "account" || kind === "asset"
      ? entities.notes[`${kind}s`][id]
      : undefined,
  );
  const tags = $derived(kind === "account" ? "" : tagNames(kind, id));
</script>

{#if note}<small class="note">{note}</small>{/if}
{#if tags}<small>{t().actions.of(t().tags.title, tags)}</small>{/if}
