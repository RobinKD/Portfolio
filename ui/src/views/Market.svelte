<script lang="ts">
  import { tick } from "svelte";

  import AlertForm from "../components/AlertForm.svelte";
  import DatedList from "../components/DatedList.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import LinkForm from "../components/LinkForm.svelte";
  import PriceEvolution from "../components/PriceEvolution.svelte";
  import SplitForm from "../components/SplitForm.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import ValueForm from "../components/ValueForm.svelte";
  import WatchButton from "../components/WatchButton.svelte";
  import { checkAlerts } from "../lib/alerts.svelte";
  import { api, type Asset, type Price, type Split } from "../lib/api";
  import { formatPrice } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    dateText,
    entities,
    errorText,
    listingText,
    readWatched,
    t,
  } from "../lib/state.svelte";
  import {
    afterUpdates,
    startUpdate,
    update,
    withoutHistory,
  } from "../lib/update.svelte";

  interface Props {
    asset: Asset;
    onback: () => void;
  }

  let { asset, onback }: Props = $props();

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
    "link" | "another" | "unlink" | "alert" | "transaction" | null
  >(null);
  /** What was just added from here. */
  let added = $state<"alert" | "transaction" | null>(null);
  let lastLoad = 0;
  let loading = $state(load());
  const listing = $derived(entities.links[asset.id]);
  const name = $derived(withoutHistory(asset.id));

  $effect(() => {
    // An update brought new prices. A failure is shown when the asset is opened again.
    if (afterUpdates() > 0) load().catch(() => undefined);
  });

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
    for (const place of [evolution, list])
      if (document.activeElement === document.body) place?.focus();
  }
</script>

<header>
  <h1>{asset.name}</h1>
  <button onclick={onback}>{t().actions.back}</button>
</header>

{#if update.available}
  <div class="update">
    <p class="hint">
      {listing ? t().link.linked(listingText(listing)) : t().link.none}
    </p>
    <button onclick={() => (dialog = "link")}>{t().link.add}</button>
    {#if listing}
      <button onclick={() => (dialog = "unlink")}>{t().link.remove}</button>
    {/if}
  </div>
  {#if name !== null}
    <div class="update">
      <p class="hint">{t().link.onlyCurrent}</p>
      <button onclick={() => (dialog = "another")}>{t().link.another}</button>
    </div>
  {/if}
{/if}

<div class="actions start">
  <WatchButton {asset} />
  <button
    onclick={() => {
      dialog = "alert";
      added = null;
    }}
  >
    {t().alerts.create}
  </button>
  <button
    disabled={entities.accounts.length === 0}
    onclick={() => {
      dialog = "transaction";
      added = null;
    }}
  >
    {t().transactions.create}
  </button>
</div>
{#if entities.accounts.length === 0}
  <p class="hint">{t().transactions.needsAccount}</p>
{/if}
<p class="hint outcome" role="status">
  {added === "alert"
    ? t().alerts.added
    : added === "transaction"
      ? t().transactions.added
      : ""}
</p>

{#await loading then}
  {#if prices.length > 0}
    <PriceEvolution
      bind:this={evolution}
      {asset}
      {prices}
      {deleted}
      isLinked={listing !== undefined}
      hasHistory={name === null}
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
  {/if}
  <p class="hint outcome" role="status">{outcome}</p>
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
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
  <button onclick={() => (loading = load())}>{t().actions.retry}</button>
{/await}

{#if dialog === "link" || dialog === "another"}
  <LinkForm
    {asset}
    query={dialog === "another" ? (name ?? "") : ""}
    onclose={() => (dialog = null)}
  />
{:else if dialog === "unlink"}
  <DeleteDialog
    title={t().actions.of(t().link.remove, asset.name)}
    label={t().link.remove}
    text={t().link.removeText}
    remove={() => api.unlinkAsset(asset.id)}
    onclose={() => (dialog = null)}
  />
{/if}
{#if dialog === "alert"}
  <AlertForm
    status={null}
    asset={asset.id}
    onsaved={() => (added = "alert")}
    onclose={() => (dialog = null)}
  />
{/if}
{#if dialog === "transaction"}
  <TransactionForm
    transaction={null}
    asset={asset.id}
    onsaved={() => {
      added = "transaction";
      // Its mark on the chart. A failure is shown when the asset is opened again.
      load().catch(() => undefined);
    }}
    onclose={() => (dialog = null)}
  />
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
