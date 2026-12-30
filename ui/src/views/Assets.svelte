<script lang="ts">
  import { tick } from "svelte";

  import AssetForm from "../components/AssetForm.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import NewAsset from "../components/NewAsset.svelte";
  import RowActions from "../components/RowActions.svelte";
  import RowLabels from "../components/RowLabels.svelte";
  import WatchButton from "../components/WatchButton.svelte";
  import WatchList from "../components/WatchList.svelte";
  import { api, type Asset } from "../lib/api";
  import Market from "./Market.svelte";
  import { entities, isWatched, t } from "../lib/state.svelte";

  let adding = $state(false);
  let editing = $state.raw<Asset | null>(null);
  let opened = $state.raw<Asset | null>(null);
  let deleting = $state.raw<Asset | null>(null);
  /** The button of each asset that opens it. */
  const openers = $state<Record<string, HTMLButtonElement | null>>({});
  /** Where the list was when an asset was opened. */
  let position = 0;

  async function open(asset: Asset) {
    position = scrollY;
    opened = asset;
    await tick();
    scrollTo(0, 0);
  }

  async function close() {
    opened = null;
    await tick();
    scrollTo(0, position);
  }
</script>

{#if opened}
  <Market asset={opened} onback={close} />
{:else}
  <header>
    <h1>{t().nav.assets}</h1>
    <button class="primary" onclick={() => (adding = true)}>
      {t().assets.add}
    </button>
  </header>

  <WatchList onopen={open} />

  {#if entities.assets.length === 0}
    <p class="empty">{t().assets.empty}</p>
  {:else}
    <section>
      <header><h2>{t().assets.all}</h2></header>
      <table>
        <thead>
          <tr>
            <th scope="col">{t().fields.name}</th>
            <th scope="col">{t().fields.symbol}</th>
            <th scope="col">{t().fields.kind}</th>
            <th scope="col">{t().fields.currency}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each entities.assets as asset (asset.id)}
            <tr>
              <th scope="row">
                {asset.name}
                <RowLabels kind="asset" id={asset.id} />
              </th>
              <td data-label={t().fields.symbol}>{asset.symbol ?? "–"}</td>
              <td data-label={t().fields.kind} class="kind">
                {t().assets.kinds[asset.kind]}
              </td>
              <td data-label={t().fields.currency}>{asset.currency}</td>
              <td class="row-actions">
                <button
                  bind:this={openers[asset.id]}
                  aria-label={t().actions.of(t().market.open, asset.name)}
                  onclick={() => open(asset)}
                >
                  {t().market.open}
                </button>
                <!-- Those that are followed have theirs above. -->
                {#if !isWatched(asset.id)}
                  <WatchButton
                    {asset}
                    onchanged={() => openers[asset.id]?.focus()}
                  />
                {/if}
                <RowActions
                  name={asset.name}
                  onedit={() => (editing = asset)}
                  ondelete={() => (deleting = asset)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
{/if}

{#if adding}
  <NewAsset onclose={() => (adding = false)} />
{/if}
{#if editing}
  <AssetForm asset={editing} onclose={() => (editing = null)} />
{/if}
{#if deleting}
  {const asset = $derived(deleting)}
  <DeleteDialog
    title={t().assets.delete}
    text={t().assets.deleteText(asset.name)}
    remove={() => api.deleteAsset(asset.id)}
    onclose={() => (deleting = null)}
  />
{/if}
