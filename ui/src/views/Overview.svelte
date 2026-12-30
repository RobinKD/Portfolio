<script lang="ts">
  import { tick } from "svelte";
  import { MediaQuery } from "svelte/reactivity";

  import AssetDialog from "../components/AssetDialog.svelte";
  import Attention from "../components/Attention.svelte";
  import Evolution from "../components/Evolution.svelte";
  import FiredAlerts from "../components/FiredAlerts.svelte";
  import Figures from "../components/Figures.svelte";
  import FormDialog from "../components/FormDialog.svelte";
  import Head from "../components/Head.svelte";
  import HoldingDialog from "../components/HoldingDialog.svelte";
  import HoldingRows from "../components/HoldingRows.svelte";
  import HomeTools from "../components/HomeTools.svelte";
  import Icon from "../components/Icon.svelte";
  import Missing from "../components/Missing.svelte";
  import NetWorth from "../components/NetWorth.svelte";
  import Results from "../components/Results.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import UpdateBar from "../components/UpdateBar.svelte";
  import WatchList from "../components/WatchList.svelte";
  import { checkAlerts } from "../lib/alerts.svelte";
  import { api, type Asset, type Holding, type Overview } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { isSome } from "../lib/format";
  import {
    type AssetRow,
    assetRows,
    detailNotes,
    ratesOf,
    shortNotes,
    totalNotes,
  } from "../lib/holdings";
  import { latest } from "../lib/latest.svelte";
  import {
    cashNotes,
    oldItemNotes,
    oldRateNotes,
    worthNotes,
  } from "../lib/notes";
  import { ofAccount } from "../lib/account";
  import { settings } from "../lib/settings.svelte";
  import {
    accountName,
    chosenAccount,
    dateText,
    entities,
    errorText,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import { afterUpdates } from "../lib/update.svelte";
  import Market from "./Market.svelte";

  /** Where the style sheet makes cards of the rows of a table. */
  const isNarrow = new MediaQuery("(width < 79rem), (height < 30rem)");
  /** Where the navigation is at the bottom, and the first screen is short. */
  const isPhone = new MediaQuery("(width < 48rem), (height < 30rem)");

  let title = $state<HTMLElement>();
  let opened = $state.raw<Holding | null>(null);
  /** An asset held in several accounts, to choose one. */
  let shared = $state.raw<AssetRow | null>(null);
  /** A followed asset, shown instead of the home, and where the home was. */
  let watched = $state.raw<Asset | null>(null);
  let position = 0;
  let showsAll = $state(false);
  /** What is left to sell, or to buy back. */
  let sale = $state.raw<(Holding & { quantity: string; date: string }) | null>(
    null,
  );
  const texts = $derived(t().overview);
  const name = $derived(
    chosenAccount()
      ? titleOf(t().fields.account, chosenAccount())
      : texts.total,
  );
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

  /** The dialog of the asset gives the focus back before the next one takes it. */
  async function openHolding(holding: Holding) {
    shared = null;
    await tick();
    opened = holding;
  }

  async function openAsset(asset: Asset) {
    position = scrollY;
    watched = asset;
    await tick();
    scrollTo(0, 0);
  }

  async function closeAsset() {
    watched = null;
    // Its prices can have changed there.
    refresh();
    await tick();
    scrollTo(0, position);
  }
</script>

{#snippet allFigures()}
  <button
    type="button"
    class="todo plain"
    aria-haspopup="dialog"
    onclick={() => (showsAll = true)}
  >
    {texts.allFigures}
    <Icon name="next" />
  </button>
{/snippet}

{#if watched}
  <Market asset={watched} onback={closeAsset} />
{:else}
  <div class="home">
    <header>
      <h1 tabindex="-1" bind:this={title}>{t().nav.overview}</h1>
      <HomeTools />
    </header>

    <div class="attention">
      <FiredAlerts />
      <UpdateBar withButton={false} />
      <Missing {missing} onsaved={refresh} />
      {#if loaded.failure}
        <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
      {:else if shown}
        <Attention
          splits={shown.splits}
          dividends={shown.dividends}
          ofAccount={account !== ""}
          onsplit={refresh}
          ondividend={() => (result = load())}
          ondone={() => title?.focus({ preventScroll: true })}
        />
      {/if}
    </div>

    <div class="main">
      <div class={{ waiting: shown && !loaded.isCurrent }}>
        <Head
          title={name}
          isCurrent={loaded.isCurrent}
          outcome={loaded.failure ? undefined : shown?.portfolio}
          notes={shown && !loaded.failure
            ? [
                ...totalNotes(shown, shown.holdings),
                ...ratesOf(shown.portfolio),
              ]
            : []}
        />
      </div>
      <!-- Outside the results: the period can be chosen even if there is none. -->
      <section>
        <h2 class="unseen">{titleOf(t().chart.title, account)}</h2>
        <Evolution
          scope={account ? { account } : {}}
          currency={settings.currency}
          version={result}
          {hasWorth}
          itemNotes={oldItemNotes(shown?.oldItems ?? [])}
          worthFirst={!hasResults}
          low={isPhone.current}
          beside={shown && "performance" in shown.portfolio
            ? allFigures
            : undefined}
          {instead}
        />
        {#if shown && "error" in shown.portfolio}
          <p class="hint">
            {texts.range(dateText(shown.start), dateText(shown.end))}
          </p>
        {/if}
      </section>
    </div>

    {#if shown && !loaded.failure}
      {const overview = $derived(shown)}
      {const { end, accounts, holdings } = $derived(overview)}
      <div class={["holdings-box", { waiting: !loaded.isCurrent }]}>
        <section>
          <header><h2>{texts.holdings}</h2></header>
          {#if holdings.length === 0}
            <p class="empty">{texts.empty}</p>
          {:else}
            {#if isNarrow.current && settings.gains === ""}
              <p class="hint">{texts.gainsHint}</p>
            {/if}
            <HoldingRows
              label={texts.holdings}
              rows={assetRows(overview)}
              currency={settings.currency}
              asTable={!isNarrow.current}
              onopen={(row: AssetRow) => {
                const [only, ...others] = row.holdings;
                if (others.length > 0) shared = row;
                else if (only) opened = only;
              }}
            />
          {/if}
        </section>
      </div>
      {#if entities.watched.length > 0}
        <div class="watched-box"><WatchList onopen={openAsset} /></div>
      {/if}
      {#if overview.netWorth}
        <div class={["worth-box", { waiting: !loaded.isCurrent }]}>
          <NetWorth
            title={titleOf(t().worth.title, account)}
            cash={account ? cashNotes(accounts[0]?.cash ?? []) : []}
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
        </div>
      {/if}
      {#if account === "" && accounts.length > 0}
        <section class={["accounts-box", { waiting: !loaded.isCurrent }]}>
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
    {/if}
  </div>
{/if}

{#if showsAll && shown && "performance" in shown.portfolio}
  {const { start, end, holdings } = $derived(shown)}
  <FormDialog
    title={texts.figuresOf(name)}
    cancelLabel={t().actions.close}
    submitLabel={null}
    informative
    submit={() => undefined}
    onclose={() => (showsAll = false)}
  >
    <p class="hint">{texts.range(dateText(start), dateText(end))}</p>
    <Figures
      performance={shown.portfolio.performance}
      currency={settings.currency}
    />
    {#each [...totalNotes(shown, holdings), ...ratesOf(shown.portfolio)] as note (note)}
      <p class="hint">{note}</p>
    {/each}
  </FormDialog>
{/if}

{#if shared && shown}
  {const { asset } = $derived(shared)}
  <!-- With the results of now, which an update can change. -->
  {const row = $derived(
    assetRows(shown).find((row) => row.asset === asset) ?? shared,
  )}
  <AssetDialog
    {row}
    overview={shown}
    currency={settings.currency}
    onchoose={openHolding}
    onclose={() => (shared = null)}
  />
{/if}

{#if opened}
  {const holding = $derived(opened)}
  <HoldingDialog
    {holding}
    {current}
    {loaded}
    version={result}
    currency={settings.currency}
    notes={current && loaded.value ? detailNotes(current, loaded.value) : []}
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
