<script lang="ts">
  import type { Snippet } from "svelte";

  import {
    api,
    type Currency,
    type Result,
    type Scope,
    type Series,
    type Visible,
    type Worth,
  } from "../lib/api";
  import { isBlank, type Line, toDate } from "../lib/chart";
  import {
    formatGain,
    formatMoney,
    formatPercent,
    isSome,
    type Unit,
  } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { dateText, entities, errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import Choice from "./Choice.svelte";
  import {
    dayRemarks,
    netGainName,
    openingNotes,
    returnName,
    seriesNotes,
  } from "../lib/notes";
  import { inside, type View } from "../lib/zoom";
  import { zoomed } from "../lib/zoom.svelte";
  import Periods from "./Periods.svelte";
  import ZoomBar from "./ZoomBar.svelte";

  interface Props {
    /** The whole portfolio without anything in it, an account, or a holding. */
    scope: Scope;
    /** Whether there is a net worth to show. */
    hasWorth?: boolean;
    /** What to know about the manual items, which only the net worth of the portfolio counts. */
    itemNotes?: string[];
    /** Whether the net worth is all there is to see. */
    worthFirst?: boolean;
    currency: Currency;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    /** Leaves room on a phone for what follows. */
    low?: boolean;
    /** What opens more, on the line of the options. */
    beside?: Snippet | undefined;
    /** What the periods belong to, if others on the page also choose them. */
    periodsOf?: string | undefined;
    /** Said instead of the chart, which is then not computed. The period can still be chosen. */
    instead?: string | null;
  }

  let {
    scope,
    hasWorth = false,
    itemNotes = [],
    worthFirst = false,
    currency,
    version,
    low = false,
    beside,
    periodsOf,
    instead = null,
  }: Props = $props();

  const NEVER = new Promise<never>(() => undefined);

  const MEASURES = ["value", "gain", "return"] as const;
  type Measure = (typeof MEASURES)[number] | "worth";
  /** What a day has depends on the measure. */
  type Point = Partial<Result & Worth>;

  const texts = $derived(t().chart);
  let wanted = $state<Measure | null>(null);
  const measure = $derived.by((): Measure => {
    const chosen = wanted ?? (worthFirst ? "worth" : "value");
    return chosen === "worth" && !hasWorth ? "value" : chosen;
  });
  const isWorth = $derived(measure === "worth");
  const names = $derived<Record<Measure, string>>({
    ...texts.measures,
    gain: netGainName(),
    return: returnName(),
  });
  const request = $derived({
    version,
    scope,
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(instead === null ? ask() : NEVER);
  const loaded = latest(() => result);
  // Another measure, an update or another currency keeps the zoom: the days stay the same.
  const zoom = zoomed({
    key: () => JSON.stringify([request.scope, request.period]),
    whole: () => loaded.value,
    isCurrent: () => loaded.isCurrent,
    ask,
  });

  function ask(visible?: Visible): Promise<Series<Point>> {
    const { scope, period } = request;
    return isWorth
      ? api.netWorthEvolution(scope, period, currency, visible)
      : api.evolution(scope, period, currency, visible);
  }

  interface Drawing {
    unit: Unit;
    format: (value: string) => string;
    fromZero?: boolean;
    empty: string;
    lines: Line[];
  }

  /** What the chart shows of these days. */
  function drawing(points: Series<Point>["points"]): Drawing {
    const values = points.map((point) => point.value);
    // An old price makes a total uncertain, while a holding has no value then.
    const dashed = points.map(({ old }) => !scope.asset && !!old);
    const has = (amount: "soldShort" | "investedCapital") =>
      values.some((value) => isSome(value?.[amount] ?? "0"));
    const line = (
      name: string,
      amount: Exclude<keyof Point, "estimated">,
      stepped = false,
    ): Line => ({
      name,
      values: values.map((value) => value?.[amount] ?? null),
      stepped,
      ...(stepped ? {} : { dashed }),
    });
    const nothing = points.some(({ old }) => old)
      ? texts.onlyOld
      : texts.nothing;
    const money = {
      unit: currency,
      format: (value: string) => formatMoney(value, currency, language()),
      empty: texts.nothing,
    };
    switch (measure) {
      case "value": {
        const hasShort = has("soldShort");
        return {
          ...money,
          lines: [
            line(texts.marketValue, "marketValue"),
            ...(hasShort && !has("investedCapital")
              ? []
              : [line(texts.investedCapital, "investedCapital", true)]),
            ...(hasShort ? [line(texts.soldShort, "soldShort", true)] : []),
          ],
        };
      }
      case "worth":
        return { ...money, lines: [line(texts.netWorth, "netWorth")] };
      case "gain":
        return {
          unit: currency,
          format: (value: string) => formatGain(value, currency, language()),
          fromZero: true,
          empty: nothing,
          lines: [line(names.gain, "netGain")],
        };
      case "return":
        return {
          unit: "percent",
          format: (value: string) => formatPercent(value, language()),
          fromZero: true,
          empty: values.some((value) => value?.netGain)
            ? texts.noReturn
            : nothing,
          lines: [line(names.return, "returnPercent")],
        };
    }
  }

  const drawn: Drawing | null = $derived(
    loaded.value ? drawing(zoom.points) : null,
  );
  /** What the options act on: there is nothing to zoom in otherwise. */
  const hasLines = $derived(
    instead === null && !loaded.failure && !!drawn && !isBlank(drawn.lines),
  );
  let asTable = $state(false);
  let isOpen = $state(false);
  let day = $state<number | null>(null);

  /** The day that is read, unless another period left it out: then the chart shows the last one. */
  const readDay = $derived(
    day !== null && day >= zoom.period.first && day <= zoom.period.last
      ? day
      : null,
  );

  const dayName = (day: number) =>
    dateText(toDate(inside(day, zoom.view)).toISOString().slice(0, 10));
  /** Told while the zoom bar, which has it, is closed. */
  const zoomedDays = $derived(
    hasLines && !zoom.isWhole && !isOpen
      ? t().overview.range(dayName(zoom.view.first), dayName(zoom.view.last))
      : "",
  );

  /** The day that is read moves with the edge of the view rather than out of it. */
  function look(view: View | null) {
    zoom.show(view);
    day = readDay === null ? null : inside(readDay, zoom.view);
  }
</script>

<div class={["chart-box", { short: instead !== null }]}>
  <Periods {...periodsOf && { of: periodsOf }} />
  {#if instead !== null}
    <p class="empty">{instead}</p>
  {:else if loaded.failure}
    <p class="error">{errorText(loaded.failure.error)}</p>
  {:else if !loaded.value || !drawn}
    <p class="empty">{t().loading}</p>
  {:else}
    {const { points } = $derived(zoom)}
    {const several = $derived(scope.asset === undefined)}
    {const start = $derived(loaded.value.points[0]?.date ?? "")}
    {const worthNotes = $derived([
      ...(entities.items.length === 0 ||
      entities.cash.some(({ kind }) => kind === "balance")
        ? [texts.worthHint]
        : []),
      ...(scope.account === undefined && entities.items.length > 0
        ? [texts.itemHint, ...itemNotes]
        : []),
      ...(zoom.visible.points.some(({ value }) => value?.estimated)
        ? [t().cash.estimated]
        : []),
    ])}
    {const common = $derived({
      zoom,
      label: `${texts.title}: ${names[measure]}`,
      waiting: !loaded.isCurrent,
      dates: points.map((point) => point.date),
      remarks: dayRemarks(points, several),
      notes: [
        // How many days apart the values are is told beside the zoom, which changes it.
        ...seriesNotes({ ...zoom.visible, step: 1 }, several),
        ...(isWorth ? worthNotes : []),
        ...(measure === "gain" || measure === "return"
          ? [
              texts.sinceStart(dateText(start)),
              ...openingNotes(zoom.visible.oldOpening, several),
            ]
          : []),
        ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
      ],
    })}
    {#key measure}
      <Chart {...common} {...drawn} bare {low} bind:asTable bind:day />
    {/key}
  {/if}
  {#if instead !== null}
    {@render beside?.()}
  {:else}
    <p class="hint" role="status">{zoomedDays}</p>
    <div class="chart-foot">
      <details class={["chart-options", { first: asTable }]} bind:open={isOpen}>
        <summary>{texts.options}</summary>
        <Choice
          label={texts.measure}
          bind:value={
            () => measure,
            (value) => {
              wanted = value;
              day = null;
            }
          }
          options={[...MEASURES, ...(hasWorth ? ["worth" as const] : [])].map(
            (value) => ({
              value,
              label: names[value],
            }),
          )}
        />
        {#if hasLines}
          <button type="button" onclick={() => (asTable = !asTable)}>
            {asTable ? texts.chart : texts.table}
          </button>
          <ZoomBar {zoom} day={readDay ?? zoom.view.last} onview={look} />
          {#if zoom.visible.step > 1}
            <p class="hint">{texts.step(zoom.visible.step)}</p>
          {/if}
        {/if}
      </details>
      {@render beside?.()}
    </div>
  {/if}
</div>
