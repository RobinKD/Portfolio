<script lang="ts">
  import { settings } from "../lib/settings.svelte";
  import { assetName, errorText, t, timeText } from "../lib/state.svelte";
  import { startUpdate, update } from "../lib/update.svelte";

  const texts = $derived(t().update);

  /** Names of what failed, by reason: without a network, the reason is the same for all. */
  const problems = $derived.by(() => {
    const names: Record<string, string[]> = {};
    for (const { asset, error } of update.failures) {
      const name = asset ? assetName(asset) : t().nav.rates;
      (names[errorText(error)] ??= []).push(name);
    }
    return Object.entries(names);
  });
</script>

{#if update.available}
  <div class="update">
    <p class="hint" role="status">
      {#if update.running}
        {texts.running(update.done, update.total)}
      {:else if update.revision > 0 && update.total === 0 && problems.length === 0}
        {texts.nothing}
      {:else if settings.updated}
        {(settings.incomplete ? texts.incomplete : texts.last)(
          timeText(settings.updated),
        )}
      {/if}
    </p>
    <button disabled={update.running} onclick={() => startUpdate()}>
      {texts.start}
    </button>
  </div>
  {#each problems as [reason, names] (reason)}
    <p class="error" role="alert">{names.join(", ")}<br />{reason}</p>
  {/each}
{/if}
