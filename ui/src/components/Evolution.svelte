<script lang="ts">
  import { api, type Currency, type Scope } from "../lib/api";
  import { formatGain, formatMoney, formatPercent } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import { accountName, errorText, t } from "../lib/state.svelte";
  import Chart from "./Chart.svelte";
  import Choice from "./Choice.svelte";
  import { seriesNotes } from "../lib/notes";
  import { zoomed } from "../lib/zoom.svelte";
  import Periods from "./Periods.svelte";

  interface Props {
    /** A holding. Without it, the user chooses the portfolio or one of the accounts. */
    holding?: Scope;
    accounts?: string[];
    currency: Currency;
    /** The evolution is computed again when this is another object. */
    version: unknown;
    /** Said instead of the chart, which is then not computed. The period can still be chosen. */
    instead?: string | null;
  }

  let {
    holding,
    accounts = [],
    currency,
    version,
    instead = null,
  }: Props = $props();

  const NEVER = new Promise<never>(() => undefined);

  const MEASURES = ["value", "gain", "return"] as const;

  const texts = $derived(t().chart);
  let measure = $state<(typeof MEASURES)[number]>("value");
  let chosen = $state("");
  // The account can be gone.
  const account = $derived(accounts.includes(chosen) ? chosen : "");
  const request = $derived({
    version,
    scope: holding ?? (account ? { account } : {}),
    period: { kind: settings.period, start: settings.start, end: settings.end },
  });
  const result = $derived(
    instead === null
      ? api.evolution(request.scope, request.period, currency)
      : NEVER,
  );
  const loaded = latest(() => result);
  // Another measure, an update or another currency keeps the zoom: the days stay the same.
  const zoom = zoomed({
    key: () => JSON.stringify([request.scope, request.period]),
    whole: () => loaded.value,
    isCurrent: () => loaded.isCurrent,
    ask: (visible) =>
      api.evolution(request.scope, request.period, currency, visible),
  });
</script>

{#if instead === null}
  <div class="filters">
    <Choice
      label={texts.measure}
      bind:value={measure}
      options={MEASURES.map((value) => ({
        value,
        label: texts.measures[value],
      }))}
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
    {const common = $derived({
      zoom,
      label: `${texts.title}: ${texts.measures[measure]}`,
      waiting: !loaded.isCurrent,
      dates: points.map((point) => point.date),
      notes: [
        ...seriesNotes(zoom.visible, holding === undefined),
        ...(zoom.failure ? [errorText(zoom.failure.error)] : []),
      ],
    })}
    {const values = $derived(points.map((point) => point.value))}
    {#if measure === "value"}
      <Chart
        {...common}
        unit={currency}
        format={(value: string) => formatMoney(value, currency, language())}
        empty={texts.nothing}
        lines={[
          {
            name: texts.marketValue,
            values: values.map((value) => value?.marketValue ?? null),
            stepped: false,
          },
          {
            name: texts.investedCapital,
            values: values.map((value) => value?.investedCapital ?? null),
            stepped: true,
          },
        ]}
      />
    {:else if measure === "gain"}
      <Chart
        {...common}
        unit={currency}
        format={(value: string) => formatGain(value, currency, language())}
        fromZero
        empty={texts.nothing}
        lines={[
          {
            name: texts.netGain,
            values: values.map((value) => value?.netGain ?? null),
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
        empty={values.some((value) => value) ? texts.noReturn : texts.nothing}
        lines={[
          {
            name: texts.returnPercent,
            values: values.map((value) => value?.returnPercent ?? null),
            stepped: false,
          },
        ]}
      />
    {/if}
  {/if}
</div>
