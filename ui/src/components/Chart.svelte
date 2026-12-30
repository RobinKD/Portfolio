<script lang="ts">
  import type { Snippet } from "svelte";

  import type { Trade } from "../lib/api";
  import {
    dayNumber,
    extremes,
    isBlank,
    type Line,
    nearest,
  } from "../lib/chart";
  import type { Unit } from "../lib/format";
  import { formatHeld, formatPrice } from "../lib/format";
  import { privacy } from "../lib/privacy.svelte";
  import { language } from "../lib/settings.svelte";
  import { dateText, momentText, t } from "../lib/state.svelte";
  import { inside, reveal, type View, visible } from "../lib/zoom";
  import type { Zoom } from "../lib/zoom.svelte";
  import LineKey from "./LineKey.svelte";
  import Pages from "./Pages.svelte";
  import Plot from "./Plot.svelte";
  import TradeMark from "./TradeMark.svelte";
  import ZoomBar from "./ZoomBar.svelte";

  /** One to three lines with the same unit, the values of a day, and the same as a table. */
  interface Props {
    label: string;
    /** These values are about to be replaced, so they are hidden. */
    waiting: boolean;
    zoom: Zoom;
    /** Also those out of view. */
    dates: string[];
    lines: Line[];
    unit: Unit;
    format: (value: string) => string;
    /** For amounts that compare with zero. */
    fromZero?: boolean;
    trades?: Trade[];
    /** Values entered by hand, by date. */
    marks?: { date: string; value: string }[];
    /** The day to read, kept if the values change. `null` is the last one in view. */
    day?: number | null;
    /** For each day, what makes its values less certain, or nothing. */
    remarks?: string[];
    /** What to know about the value of one day. */
    about?: (date: string) => string;
    /** How a day is written, if a whole date says too much. */
    dayText?: (date: string) => string;
    /** What to do with a row of the table. */
    rowActions?: Snippet<[string]>;
    /** What to know about the values. */
    notes: string[];
    /** Whether the page has the zoom bar and the button of the table elsewhere. */
    bare?: boolean;
    asTable?: boolean;
    /** The values are prices of the market, which are never hidden. */
    isPrice?: boolean;
    /** Leaves room on a phone for what follows. */
    low?: boolean;
    /** Said instead of the chart if it has no value at all. */
    empty: string;
  }

  let {
    label,
    waiting,
    zoom,
    dates,
    lines,
    unit,
    format,
    fromZero = false,
    trades,
    marks = [],
    day = $bindable(null),
    remarks = [],
    about,
    dayText = dateText,
    rowActions,
    notes,
    bare = false,
    asTable = $bindable(false),
    isPrice = false,
    low = false,
    empty,
  }: Props = $props();

  const texts = $derived(t().chart);
  const days = $derived(dates.map(dayNumber));
  /** Visible indexes, from the first to the one after the last. */
  const shown = $derived(visible(days, zoom.view));
  /** The day to go back to when a mouse leaves the chart, or a finger scrolls the page. */
  let kept: number | null = null;
  const isRead = $derived(
    day !== null && day >= zoom.period.first && day <= zoom.period.last,
  );
  /** Until the finer points arrive, the closest day that is known. */
  const current = $derived.by(() => {
    const target = isRead && day !== null ? day : zoom.view.last;
    const [from, to] = shown;
    return from < to
      ? from + nearest(days.slice(from, to), target)
      : nearest(days, target);
  });

  /** More marks than this would touch each other. */
  const MAX_MARKS = 30;

  function read(target: number, keep: boolean) {
    day = target;
    if (keep) kept = target;
    const { view, period } = zoom;
    if (target < view.first || target > view.last)
      zoom.show(reveal(view, period, target));
  }

  /** Reads another day than those that are drawn, from outside. */
  export function select(day: number) {
    read(day, true);
  }

  /** The day whose values are shown. */
  export const shownDate = () => dates[current] ?? "";

  /** The day that is read moves with the edge of the view rather than out of it. */
  function look(view: View | null) {
    zoom.show(view);
    if (day !== null) day = inside(day, zoom.view);
  }

  const isEmpty = $derived(!trades?.length && isBlank(lines));
  const show = (value: string | null | undefined) =>
    typeof value === "string" ? format(value) : "–";

  /** Those since the previous day of the chart. */
  const tradesOfDay = $derived.by(() => {
    const day = dates[current] ?? "";
    const previous = dates[current - 1] ?? "";
    return (trades ?? []).filter(({ date }) => date > previous && date <= day);
  });
  const isShown = $derived(({ date }: { date: string }) => {
    const day = dayNumber(date);
    return day >= zoom.view.first && day <= zoom.view.last;
  });
  /** What the legend explains: purchases and sales, unless everything was sold short. */
  const tradeKinds = $derived.by(() => {
    const isShort = ({ kind }: Trade) =>
      kind === "short_sell" || kind === "buy_back";
    const all = trades ?? [];
    return [
      ...(all.every(isShort) ? [] : (["buy", "sell"] as const)),
      ...(all.some(isShort) ? (["short_sell", "buy_back"] as const) : []),
    ];
  });
  /** Next to prices that can be read, a mark would tell what the user paid: it stays on the line. */
  const placed = (trade: Trade): Trade =>
    isPrice && privacy.hidden && trade.unitPrice !== null
      ? {
          ...trade,
          unitPrice:
            lines[0]?.values[nearest(days, dayNumber(trade.date))] ?? null,
        }
      : trade;
  const shownTrades = $derived((trades ?? []).filter(isShown));
  const shownMarks = $derived(marks.filter(isShown));
  function tradeText(trade: Trade): string {
    const { date, time, unitPrice, entered } = trade;
    const kind = t().transactions.kinds[trade.kind];
    const quantity = formatHeld(trade.quantity, language());
    const day = momentText(date, time);
    const original =
      entered && formatPrice(entered.price, entered.currency, language());
    if (unitPrice === null)
      return texts.tradeWithoutRate(kind, day, quantity, original ?? "");
    // The price of the user, even among those of the market.
    const price =
      unit === "percent"
        ? format(unitPrice)
        : formatPrice(unitPrice, unit, language());
    return texts.trade(
      kind,
      day,
      quantity,
      original === null ? price : texts.converted(price, original),
    );
  }
  const tradesText = $derived.by(() => {
    const [first, ...others] = tradesOfDay;
    if (!first) return "";
    const more = others.length > 0 ? texts.others(others.length) : "";
    return tradeText(first) + more;
  });

  const spoken = $derived(
    [
      dayText(dates[current] ?? ""),
      ...lines.map(({ name, values }) => `${name} ${show(values[current])}`),
      remarks[current] ?? "",
      about?.(dates[current] ?? "") ?? "",
      tradesText,
    ]
      .filter((text) => text !== "")
      .join(", "),
  );
  const description = $derived(
    [
      ...lines.map(({ name, values }) => {
        const range = extremes(
          values.slice(...shown).filter((value) => value !== null),
        );
        return range ? texts.range(name, show(range[0]), show(range[1])) : "";
      }),
      texts.keys,
    ].join(" "),
  );
  const rows = $derived(
    dates.map((date, index) => ({ date, index })).slice(...shown),
  );
</script>

<div class={["chart", { waiting }]}>
  {#if isEmpty}
    <p class="empty">{empty}</p>
  {:else}
    {#if !bare}
      <button
        type="button"
        class={{ below: !asTable }}
        onclick={() => (asTable = !asTable)}
      >
        {asTable ? texts.chart : texts.table}
      </button>
    {/if}
    {#if asTable}
      <Pages items={rows.toReversed()}>
        {#snippet children(shown: typeof rows)}
          <table aria-label={label}>
            <thead>
              <tr>
                <th scope="col">{t().fields.date}</th>
                {#each lines as { name } (name)}
                  <th scope="col" class="number">{name}</th>
                {/each}
                {#if rowActions}<td></td>{/if}
              </tr>
            </thead>
            <tbody>
              {#each shown as { date, index } (date)}
                <tr>
                  <th scope="row">
                    {dayText(date)}{#if remarks[index]}<small>
                        {remarks[index]}
                      </small>{/if}
                  </th>
                  {#each lines as { name, values } (name)}
                    <td class="number" data-label={name}>
                      {#if about}
                        <span>
                          {show(values[index])}
                          <small>{about(date)}</small>
                        </span>
                      {:else}
                        {show(values[index])}
                      {/if}
                    </td>
                  {/each}
                  {#if rowActions}
                    <td class="row-actions">{@render rowActions(date)}</td>
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
        {/snippet}
      </Pages>
      {#if shownTrades.length > 0}
        <h3>{texts.trades}</h3>
        <Pages items={shownTrades.toReversed()}>
          {#snippet children(shown: Trade[])}
            <ul aria-label={texts.trades}>
              {#each shown as trade, index (index)}
                <li>{tradeText(trade)}</li>
              {/each}
            </ul>
          {/snippet}
        </Pages>
      {/if}
    {:else}
      <div class="readout" aria-hidden="true">
        <span>{dayText(dates[current] ?? "")}</span>
        {#each lines as { name, values, stepped, isDashed }, index (name)}
          <span>
            <LineKey order={index + 1} {stepped} dashed={isDashed === true} />
            <strong>{show(values[current])}</strong>
            {name}
          </span>
        {/each}
        {#if remarks[current]}<span>{remarks[current]}</span>{/if}
        {#if about}<span>{about(dates[current] ?? "")}</span>{/if}
        {#if trades}
          <span class="trades">{tradesText}</span>
        {/if}
      </div>
      <Plot
        {days}
        {shown}
        {zoom}
        {lines}
        trades={shownTrades.map(placed)}
        marks={shownMarks.length > MAX_MARKS ? [] : shownMarks}
        {unit}
        {isPrice}
        {low}
        {fromZero}
        {current}
        {isRead}
        onread={(index: number, keep: boolean) => {
          const target = days[index];
          if (target !== undefined) read(target, keep);
        }}
        onleave={() => (day = kept === null ? null : inside(kept, zoom.view))}
        onview={look}
        {label}
        text={spoken}
        {description}
      />
      {#if shownMarks.length > MAX_MARKS}
        <p class="hint">{t().market.tooManyMarks(shownMarks.length)}</p>
      {/if}
      {#if trades?.length || shownMarks.length > 0}
        <p class="hint">
          {#if shownMarks.length > 0 && shownMarks.length <= MAX_MARKS}
            <span class="legend">
              <svg class="key" width="14" height="14" aria-hidden="true">
                <path
                  class="mark"
                  transform="translate(7 7)"
                  d="M0 -5L5 0L0 5L-5 0Z"
                />
              </svg>
              {t().market.origins.manual}
            </span>
          {/if}
          {#if trades?.length}
            {#each tradeKinds as kind (kind)}
              <span class="legend">
                <svg class="key" width="14" height="14" aria-hidden="true">
                  <TradeMark {kind} x={7} y={7} />
                </svg>
                {t().transactions.kinds[kind]}
              </span>
            {/each}
          {/if}
        </p>
      {/if}
    {/if}
    {#if !bare}
      <ZoomBar {zoom} day={days[current] ?? 0} onview={look} />
    {/if}
  {/if}
  {#each notes as note (note)}<p class="hint note">{note}</p>{/each}
</div>
