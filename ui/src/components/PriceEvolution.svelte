<script lang="ts">
  import { api, type Asset } from "../lib/api";
  import { formatPrice } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import { seriesNotes } from "../lib/notes";
  import { zoomed } from "../lib/zoom.svelte";
  import Periods from "./Periods.svelte";

  interface Props {
    asset: Asset;
    /** The evolution is computed again when this is another object. */
    version: unknown;
  }

  let { asset, version }: Props = $props();

  const texts = $derived(t().chart);
  const request = $derived({
    version,
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(api.priceEvolution(asset.id, request.period));
  const loaded = latest(() => result);
  const zoom = zoomed({
    key: () => JSON.stringify([asset.id, request.period]),
    whole: () => loaded.value?.prices ?? null,
    isCurrent: () => loaded.isCurrent,
    ask: async (visible) => {
      const part = await api.priceEvolution(asset.id, request.period, visible);
      return part.prices;
    },
  });
</script>

<section>
  <header><h2>{texts.title}</h2></header>
  <div class="chart-box">
    <Periods />
    {#if loaded.failure}
      <p class="error">{errorText(loaded.failure.error)}</p>
    {:else if !loaded.value}
      <p class="empty">{t().loading}</p>
    {:else}
      {const { trades, adjusted } = $derived(loaded.value)}
      <Chart
        waiting={!loaded.isCurrent}
        label={`${texts.title}: ${texts.price}`}
        {zoom}
        dates={zoom.points.map((point) => point.date)}
        unit={asset.currency}
        format={(value: string) =>
          formatPrice(value, asset.currency, language())}
        empty={texts.nothing}
        lines={[
          {
            name: texts.price,
            values: zoom.points.map((point) => point.value),
            stepped: false,
          },
        ]}
        {trades}
        notes={[
          ...seriesNotes(zoom.visible, false),
          ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
          ...(adjusted ? [texts.adjusted] : []),
        ]}
      />
    {/if}
  </div>
</section>
