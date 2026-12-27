<script lang="ts">
  import { PERIODS } from "../lib/api";
  import { saveSettings, settings } from "../lib/settings.svelte";
  import { t } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";

  const texts = $derived(t().overview);
</script>

<Choice
  label={texts.period}
  bind:value={settings.period}
  options={PERIODS.map((period) => ({
    value: period,
    label: texts.periods[period],
  }))}
  onchange={saveSettings}
/>
{#if settings.period === "custom"}
  <label>
    {texts.start}
    <input type="date" bind:value={settings.start} onchange={saveSettings} />
  </label>
  <label>
    {texts.end}
    <input type="date" bind:value={settings.end} onchange={saveSettings} />
  </label>
{/if}
