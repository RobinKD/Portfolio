<script lang="ts">
  import { api, type Asset } from "../lib/api";
  import { formatPrice } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import { seriesNotes } from "../lib/notes";
  import PeriodFilter from "./PeriodFilter.svelte";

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
</script>

<section>
  <header><h2>{texts.title}</h2></header>
  <div class="filters"><PeriodFilter /></div>
  {#if loaded.failure}
    <div class="chart">
      <p class="error">{errorText(loaded.failure.error)}</p>
    </div>
  {:else if !loaded.value}
    <div class="chart"><p class="empty">{t().loading}</p></div>
  {:else}
    {const { prices, trades, adjusted } = $derived(loaded.value)}
    <Chart
      waiting={!loaded.isCurrent}
      label={`${texts.title}: ${texts.price}`}
      dates={prices.points.map((point) => point.date)}
      unit={asset.currency}
      format={(value: string) => formatPrice(value, asset.currency, language())}
      empty={texts.nothing}
      lines={[
        {
          name: texts.price,
          values: prices.points.map((point) => point.value),
          stepped: false,
        },
      ]}
      {trades}
      notes={[
        ...seriesNotes(prices, false),
        ...(adjusted ? [texts.adjusted] : []),
      ]}
    />
  {/if}
</section>
