<script lang="ts">
  import Choice from "../components/Choice.svelte";
  import Figures from "../components/Figures.svelte";
  import HoldingDialog from "../components/HoldingDialog.svelte";
  import Missing from "../components/Missing.svelte";
  import Results from "../components/Results.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import {
    api,
    CURRENCIES,
    type Holding,
    type Overview,
    PERIODS,
  } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { formatHeld } from "../lib/format";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    dateText,
    errorText,
    t,
  } from "../lib/state.svelte";

  let opened = $state.raw<Holding | null>(null);
  let sale = $state.raw<(Holding & { date: string }) | null>(null);
  const texts = $derived(t().overview);
  // Computed again when a setting changes, and assigned after a change of the data.
  let result = $derived(load());

  function load() {
    const { period: kind, start, end } = settings;
    return api.overview({ kind, start, end }, settings.currency);
  }

  /** Data to enter. If the portfolio fails for another reason, a holding still names its own. */
  function missingIn({ portfolio, accounts, holdings }: Overview) {
    const results = [{ outcome: portfolio }, ...accounts, ...holdings];
    const missing: Record<string, MissingData> = {};
    for (const { outcome } of results) {
      if ("error" in outcome && outcome.error.code === "missing_data") {
        for (const item of outcome.error.missing) {
          missing[JSON.stringify(item)] = item;
        }
      }
    }
    return Object.values(missing);
  }

  function detail({ account, quantity }: Holding): string {
    return `${accountName(account)}, ${formatHeld(quantity, language())}`;
  }
</script>

<header>
  <h1>{t().nav.overview}</h1>
</header>
<div class="filters">
  <Choice
    label={texts.period}
    bind:value={settings.period}
    options={PERIODS.map((period) => ({
      value: period,
      label: texts.periods[period],
    }))}
    onchange={saveSettings}
  />
  {#if settings.period === "custom"}
    <label>
      {texts.start}
      <input type="date" bind:value={settings.start} onchange={saveSettings} />
    </label>
    <label>
      {texts.end}
      <input type="date" bind:value={settings.end} onchange={saveSettings} />
    </label>
  {/if}
  <Choice
    label={t().fields.currency}
    bind:value={settings.currency}
    options={CURRENCIES.map((code) => ({ value: code, label: code }))}
    onchange={saveSettings}
  />
</div>

{#await result}
  <p class="empty">{t().loading}</p>
{:then overview}
  {const { start, end, portfolio, accounts, holdings } = $derived(overview)}
  {const missing = $derived(missingIn(overview))}
  <p class="hint">{texts.range(dateText(start), dateText(end))}</p>
  <section>
    <header><h2>{texts.total}</h2></header>
    {#if missing.length > 0}
      <Missing {missing} onsaved={() => (result = load())} />
    {/if}
    {#if "performance" in portfolio}
      <Figures
        performance={portfolio.performance}
        currency={settings.currency}
      />
    {:else if portfolio.error.code !== "missing_data"}
      <p class="error">{errorText(portfolio.error)}</p>
    {/if}
  </section>
  <section>
    <header><h2>{texts.holdings}</h2></header>
    {#if holdings.length === 0}
      <p class="empty">{texts.empty}</p>
    {:else}
      <Results
        label={texts.holdings}
        currency={settings.currency}
        rows={holdings.map((holding) => ({
          key: `${holding.account} ${holding.asset}`,
          name: assetName(holding.asset),
          detail: detail(holding),
          outcome: holding.outcome,
          onopen: () => (opened = holding),
        }))}
      />
    {/if}
  </section>
  {#if accounts.length > 0}
    <section>
      <header><h2>{texts.byAccount}</h2></header>
      <Results
        label={texts.byAccount}
        currency={settings.currency}
        rows={accounts.map(({ account, outcome }) => ({
          key: account,
          name: accountName(account),
          outcome,
        }))}
      />
    </section>
  {/if}

  {#if opened}
    {const holding = $derived(opened)}
    <HoldingDialog
      {holding}
      currency={settings.currency}
      onsell={() => {
        sale = { ...holding, date: end };
        opened = null;
      }}
      onclose={() => (opened = null)}
    />
  {/if}
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
{/await}

{#if sale}
  <TransactionForm
    transaction={null}
    {sale}
    onclose={() => {
      sale = null;
      result = load();
    }}
  />
{/if}
