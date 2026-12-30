<script lang="ts">
  import { api, type Asset, type Price } from "../lib/api";
  import { toDate } from "../lib/chart";
  import { formatPrice } from "../lib/exact";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { dateText, errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import DayPrice from "./DayPrice.svelte";
  import { dayRemarks, seriesNotes } from "../lib/notes";
  import { zoomed } from "../lib/zoom.svelte";
  import Periods from "./Periods.svelte";

  interface Props {
    asset: Asset;
    /** All of them, by date. The evolution is computed again when this is another object. */
    prices: Price[];
    /** Days whose price was deleted by hand. */
    deleted: string[];
    /** Whether a source gives its prices. */
    isLinked: boolean;
    /** Whether this source is not known to only have the current price, which is said elsewhere. */
    hasHistory: boolean;
    onadd: (date: string) => void;
    onedit: (price: Price) => void;
    ondelete: (price: Price) => void;
    onrestore: (date: string) => void;
  }

  let {
    asset,
    prices,
    deleted,
    isLinked,
    hasHistory,
    onadd,
    onedit,
    ondelete,
    onrestore,
  }: Props = $props();

  const texts = $derived(t().chart);
  const request = $derived({
    version: prices,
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

  /** The day being read. */
  let day = $state<number | null>(null);
  let actions = $state<{ focus: () => void }>();

  /** For the keyboard, when the button it was on is gone. */
  export function focus() {
    actions?.focus();
  }

  /** The price used on a day: its own, or the last one before. */
  const usedOn = (date: string) =>
    prices.findLast((price) => price.date <= date);

  /** With the day being read, even if the chart shows one day in several. */
  const points = $derived.by(() => {
    const { period } = zoom;
    if (day === null || day < period.first || day > period.last)
      return zoom.points;
    const date = toDate(day).toISOString().slice(0, 10);
    const index = zoom.points.findIndex((point) => point.date >= date);
    if (zoom.points[index]?.date === date) return zoom.points;
    const used = usedOn(date);
    const isOld = (used?.recentUntil ?? date) < date;
    const value = isOld ? null : (used?.price ?? null);
    const old = isOld ? { old: [asset.id] } : {};
    return zoom.points.toSpliced(index, 0, { date, value, ...old });
  });
  const marks = $derived(
    prices
      .filter(({ fetched }) => !fetched)
      .map(({ date, price }) => ({ date, value: price })),
  );

  function about(date: string): string {
    const used = usedOn(date);
    if (!used) return "";
    if (used.date !== date) return t().market.priceFrom(dateText(used.date));
    return used.fetched ? "" : t().market.origins.manual;
  }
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
      {const { trades, adjusted, late } = $derived(loaded.value)}
      <Chart
        waiting={!loaded.isCurrent}
        label={`${texts.title}: ${texts.price}`}
        {zoom}
        dates={points.map((point) => point.date)}
        unit={asset.currency}
        isPrice
        format={(value: string) =>
          formatPrice(value, asset.currency, language())}
        empty={points.some(({ old }) => old) ? texts.onlyOld : texts.nothing}
        lines={[
          {
            name: texts.price,
            values: points.map((point) => point.value),
            stepped: false,
          },
        ]}
        {trades}
        {marks}
        remarks={dayRemarks(points, false)}
        {about}
        bind:day
        notes={[
          ...seriesNotes(zoom.visible, false),
          ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
          ...(late && hasHistory
            ? [texts.late(dateText(late.first), dateText(late.needed))]
            : []),
          ...(adjusted ? [texts.adjusted] : []),
        ]}
      >
        {#snippet dayActions(date: string, read: (day: number) => void)}
          <DayPrice
            bind:this={actions}
            {date}
            period={zoom.period}
            used={usedOn(date)}
            isDeleted={deleted.includes(date)}
            {isLinked}
            onread={read}
            {onadd}
            {onedit}
            {ondelete}
            {onrestore}
          />
        {/snippet}
        {#snippet rowActions(date: string)}
          {const price = $derived(usedOn(date))}
          {const isOwn = $derived(price?.date === date)}
          {const label = $derived(isOwn ? t().actions.edit : t().actions.add)}
          <button
            type="button"
            aria-label={t().actions.of(label, dateText(date))}
            onclick={() => {
              if (price && isOwn) onedit(price);
              else onadd(date);
            }}
          >
            {label}
          </button>
        {/snippet}
      </Chart>
    {/if}
  </div>
</section>
