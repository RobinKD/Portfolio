<script lang="ts">
  import Choice from "../components/Choice.svelte";
  import Evolution from "../components/Evolution.svelte";
  import FiredAlerts from "../components/FiredAlerts.svelte";
  import Figures from "../components/Figures.svelte";
  import HoldingDialog from "../components/HoldingDialog.svelte";
  import Missing from "../components/Missing.svelte";
  import NetWorth from "../components/NetWorth.svelte";
  import PendingDividends from "../components/PendingDividends.svelte";
  import PendingSplits from "../components/PendingSplits.svelte";
  import Results from "../components/Results.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import SyncButtons from "../components/SyncButtons.svelte";
  import UpdateBar from "../components/UpdateBar.svelte";
  import { checkAlerts } from "../lib/alerts.svelte";
  import {
    api,
    CURRENCIES,
    type Holding,
    type Outcome,
    type Overview,
  } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { formatHeld, formatMoney, isSome } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import {
    cashNotes,
    oldItemNotes,
    oldRateNotes,
    worthNotes,
  } from "../lib/notes";
  import { ofAccount } from "../lib/account";
  import { language, saveSettings, settings } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    chosenAccount,
    dateText,
    entities,
    errorText,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import { afterUpdates, updateRates } from "../lib/update.svelte";

  let opened = $state.raw<Holding | null>(null);
  /** What is left to sell, or to buy back. */
  let sale = $state.raw<(Holding & { quantity: string; date: string }) | null>(
    null,
  );
  const texts = $derived(t().overview);
  // Computed again when a setting changes or an update ends, and assigned after a change of the data.
  let result = $derived(load());

  const loaded = latest(() => result);
  const account = $derived(chosenAccount());
  /** The answer has every account: choosing another one asks for nothing. */
  const shown = $derived(loaded.value && ofAccount(loaded.value, account));

  /** Outside the results, so that a form stays open when an update ends. */
  let missing = $state.raw<MissingData[]>([]);

  $effect(() => {
    const asked = result;
    const chosen = account;
    const show = (found: MissingData[]) => {
      if (asked === result && chosen === account) missing = found;
    };
    asked.then(
      (overview) => {
        const own = ofAccount(overview, chosen);
        show(own ? missingIn(own) : []);
      },
      () => {
        show([]);
      },
    );
  });

  // Interest of an account gives results without any holding.
  const hasResults = $derived.by(() => {
    if (!shown) return false;
    const { holdings, portfolio } = shown;
    return (
      holdings.length > 0 ||
      ("performance" in portfolio &&
        (isSome(portfolio.performance.income) ||
          isSome(portfolio.performance.short.costs)))
    );
  });

  const hasWorth = $derived(!!shown?.netWorth);

  /** Why there is no evolution to show, if so. A failure is explained above it. */
  const instead = $derived.by(() => {
    if (loaded.failure) return "";
    if (!shown) return t().loading;
    return hasResults || hasWorth ? null : t().chart.none;
  });

  /** The results of what is open for the chosen period. The details stay open without. */
  const current = $derived(
    loaded.value?.holdings.find(
      ({ account, asset }) =>
        account === opened?.account && asset === opened.asset,
    ) ?? null,
  );

  function load() {
    afterUpdates();
    const { period: kind, start, end } = settings;
    return api.overview({ kind, start, end }, settings.currency);
  }

  /** After something the results need was entered here. */
  function refresh() {
    result = load();
    void checkAlerts();
  }

  /** Data to enter. If the portfolio fails for another reason, a holding still names its own. */
  function missingIn(overview: Overview) {
    const { portfolio, netWorth, accounts, holdings } = overview;
    const results = [
      { outcome: portfolio },
      ...accounts,
      ...holdings,
      ...[{ netWorth }, ...accounts].flatMap(({ netWorth }) =>
        netWorth ? [{ outcome: netWorth }] : [],
      ),
    ];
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

  const ratesOf = (outcome: Outcome) =>
    "error" in outcome ? [] : oldRateNotes(outcome.performance.oldRates);

  function notes(
    { asset, price, oldOpening, outcome }: Holding,
    { splits }: Overview,
  ): string[] {
    const day = price && dateText(price.date);
    return [
      ...shortNotes(outcome),
      day && (price.old ? texts.oldPrice(day) : texts.priceOf(day)),
      oldOpening && texts.oldOpening(dateText(oldOpening)),
      ...ratesOf(outcome),
      splits.some((split) => split.asset === asset) && texts.uncertain,
    ].filter((note) => typeof note === "string");
  }

  /** The notes of a total: it is as uncertain as what it adds up. */
  function totalNotes({ splits }: Overview, holdings: Holding[]): string[] {
    const assets = new Set(splits.map((split) => split.asset));
    return holdings.some(({ asset }) => assets.has(asset))
      ? [texts.uncertain]
      : [];
  }

  function detail({ account, quantity, short }: Holding): string {
    const name = accountName(account);
    if (quantity === null) return name;
    const units = formatHeld(quantity, language());
    return `${name}, ${short ? texts.owedUnits(units) : units}`;
  }

  /** What was sold short is no invested capital: it is told under the name. */
  function shortNotes(outcome: Outcome): string[] {
    if ("error" in outcome) return [];
    const { sold, buyBackCost } = outcome.performance.short;
    const money = (value: string) =>
      formatMoney(value, settings.currency, language());
    return isSome(sold)
      ? [texts.shortNote(money(sold), money(buyBackCost))]
      : [];
  }
</script>

<header>
  <h1>{t().nav.overview}</h1>
</header>
<FiredAlerts />
<UpdateBar />
<SyncButtons />
<div class="filters">
  <Choice
    label={t().fields.currency}
    bind:value={settings.currency}
    options={CURRENCIES.map((code) => ({ value: code, label: code }))}
    onchange={() => {
      saveSettings();
      updateRates();
    }}
  />
</div>

<Missing {missing} onsaved={refresh} />
{#if loaded.failure}
  <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
{:else if !shown}
  <p class="empty">{t().loading}</p>
{:else}
  {const overview = $derived(shown)}
  {const { start, end, portfolio, holdings } = $derived(overview)}
  <div class={{ waiting: !loaded.isCurrent }}>
    <p class="hint">{texts.range(dateText(start), dateText(end))}</p>
    <section>
      <header>
        <h2>{account ? titleOf(t().fields.account, account) : texts.total}</h2>
      </header>
      {#if overview.splits.length > 0}
        <PendingSplits
          splits={overview.splits}
          ofAccount={account !== ""}
          onsaved={refresh}
        />
      {/if}
      {#if overview.dividends.length > 0}
        <PendingDividends
          dividends={overview.dividends}
          onsaved={() => (result = load())}
        />
      {/if}
      {#if "performance" in portfolio}
        {#each [...totalNotes(overview, holdings), ...ratesOf(portfolio)] as note (note)}
          <p class="hint">{note}</p>
        {/each}
        <Figures
          performance={portfolio.performance}
          currency={settings.currency}
        />
      {:else if portfolio.error.code !== "missing_data"}
        <p class="error">{errorText(portfolio.error)}</p>
      {/if}
    </section>
    {#if overview.netWorth}
      <NetWorth
        title={titleOf(t().worth.title, account)}
        cash={account ? cashNotes(overview.accounts[0]?.cash ?? []) : []}
        withoutItems={account !== "" && entities.items.length > 0}
        worth={overview.netWorth}
        currency={settings.currency}
        day={dateText(end)}
        notes={[
          ...totalNotes(overview, holdings),
          ...("worth" in overview.netWorth
            ? oldRateNotes(overview.netWorth.worth.oldRates)
            : []),
          ...oldItemNotes(overview.oldItems),
        ]}
      />
    {/if}
  </div>
{/if}

<!-- Outside the results: the period can be chosen even if there is none. -->
<section>
  <header><h2>{titleOf(t().chart.title, account)}</h2></header>
  <Evolution
    scope={account ? { account } : {}}
    currency={settings.currency}
    version={result}
    {hasWorth}
    itemNotes={oldItemNotes(shown?.oldItems ?? [])}
    worthFirst={!hasResults}
    {instead}
  />
</section>

{#if shown}
  {const overview = $derived(shown)}
  {const { accounts, holdings } = $derived(overview)}
  <div class={{ waiting: !loaded.isCurrent }}>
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
            badge: holding.short ? texts.short : undefined,
            detail: detail(holding),
            notes: notes(holding, overview),
            outcome: holding.outcome,
            onopen: () => (opened = holding),
          }))}
        />
      {/if}
    </section>
    {#if account === "" && accounts.length > 0}
      <section>
        <header><h2>{texts.byAccount}</h2></header>
        <Results
          label={texts.byAccount}
          currency={settings.currency}
          rows={accounts.map(({ account, outcome, cash, netWorth }) => ({
            key: account,
            name: accountName(account),
            notes: [
              ...shortNotes(outcome),
              ...totalNotes(
                overview,
                holdings.filter((holding) => holding.account === account),
              ),
              ...ratesOf(outcome),
              ...worthNotes(cash, netWorth),
            ],
            outcome,
          }))}
        />
      </section>
    {/if}
  </div>
{/if}

{#if opened}
  {const holding = $derived(opened)}
  <HoldingDialog
    {holding}
    {current}
    {loaded}
    version={result}
    currency={settings.currency}
    onsell={() => {
      const quantity = current?.quantity;
      if (current && quantity && loaded.value)
        sale = { ...current, quantity, date: loaded.value.end };
      opened = null;
    }}
    oncorrected={refresh}
    onclose={() => (opened = null)}
  />
{/if}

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
