<script lang="ts">
  import {
    api,
    type Currency,
    type Result,
    type Scope,
    type Series,
    type Visible,
    type Worth,
  } from "../lib/api";
  import {
    formatGain,
    formatMoney,
    formatPercent,
    isSome,
  } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import {
    accountName,
    dateText,
    entities,
    errorText,
    t,
  } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import Choice from "./Choice.svelte";
  import {
    dayRemarks,
    netGainName,
    openingNotes,
    returnName,
    seriesNotes,
  } from "../lib/notes";
  import { zoomed } from "../lib/zoom.svelte";
  import Periods from "./Periods.svelte";

  interface Props {
    /** A holding. Without it, the user chooses the portfolio or one of the accounts. */
    holding?: Scope;
    accounts?: string[];
    /** Those with a net worth to show, and an empty text for the whole portfolio. */
    worths?: string[];
    /** What to know about the manual items, which only the net worth of the portfolio counts. */
    itemNotes?: string[];
    /** Whether the net worth is all there is to see. */
    worthFirst?: boolean;
    currency: Currency;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    /** Said instead of the chart, which is then not computed. The period can still be chosen. */
    instead?: string | null;
  }

  let {
    holding,
    accounts = [],
    worths = [],
    itemNotes = [],
    worthFirst = false,
    currency,
    version,
    instead = null,
  }: Props = $props();

  const NEVER = new Promise<never>(() => undefined);

  const MEASURES = ["value", "gain", "return"] as const;
  type Measure = (typeof MEASURES)[number] | "worth";
  /** What a day has depends on the measure. */
  type Point = Partial<Result & Worth>;

  const texts = $derived(t().chart);
  let wanted = $state<Measure | null>(null);
  let chosen = $state("");
  // The account can be gone.
  const account = $derived(accounts.includes(chosen) ? chosen : "");
  const hasWorth = $derived(!holding && worths.includes(account));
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
    scope: holding ?? (account ? { account } : {}),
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
</script>

{#if instead === null}
  <div class="filters">
    <Choice
      label={texts.measure}
      bind:value={() => measure, (value) => (wanted = value)}
      options={[...MEASURES, ...(hasWorth ? ["worth" as const] : [])].map(
        (value) => ({
          value,
          label: names[value],
        }),
      )}
    />
    {#if accounts.length > 1}
      <Choice
        label={texts.shown}
        bind:value={() => account, (id) => (chosen = id)}
        options={[
          { value: "", label: texts.whole },
          ...accounts.map((id) => ({ value: id, label: accountName(id) })),
        ]}
      />
    {/if}
  </div>
{/if}
<div class={["chart-box", { short: instead !== null }]}>
  <Periods />
  {#if instead !== null}
    <p class="empty">{instead}</p>
  {:else if loaded.failure}
    <p class="error">{errorText(loaded.failure.error)}</p>
  {:else if !loaded.value}
    <p class="empty">{t().loading}</p>
  {:else}
    {const { points } = $derived(zoom)}
    {const several = $derived(holding === undefined)}
    {const dashed = $derived(points.map(({ old }) => several && !!old))}
    {const nothing = $derived(
      points.some(({ old }) => old) ? texts.onlyOld : texts.nothing,
    )}
    {const start = $derived(loaded.value.points[0]?.date ?? "")}
    {const worthNotes = $derived([
      ...(entities.items.length === 0 ||
      entities.cash.some(({ kind }) => kind === "balance")
        ? [texts.worthHint]
        : []),
      ...(account === "" && entities.items.length > 0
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
        ...seriesNotes(zoom.visible, several),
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
    {const values = $derived(points.map((point) => point.value))}
    {#if measure === "value"}
      {const hasShort = $derived(
        values.some((value) => isSome(value?.soldShort ?? "0")),
      )}
      {const isOnlyShort = $derived(
        hasShort &&
          !values.some((value) => isSome(value?.investedCapital ?? "0")),
      )}
      <Chart
        {...common}
        unit={currency}
        format={(value: string) => formatMoney(value, currency, language())}
        empty={texts.nothing}
        lines={[
          {
            name: texts.marketValue,
            values: values.map((value) => value?.marketValue ?? null),
            dashed,
            stepped: false,
          },
          ...(isOnlyShort
            ? []
            : [
                {
                  name: texts.investedCapital,
                  values: values.map((value) => value?.investedCapital ?? null),
                  stepped: true,
                },
              ]),
          ...(hasShort
            ? [
                {
                  name: texts.soldShort,
                  values: values.map((value) => value?.soldShort ?? null),
                  stepped: true,
                },
              ]
            : []),
        ]}
      />
    {:else if measure === "worth"}
      <Chart
        {...common}
        unit={currency}
        format={(value: string) => formatMoney(value, currency, language())}
        empty={texts.nothing}
        lines={[
          {
            name: texts.netWorth,
            values: values.map((value) => value?.netWorth ?? null),
            dashed,
            stepped: false,
          },
        ]}
      />
    {:else if measure === "gain"}
      <Chart
        {...common}
        unit={currency}
        format={(value: string) => formatGain(value, currency, language())}
        fromZero
        empty={nothing}
        lines={[
          {
            name: names.gain,
            values: values.map((value) => value?.netGain ?? null),
            dashed,
            stepped: false,
          },
        ]}
      />
    {:else}
      <Chart
        {...common}
        unit="percent"
        format={(value: string) => formatPercent(value, language())}
        fromZero
        empty={values.some((value) => value?.netGain)
          ? texts.noReturn
          : nothing}
        lines={[
          {
            name: names.return,
            values: values.map((value) => value?.returnPercent ?? null),
            dashed,
            stepped: false,
          },
        ]}
      />
    {/if}
  {/if}
</div>
