<script lang="ts">
  import type { Trade } from "../lib/api";
  import { extremes, type Line } from "../lib/chart";
  import type { Unit } from "../lib/format";
  import { formatHeld, formatPrice } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { dateText, momentText, t } from "../lib/state.svelte";
  import LineKey from "./LineKey.svelte";
  import Pages from "./Pages.svelte";
  import Plot from "./Plot.svelte";

  /** One or two lines with the same unit, the values of a day, and the same as a table. */
  interface Props {
    label: string;
    /** These values are about to be replaced, so they are hidden. */
    waiting: boolean;
    dates: string[];
    lines: Line[];
    unit: Unit;
    format: (value: string) => string;
    /** For amounts that compare with zero. */
    fromZero?: boolean;
    trades?: Trade[];
    /** What to know about the values. */
    notes: string[];
    /** Said instead of the chart if it has no value at all. */
    empty: string;
  }

  let {
    label,
    waiting,
    dates,
    lines,
    unit,
    format,
    fromZero = false,
    trades,
    notes,
    empty,
  }: Props = $props();

  const texts = $derived(t().chart);
  /** The day to read, kept if the values change. `null` is the last one. */
  let day = $state<string | null>(null);
  const index = $derived(day === null ? -1 : dates.indexOf(day));
  const active = $derived(index < 0 ? null : index);
  let asTable = $state(false);

  const isEmpty = $derived(
    !trades?.length &&
      lines.every(({ values }) => values.every((value) => value === null)),
  );
  const current = $derived(active ?? dates.length - 1);
  const show = (value: string | null | undefined) =>
    typeof value === "string" ? format(value) : "–";

  /** Those since the previous day of the chart. */
  const tradesOfDay = $derived.by(() => {
    const day = dates[current] ?? "";
    const previous = dates[current - 1] ?? "";
    return (trades ?? []).filter(({ date }) => date > previous && date <= day);
  });
  function tradeText(trade: Trade): string {
    const { date, time, unitPrice, entered } = trade;
    const kind = t().transactions.kinds[trade.kind];
    const quantity = formatHeld(trade.quantity, language());
    const day = momentText(date, time);
    const original =
      entered && formatPrice(entered.price, entered.currency, language());
    if (unitPrice === null)
      return texts.tradeWithoutRate(kind, day, quantity, original ?? "");
    const price = format(unitPrice);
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
      dateText(dates[current] ?? ""),
      ...lines.map(({ name, values }) => `${name} ${show(values[current])}`),
      tradesText,
    ]
      .filter((text) => text !== "")
      .join(", "),
  );
  const description = $derived(
    [
      ...lines.map(({ name, values }) => {
        const range = extremes(values.filter((value) => value !== null));
        return range ? texts.range(name, show(range[0]), show(range[1])) : "";
      }),
      texts.keys,
    ].join(" "),
  );
  const rows = $derived(dates.map((date, index) => ({ date, index })));
</script>

<div class={["chart", { waiting }]}>
  {#if isEmpty}
    <p class="empty">{empty}</p>
  {:else}
    <button
      type="button"
      class={{ below: !asTable }}
      onclick={() => (asTable = !asTable)}
    >
      {asTable ? texts.chart : texts.table}
    </button>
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
              </tr>
            </thead>
            <tbody>
              {#each shown as { date, index } (date)}
                <tr>
                  <th scope="row">{dateText(date)}</th>
                  {#each lines as { name, values } (name)}
                    <td class="number" data-label={name}>
                      {show(values[index])}
                    </td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        {/snippet}
      </Pages>
      {#if trades?.length}
        <h3>{texts.trades}</h3>
        <Pages items={trades.toReversed()}>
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
        <span>{dateText(dates[current] ?? "")}</span>
        {#each lines as { name, values, stepped }, index (name)}
          <span>
            <LineKey order={index + 1} {stepped} />
            <strong>{show(values[current])}</strong>
            {name}
          </span>
        {/each}
        {#if trades}
          <span class="trades">{tradesText}</span>
        {/if}
      </div>
      <Plot
        {dates}
        {lines}
        trades={trades ?? []}
        {unit}
        {fromZero}
        {active}
        onread={(index: number | null) =>
          (day = index === null ? null : (dates[index] ?? null))}
        {label}
        text={spoken}
        {description}
      />
      {#if trades?.length}
        <p class="hint">
          {#each ["buy", "sell"] as const as kind (kind)}
            <span class="legend">
              <svg class="key" width="14" height="14" aria-hidden="true">
                <path
                  class="trade"
                  transform="translate(7 7)"
                  d={kind === "buy" ? "M0 -6L6 5H-6Z" : "M0 6L6 -5H-6Z"}
                />
              </svg>
              {t().transactions.kinds[kind]}
            </span>
          {/each}
        </p>
      {/if}
    {/if}
  {/if}
  {#each notes as note (note)}<p class="hint note">{note}</p>{/each}
</div>
