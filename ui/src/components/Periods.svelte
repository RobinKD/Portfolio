<script lang="ts">
  import { PERIODS } from "../lib/api";
  import { saveSettings, settings } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";

  /** The period of the figures and of every chart. */
  interface Props {
    /** What the buttons belong to, if others on the page also choose this period. */
    of?: string;
  }

  let { of }: Props = $props();

  const texts = $derived(t().overview);
  const nameOf = (text: string) => (of ? t().actions.of(text, of) : text);
</script>

<div class="periods" role="group" aria-label={nameOf(texts.period)}>
  {#each PERIODS as period (period)}
    <button
      type="button"
      aria-label={nameOf(texts.periods[period])}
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
      <input
        type="date"
        aria-label={nameOf(texts.start)}
        bind:value={settings.start}
        onchange={saveSettings}
      />
    </label>
    <label>
      {texts.end}
      <input
        type="date"
        aria-label={nameOf(texts.end)}
        bind:value={settings.end}
        onchange={saveSettings}
      />
    </label>
  </div>
{/if}
