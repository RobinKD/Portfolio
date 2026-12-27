<script lang="ts">
  import { api, type Asset, type Found } from "../lib/api";
  import { listingText, reload, t } from "../lib/state.svelte";
  import { startUpdate } from "../lib/update.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Search from "./Search.svelte";

  interface Props {
    asset: Asset;
    onclose: () => void;
  }

  let { asset, onclose }: Props = $props();

  let chosen = $state.raw<Found | null>(null);

  async function submit() {
    if (!chosen) return;
    await api.linkAsset(asset.id, chosen.listing);
    await reload();
    void startUpdate(asset.id);
    onclose();
  }
</script>

<FormDialog
  title={t().actions.of(t().link.add, asset.name)}
  submitLabel={chosen ? t().link.add : null}
  {submit}
  {onclose}
>
  {#if chosen}
    <p>{chosen.name}<br />{listingText(chosen.listing)}</p>
    <p class="hint">{t().link.replaces}</p>
  {:else}
    <Search
      currency={asset.currency}
      onchoose={(found: Found) => (chosen = found)}
    />
  {/if}
</FormDialog>
