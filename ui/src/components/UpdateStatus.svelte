<script lang="ts">
  import { settings } from "../lib/settings.svelte";
  import { t, timeText } from "../lib/state.svelte";
  import { update } from "../lib/update.svelte";

  /** What an update is doing, or when the last one was. */
  const texts = $derived(t().update);
</script>

<p class="hint" role="status">
  {#if update.running}
    {texts.running(update.done, update.total)}
  {:else if update.revision > 0 && update.nothing && update.failures.length === 0}
    {texts.nothing}
  {:else if settings.updated}
    {(settings.incomplete ? texts.incomplete : texts.last)(
      timeText(settings.updated),
    )}
  {/if}
  {#if !update.running && update.pricesChecked > settings.updated}
    <br />{texts.checked(timeText(update.pricesChecked))}
  {/if}
</p>
