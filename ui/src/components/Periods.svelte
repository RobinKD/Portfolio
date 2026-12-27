<script lang="ts">
  import { PERIODS } from "../lib/api";
  import { saveSettings, settings } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";

  /** The period of the figures and of every chart. */
  const texts = $derived(t().overview);
</script>

<div class="periods" role="group" aria-label={texts.period}>
  {#each PERIODS as period (period)}
    <button
      type="button"
      aria-label={texts.periods[period]}
      title={texts.periods[period]}
      aria-pressed={settings.period === period}
      onclick={() => {
        settings.period = period;
        saveSettings();
      }}
    >
      {texts.shortPeriods[period]}
    </button>
  {/each}
</div>
{#if settings.period === "custom"}
  <div class="filters">
    <label>
      {texts.start}
      <input type="date" bind:value={settings.start} onchange={saveSettings} />
    </label>
    <label>
      {texts.end}
      <input type="date" bind:value={settings.end} onchange={saveSettings} />
    </label>
  </div>
{/if}
