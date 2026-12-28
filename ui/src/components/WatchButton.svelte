<script lang="ts">
  import { api, type Asset } from "../lib/api";
  import {
    entities,
    errorText,
    isWatched,
    reload,
    t,
  } from "../lib/state.svelte";
  import { updateAfterChange } from "../lib/update.svelte";

  interface Props {
    asset: Asset;
    /** The asset is followed or no longer is: this button may be gone. */
    onchanged?: () => void;
  }

  let { asset, onchanged }: Props = $props();

  let busy = false;
  let failure = $state.raw<unknown>(null);
  const watched = $derived(isWatched(asset.id));
  const label = $derived(watched ? t().watched.unwatch : t().watched.watch);

  async function toggle() {
    if (busy) return;
    busy = true;
    failure = null;
    const watch = !watched;
    try {
      await api.watchAsset(asset.id, watch);
      await reload();
      // The chart needs older prices than an asset without a transaction has.
      if (watch && entities.links[asset.id]) updateAfterChange(asset.id);
      onchanged?.();
    } catch (error) {
      failure = error;
    }
    busy = false;
  }
</script>

<button aria-label={t().actions.of(label, asset.name)} onclick={toggle}>
  {label}
</button>
{#if failure !== null}
  <p class="error" role="alert">{errorText(failure)}</p>
{/if}
