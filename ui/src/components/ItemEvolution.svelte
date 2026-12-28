<script lang="ts">
  import { api, type KnownItem, type ManualValue } from "../lib/api";
  import { formatMoney } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { dateText, errorText, t } from "../lib/state.svelte";
  import { zoomed } from "../lib/zoom.svelte";
  import Chart from "./Chart.svelte";
  import Periods from "./Periods.svelte";

  interface Props {
    item: KnownItem;
    /** All of them, by date. The evolution is computed again when this is another object. */
    values: ManualValue[];
  }

  let { item, values }: Props = $props();

  const texts = $derived(t().property);
  const name = $derived(item.debt ? t().fields.owed : t().fields.value);
  const request = $derived({
    version: values,
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(api.manualEvolution(item.id, request.period));
  const loaded = latest(() => result);
  const zoom = zoomed({
    key: () => JSON.stringify([item.id, request.period]),
    whole: () => loaded.value,
    isCurrent: () => loaded.isCurrent,
    ask: (visible) => api.manualEvolution(item.id, request.period, visible),
  });
  const { points } = $derived(zoom);
  const notes = $derived.by(() => {
    const { step, points } = zoom.visible;
    const isGap = ({ value }: { value: string | null }) => value === null;
    return [
      ...(points.some(isGap) && !points.every(isGap)
        ? [texts.beforeFirst]
        : []),
      ...(step > 1 ? [t().chart.step(step)] : []),
      ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
    ];
  });

  /** The day of the value that applies on another day. */
  function about(date: string): string {
    const used = values.findLast((value) => value.date <= date);
    return used ? texts.of(dateText(used.date)) : "";
  }
</script>

<section>
  <header><h2>{texts.chart}</h2></header>
  <div class="chart-box">
    <Periods />
    {#if loaded.failure}
      <p class="error">{errorText(loaded.failure.error)}</p>
    {:else if !loaded.value}
      <p class="empty">{t().loading}</p>
    {:else}
      <Chart
        waiting={!loaded.isCurrent}
        label={`${texts.chart}: ${name}`}
        {zoom}
        dates={points.map((point) => point.date)}
        unit={item.currency}
        format={(value: string) =>
          formatMoney(value, item.currency, language())}
        empty={texts.nothing}
        lines={[
          {
            name,
            values: points.map((point) => point.value),
            stepped: true,
          },
        ]}
        marks={values.map(({ date, amount }) => ({ date, value: amount }))}
        {about}
        {notes}
      />
    {/if}
  </div>
</section>
