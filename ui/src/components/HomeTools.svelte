<script lang="ts">
  import { hideAmounts, privacy } from "../lib/privacy.svelte";
  import { t } from "../lib/state.svelte";
  import { startSync, sync } from "../lib/sync.svelte";
  import { startUpdate, update } from "../lib/update.svelte";
  import Icon from "./Icon.svelte";
  import UpdateStatus from "./UpdateStatus.svelte";

  /** What acts on the whole home, and the last update, beside its title. */
</script>

{#if update.available}<UpdateStatus />{/if}
<div class="tools">
  <button
    type="button"
    aria-label={t().privacy.hide}
    title={t().privacy.hide}
    aria-pressed={privacy.hidden}
    onclick={() => {
      hideAmounts(!privacy.hidden);
    }}
  >
    <Icon name={privacy.hidden ? "unhide" : "hide"} />
  </button>
  {#if sync.state}
    {#each sync.state.devices as { id, name } (id)}
      <button
        type="button"
        aria-label={t().sync.with(name)}
        title={t().sync.with(name)}
        disabled={sync.state.activity !== null}
        onclick={() => startSync(id)}
      >
        <Icon name="sync" />
        <span>{name}</span>
      </button>
    {/each}
  {/if}
  {#if update.available}
    <button
      type="button"
      aria-label={t().update.start}
      title={t().update.start}
      disabled={update.running}
      onclick={() => startUpdate()}
    >
      <Icon name="refresh" />
    </button>
  {/if}
</div>
