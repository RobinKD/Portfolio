<script lang="ts">
  import { tick, untrack } from "svelte";
  import { MediaQuery } from "svelte/reactivity";

  import AlertForm from "../components/AlertForm.svelte";
  import AssetForm from "../components/AssetForm.svelte";
  import AssetHoldings from "../components/AssetHoldings.svelte";
  import AssetOperations from "../components/AssetOperations.svelte";
  import DatedList from "../components/DatedList.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import Gain from "../components/Gain.svelte";
  import Icon from "../components/Icon.svelte";
  import IncomeForm from "../components/IncomeForm.svelte";
  import LinkForm from "../components/LinkForm.svelte";
  import OperationForm from "../components/OperationForm.svelte";
  import PriceEvolution from "../components/PriceEvolution.svelte";
  import RowActions from "../components/RowActions.svelte";
  import SplitForm from "../components/SplitForm.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import WatchButton from "../components/WatchButton.svelte";
  import { checkAlerts } from "../lib/alerts.svelte";
  import { ofAccount } from "../lib/account";
  import {
    api,
    type Asset,
    type Holding,
    type Price,
    type Split,
    type TransactionKind,
  } from "../lib/api";
  import { onBack } from "../lib/back";
  import type { Entry } from "../lib/entry";
  import { formatPrice } from "../lib/exact";
  import { formatPercent, today } from "../lib/format";
  import { isHeld } from "../lib/holdings";
  import { latest } from "../lib/latest.svelte";
  import { closeAsset } from "../lib/navigation.svelte";
  import { rememberSaved } from "../lib/saved.svelte";
  import { language, settings } from "../lib/settings.svelte";
  import {
    accountName,
    accountOfNew,
    chosenAccount,
    dateText,
    entities,
    errorText,
    listingText,
    readWatched,
    t,
  } from "../lib/state.svelte";
  import { tagNames } from "../lib/tags";
  import {
    afterUpdates,
    startUpdate,
    update,
    withoutHistory,
  } from "../lib/update.svelte";

  /** Everything about an asset in one place. It follows the chosen account. */
  let { asset }: { asset: Asset } = $props();

  /** Where the navigation is at the bottom, within reach of the thumb. */
  const isPhone = new MediaQuery("(width < 48rem), (height < 30rem)");

  let prices = $state.raw<Price[]>([]);
  let deleted = $state.raw<string[]>([]);
  let splits = $state.raw<Split[]>([]);
  /** The price to edit, or the day of a new one. */
  let editingPrice = $state.raw<{ price?: Price; date?: string } | null>(null);
  let deletingPrice = $state.raw<Price | null>(null);
  let restoring = $state.raw<{ date: string; price: string | null } | null>(
    null,
  );
  /** The last day given back to the source. */
  let restored = $state<string | null>(null);
  /** The update these prices are from. */
  let revision = $state(0);
  let evolution = $state<{ focus: () => void }>();
  let list = $state<{ focus: () => void }>();
  let editingSplit = $state.raw<{ split: Split | null } | null>(null);
  let dialog = $state<
    "link" | "another" | "unlink" | "alert" | "edit" | "delete" | null
  >(null);
  /** The form of a new transaction, or of the sale of everything. */
  let trade = $state.raw<{
    kind?: TransactionKind;
    account?: string | undefined;
    sale?: Holding & { quantity: string; date: string };
  } | null>(null);
  let addingIncome = $state(false);
  let operation = $state.raw<Entry | null>(null);
  let showsSettings = $state(false);
  let title = $state<HTMLElement>();
  /** What was just added from here. */
  let added = $state<"alert" | "transaction" | null>(null);
  let lastLoad = 0;
  let loading = $state(load());
  const listing = $derived(entities.links[asset.id]);
  const name = $derived(withoutHistory(asset.id));

  const texts = $derived(t().assetPage);
  const account = $derived(chosenAccount());
  const result = $derived(loadResults());
  const loaded = latest(() => result);
  const overview = $derived(loaded.value && ofAccount(loaded.value, account));
  const holdings = $derived(
    overview?.holdings.filter((holding) => holding.asset === asset.id) ?? [],
  );
  /** By date. */
  const trades = $derived(
    entities.transactions.filter(
      (trade) =>
        trade.asset === asset.id && (!account || trade.account === account),
    ),
  );
  const isTraded = $derived(trades.length > 0);
  const isShort = $derived(holdings.some(({ short }) => short));
  /** Also if there is nothing to tell what is held, such as before the end of the period. */
  const canSell = $derived(
    holdings.length === 0
      ? isTraded
      : holdings.some(({ short, quantity }) => !short && quantity !== "0"),
  );
  const last = $derived(prices.findLast(({ date }) => date <= today()));
  const dayChange = $derived(
    entities.watched.find((row) => row.asset === asset.id)?.dayChange,
  );
  const note = $derived(entities.notes.assets[asset.id]);
  const tags = $derived(tagNames("asset", asset.id));

  $effect(() => onBack(closeAsset));

  $effect(() => {
    title?.focus({ preventScroll: true });
  });

  /** The changes of the portfolio these prices are from. */
  let seen = untrack(afterUpdates);
  $effect(() => {
    const now = afterUpdates();
    if (now === seen) return;
    seen = now;
    // A failure is shown when the asset is opened again.
    load().catch(() => undefined);
  });

  function loadResults() {
    afterUpdates();
    const { period: kind, start, end } = settings;
    return api.overview({ kind, start, end }, settings.currency);
  }

  /** The results, here and in the section behind this page. */
  function refresh() {
    update.entered += 1;
  }

  async function load() {
    const { revision: latest } = update;
    const load = (lastLoad += 1);
    const loaded = await Promise.all([
      api.prices(asset.id),
      api.deletedPrices(asset.id),
      api.splits(asset.id),
    ]);
    // An update can end while a change is read.
    if (load !== lastLoad) return;
    [prices, deleted, splits] = loaded;
    revision = latest;
  }

  async function afterChange() {
    void checkAlerts();
    refresh();
    // Asked for here, to wait for them.
    seen = afterUpdates();
    await Promise.all([load(), readWatched()]);
  }

  async function removePrice(date: string) {
    await api.deletePrice(asset.id, date);
    await afterChange();
  }

  /** The list stays short: all prices are in the chart and its table. */
  const BY_HAND = 10;

  const priceText = ({ price }: Price) =>
    formatPrice(price, asset.currency, language());

  /** Prices that no update changes. What was deleted only matters if a source could give it. */
  const byHand = $derived.by((): (Price | Deleted)[] => {
    const entered = prices.filter(({ fetched }) => !fetched);
    if (!listing) return entered;
    const gone = deleted.map((date) => ({ date, isDeleted: true as const }));
    return [...entered, ...gone].sort((a, b) => (a.date < b.date ? -1 : 1));
  });

  interface Deleted {
    date: string;
    isDeleted: true;
  }

  const isDeleted = (item: Price | Deleted): item is Deleted =>
    "isDeleted" in item;

  function restore(date: string, price: Price | undefined) {
    restoring = { date, price: price ? priceText(price) : null };
  }

  /** What became of the day given back to the source. */
  const outcome = $derived.by(() => {
    // Deleted by hand since then: the source has nothing to do with it.
    if (restored === null || deleted.includes(restored)) return "";
    const texts = t().market;
    const day = dateText(restored);
    const price = prices.find(({ date }) => date === restored);
    if (price)
      return price.fetched ? texts.restored(day, priceText(price)) : "";
    if (update.running || revision !== update.revision)
      return texts.restoring(day);
    const { failures, done, total } = update;
    // The rates or another asset can fail alone. The update can also stop before this asset.
    const failure =
      failures.find((failure) => failure.asset === asset.id) ??
      (done < total || total === 0 ? failures[0] : undefined);
    return failure
      ? texts.notRestored(day, errorText(failure.error))
      : texts.nothingToRestore(day);
  });

  /**
   * The button that opened a dialog can be gone: the keyboard then stays with the day, or in the
   * list if the chart is shown as a table.
   */
  async function closePrice() {
    deletingPrice = null;
    restoring = null;
    await tick();
    for (const place of [evolution, list, title])
      if (document.activeElement === document.body) place?.focus();
  }

  // Everything is replaced when it is read again.
  let before: unknown = null;
  function open(what: () => void) {
    before = entities.transactions;
    added = null;
    what();
  }

  function closeForm() {
    dialog = null;
    trade = null;
    addingIncome = false;
    operation = null;
    if (entities.transactions !== before) refresh();
    void keepFocus();
  }

  /** The button that opened a form can be gone, at once or with the new results. */
  async function keepFocus() {
    await tick();
    // The asset was deleted.
    if (!title) return;
    await result.catch(() => undefined);
    await tick();
    if (document.activeElement === document.body)
      title?.focus({ preventScroll: true });
  }

  /** Where a new entry goes: the usual account, unless only others have the asset, or had it. */
  function accountFor(own: { account: string }[]): string | undefined {
    const known = own.length > 0 ? own : trades.toReversed();
    const usual = accountOfNew();
    return known.some(({ account }) => account === usual)
      ? usual
      : known[0]?.account;
  }

  function startTrade(kind: TransactionKind) {
    const own = holdings.filter(
      (holding) => isHeld(holding) && holding.short === (kind === "buy_back"),
    );
    open(() => (trade = { kind, account: accountFor(own) }));
  }

  function sellAll(holding: Holding) {
    const { quantity } = holding;
    if (quantity === null || !loaded.value) return;
    const sale = { ...holding, quantity, date: loaded.value.end };
    open(() => (trade = { sale }));
  }

  function onadded(date: string, account: string) {
    const isHidden = rememberSaved({ date, account, id: null });
    added = isHidden ? null : "transaction";
  }
</script>

{#snippet trading()}
  <div class="actions trading">
    {#if canSell}
      <button
        disabled={entities.accounts.length === 0}
        onclick={() => {
          startTrade("sell");
        }}
      >
        {texts.sell}
      </button>
    {/if}
    {#if isShort}
      <button
        class="primary"
        onclick={() => {
          startTrade("buy_back");
        }}
      >
        {texts.buyBack}
      </button>
    {/if}
    {#if !isShort || canSell}
      <button
        class="primary"
        disabled={entities.accounts.length === 0}
        onclick={() => {
          startTrade("buy");
        }}
      >
        {texts.buy}
      </button>
    {/if}
  </div>
{/snippet}

<div class="asset-page">
  <div class="tools">
    <button onclick={closeAsset}>
      <Icon name="previous" />
      {t().actions.back}
    </button>
    <button
      aria-expanded={showsSettings}
      onclick={() => (showsSettings = !showsSettings)}
    >
      <Icon name="settings" />
      {texts.settings}
    </button>
  </div>
  <header class="wrap">
    <div>
      <h1 class="named" tabindex="-1" bind:this={title}>{asset.name}</h1>
      {#if last}
        <p>
          <strong>{priceText(last)}</strong>
          {#if dayChange && "percent" in dayChange}
            <span class="unseen">{t().watched.dayChange}</span>
            <Gain text={formatPercent(dayChange.percent, language())} />
          {/if}
          <span class="hint">{t().overview.priceOf(dateText(last.date))}</span>
        </p>
      {/if}
    </div>
    {#if !isPhone.current}{@render trading()}{/if}
  </header>
  {#if account}
    <p class="hint spaced">{t().accounts.only(accountName(account))}</p>
  {/if}
  {#if entities.accounts.length === 0}
    <p class="hint">{t().transactions.needsAccount}</p>
  {/if}
  {#if update.available && name !== null}
    <div class="update">
      <p class="hint">{t().link.onlyCurrent}</p>
      <button
        onclick={() => {
          open(() => (dialog = "another"));
        }}
      >
        {t().link.another}
      </button>
    </div>
  {/if}
  <p class="hint outcome" role="status">
    {added === "alert"
      ? t().alerts.added
      : added === "transaction"
        ? t().transactions.added
        : ""}
  </p>

  {#if showsSettings}
    <section class="settings" aria-label={texts.settings}>
      {#if update.available}
        <p class="hint">
          {listing ? t().link.linked(listingText(listing)) : t().link.none}
        </p>
      {/if}
      <div class="actions start">
        {#if update.available}
          <button
            onclick={() => {
              open(() => (dialog = "link"));
            }}
          >
            {t().link.add}
          </button>
          {#if listing}
            <button
              onclick={() => {
                open(() => (dialog = "unlink"));
              }}
            >
              {t().link.remove}
            </button>
          {/if}
        {/if}
        <button
          onclick={() => {
            open(() => (dialog = "alert"));
          }}
        >
          {t().alerts.create}
        </button>
        <WatchButton {asset} />
        <RowActions
          name={asset.name}
          onedit={() => {
            open(() => (dialog = "edit"));
          }}
          ondelete={() => {
            open(() => (dialog = "delete"));
          }}
        />
      </div>
      <p class="hint">{texts.watchHint}</p>
      <!-- A failure is told below. -->
      {#await loading then}
        <DatedList
          bind:this={list}
          title={t().market.byHand}
          addLabel={t().market.addPrice}
          empty={prices.length > 0 ? t().market.noneByHand : t().market.noPrice}
          items={byHand}
          size={BY_HAND}
          text={(item: Price | Deleted) =>
            isDeleted(item) ? t().market.deleted : priceText(item)}
          warning={listing ? t().market.staysDeleted : ""}
          isGone={isDeleted}
          onadd={() => (editingPrice = {})}
          onedit={(item: Price | Deleted) => {
            if (!isDeleted(item)) editingPrice = { price: item };
          }}
          onrestore={listing &&
            ((item: Price | Deleted) => {
              restore(item.date, isDeleted(item) ? undefined : item);
            })}
          remove={({ date }: Price | Deleted) => removePrice(date)}
        />
        <DatedList
          title={t().market.splits}
          addLabel={t().market.addSplit}
          empty={t().market.noSplit}
          items={splits}
          text={(split: Split) =>
            t().market.ratio(split.numerator, split.denominator)}
          onadd={() => (editingSplit = { split: null })}
          onedit={(split: Split) => (editingSplit = { split })}
          remove={({ date }: Split) => api.deleteSplit(asset.id, date)}
          change={({ date }: Split) => {
            return { kind: "delete_split", asset: asset.id, date };
          }}
          onremoved={afterChange}
        />
      {:catch}{/await}
    </section>
  {/if}
  {#await loading then}
    <p class="hint outcome" role="status">{outcome}</p>
    {#if prices.length > 0}
      <PriceEvolution
        bind:this={evolution}
        {asset}
        {prices}
        {deleted}
        isLinked={listing !== undefined}
        hasHistory={name === null}
        low={isPhone.current}
        onadd={(date: string) => (editingPrice = { date })}
        onedit={(price: Price) => (editingPrice = { price })}
        ondelete={(price: Price) => (deletingPrice = price)}
        onrestore={(date: string) => {
          restore(
            date,
            prices.find((price) => price.date === date),
          );
        }}
      />
    {:else if !showsSettings}
      <div class="update">
        <p class="hint">{t().market.noPrice}</p>
        <button onclick={() => (editingPrice = {})}>
          {t().market.addPrice}
        </button>
      </div>
    {/if}
  {:catch error}
    <p class="error" role="alert">{errorText(error)}</p>
    <button onclick={() => (loading = load())}>{t().actions.retry}</button>
  {/await}

  <AssetHoldings
    asset={asset.id}
    {overview}
    {loaded}
    version={result}
    {isTraded}
    onsell={sellAll}
    oncorrected={refresh}
  />
  <AssetOperations
    asset={asset.id}
    onopen={(entry: Entry) => {
      open(() => (operation = entry));
    }}
    onaddincome={() => {
      open(() => (addingIncome = true));
    }}
  />
  {#if tags || note}
    <section aria-labelledby="notes-title">
      <h2 id="notes-title">{texts.notes}</h2>
      {#if tags}<p>{t().actions.of(t().tags.title, tags)}</p>{/if}
      {#if note}<p class="whole-note"><bdi>{note}</bdi></p>{/if}
    </section>
  {/if}
  {#if isPhone.current}{@render trading()}{/if}
</div>

{#if dialog === "link" || dialog === "another"}
  <LinkForm
    {asset}
    query={dialog === "another" ? (name ?? "") : ""}
    onclose={closeForm}
  />
{:else if dialog === "unlink"}
  <DeleteDialog
    title={t().actions.of(t().link.remove, asset.name)}
    label={t().link.remove}
    text={t().link.removeText}
    remove={() => api.unlinkAsset(asset.id)}
    onclose={closeForm}
  />
{:else if dialog === "alert"}
  <AlertForm
    status={null}
    asset={asset.id}
    onsaved={() => (added = "alert")}
    onclose={closeForm}
  />
{:else if dialog === "edit"}
  <AssetForm {asset} onclose={closeForm} />
{:else if dialog === "delete"}
  <DeleteDialog
    title={t().assets.delete}
    text={t().assets.deleteText(asset.name)}
    remove={() => api.deleteAsset(asset.id)}
    onclose={closeForm}
  />
{/if}
{#if trade}
  <TransactionForm
    transaction={null}
    asset={asset.id}
    {...trade}
    onsaved={onadded}
    onclose={closeForm}
  />
{/if}
{#if addingIncome}
  <IncomeForm
    asset={asset.id}
    account={accountFor(holdings)}
    onsaved={onadded}
    onclose={closeForm}
  />
{/if}
{#if operation}
  <OperationForm entry={operation} onclose={closeForm} />
{/if}
{#if editingPrice}
  {const { price, date } = $derived(editingPrice)}
  <ValueForm
    title={price ? t().market.editPrice : t().market.addPrice}
    field="price"
    asset={asset.id}
    {...price ? { date: price.date, value: price.price } : date && { date }}
    save={async (date: string, value: string) => {
      await api.setPrice({ asset: asset.id, date, price: value });
      await afterChange();
    }}
    onclose={() => (editingPrice = null)}
  />
{/if}
{#if deletingPrice}
  {const price = $derived(deletingPrice)}
  <DeleteDialog
    title={t().market.delete}
    text={[
      `${dateText(price.date)}, ${priceText(price)}`,
      ...(listing ? [t().market.staysDeleted] : []),
    ].join(". ")}
    remove={() => removePrice(price.date)}
    onclose={closePrice}
  />
{/if}
{#if restoring && listing}
  {const { date, price } = $derived(restoring)}
  <DeleteDialog
    title={t().market.restore}
    label={t().market.restore}
    text={t().market.restoreText(
      dateText(date),
      price,
      t().search.sources[listing.source],
    )}
    remove={async () => {
      await api.restorePrice(asset.id, date);
      restored = date;
      void startUpdate(asset.id);
      await load();
    }}
    onclose={closePrice}
  />
{/if}
{#if editingSplit}
  <SplitForm
    asset={asset.id}
    split={editingSplit.split}
    onsaved={afterChange}
    onclose={() => (editingSplit = null)}
  />
{/if}
