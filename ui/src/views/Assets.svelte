<script lang="ts">
  import AssetForm from "../components/AssetForm.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import RowActions from "../components/RowActions.svelte";
  import { api, type Asset } from "../lib/api";
  import Market from "./Market.svelte";
  import { entities, t } from "../lib/state.svelte";

  let editing = $state.raw<{ asset: Asset | null } | null>(null);
  let opened = $state.raw<Asset | null>(null);
  let deleting = $state.raw<Asset | null>(null);
</script>

{#if opened}
  <Market asset={opened} onback={() => (opened = null)} />
{:else}
  <header>
    <h1>{t().nav.assets}</h1>
    <button class="primary" onclick={() => (editing = { asset: null })}>
      {t().actions.add}
    </button>
  </header>

  {#if entities.assets.length === 0}
    <p class="empty">{t().assets.empty}</p>
  {:else}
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
            <th scope="row">{asset.name}</th>
            <td data-label={t().fields.symbol}>{asset.symbol ?? "–"}</td>
            <td data-label={t().fields.kind}>{t().assets.kinds[asset.kind]}</td>
            <td data-label={t().fields.currency}>{asset.currency}</td>
            <td class="row-actions">
              <button
                aria-label={t().actions.of(t().market.open, asset.name)}
                onclick={() => (opened = asset)}
              >
                {t().market.open}
              </button>
              <RowActions
                name={asset.name}
                onedit={() => (editing = { asset })}
                ondelete={() => (deleting = asset)}
              />
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/if}

{#if editing}
  <AssetForm asset={editing.asset} onclose={() => (editing = null)} />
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
