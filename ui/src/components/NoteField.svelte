<script lang="ts">
  import { t } from "../lib/state.svelte";
  import { MAX_NOTE, type NoteDraft } from "../lib/drafts.svelte";

  /** A note with several lines, for an account or an asset. */
  let { draft }: { draft: NoteDraft } = $props();

  /** From there on, the user is told how much is left. */
  const NEAR = 0.9 * MAX_NOTE;

  const id = $props.id();
  const { length } = $derived(draft);
</script>

<div class="note-field">
  <label>
    {t().optional(t().fields.note)}
    <textarea
      rows="3"
      bind:value={draft.text}
      aria-describedby="{id}-length"
      aria-invalid={length > MAX_NOTE}></textarea>
  </label>
  <p id="{id}-length" class={["hint", { loss: length > MAX_NOTE }]}>
    {length > NEAR ? t().noteLength(length, MAX_NOTE) : ""}
  </p>
</div>
