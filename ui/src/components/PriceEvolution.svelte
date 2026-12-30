<script lang="ts">
  import { tick } from "svelte";

  import { api, type Asset, type Price } from "../lib/api";
  import { isBlank, type Line, toDate } from "../lib/chart";
  import { formatPrice } from "../lib/exact";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { dateText, errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import ChartOptions from "./ChartOptions.svelte";
  import DayPrice from "./DayPrice.svelte";
  import { dayRemarks, seriesNotes } from "../lib/notes";
  import { zoomed } from "../lib/zoom.svelte";
  import Icon from "./Icon.svelte";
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
    /** Leaves room on a phone for what follows. */
    low?: boolean;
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
    low = false,
    onadd,
    onedit,
    ondelete,
    onrestore,
  }: Props = $props();

  const texts = $derived(t().chart);
  // The asset is another object each time everything is read again.
  const id = $derived(asset.id);
  const request = $derived({
    version: prices,
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(api.priceEvolution(id, request.period));
  const loaded = latest(() => result);
  const zoom = zoomed({
    key: () => JSON.stringify([id, request.period]),
    whole: () => loaded.value?.prices ?? null,
    isCurrent: () => loaded.isCurrent,
    ask: async (visible) => {
      const part = await api.priceEvolution(id, request.period, visible);
      return part.prices;
    },
  });

  /** The day being read. */
  let day = $state<number | null>(null);
  let actions = $state<{ focus: () => void }>();

  let chart = $state<{
    select: (day: number) => void;
    shownDate: () => string;
  }>();
  const date = $derived(chart?.shownDate() ?? "");
  let asTable = $state(false);
  let isOpen = $state(false);

  /** The tools of the day are folded away: this leads to them. */
  async function correct() {
    isOpen = true;
    await tick();
    actions?.focus();
  }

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
  const lines = $derived<Line[]>([
    {
      name: texts.price,
      values: points.map((point) => point.value),
      stepped: false,
    },
  ]);
  /** Otherwise there is no day to read. */
  const hasLines = $derived(
    !loaded.failure &&
      !!loaded.value &&
      (loaded.value.trades.length > 0 || !isBlank(lines)),
  );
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

<!-- What it leads to is in the options once they are open, and in each row of the table. -->
{#snippet correcting()}
  <button type="button" class="correct" onclick={correct}>
    <Icon name="edit" />
    {t().market.correct}
  </button>
{/snippet}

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
        {lines}
        {low}
        {trades}
        {marks}
        remarks={dayRemarks(points, false)}
        {about}
        bare
        bind:this={chart}
        bind:asTable
        bind:day
        notes={[
          // How many days apart the prices are is told beside the zoom, which changes it.
          ...seriesNotes({ ...zoom.visible, step: 1 }, false),
          ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
          ...(late && hasHistory
            ? [texts.late(dateText(late.first), dateText(late.needed))]
            : []),
          ...(adjusted ? [texts.adjusted] : []),
        ]}
      >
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
      {#if hasLines}
        <ChartOptions
          {zoom}
          {hasLines}
          bind:day
          bind:asTable
          bind:isOpen
          beside={asTable || isOpen ? undefined : correcting}
        >
          {#snippet ofDay()}
            {#if !asTable}
              <DayPrice
                bind:this={actions}
                {date}
                period={zoom.period}
                used={usedOn(date)}
                isDeleted={deleted.includes(date)}
                {isLinked}
                onread={(day: number) => chart?.select(day)}
                {onadd}
                {onedit}
                {ondelete}
                {onrestore}
              />
            {/if}
          {/snippet}
        </ChartOptions>
      {/if}
    {/if}
  </div>
</section>
