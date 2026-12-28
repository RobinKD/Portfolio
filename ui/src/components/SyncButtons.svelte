<script lang="ts">
  import { t } from "../lib/state.svelte";
  import { startSync, sync } from "../lib/sync.svelte";
</script>

{#if sync.state && sync.state.devices.length > 0}
  <div class="update">
    {#each sync.state.devices as { id, name } (id)}
      <button
        disabled={sync.state.activity !== null}
        onclick={() => startSync(id)}
      >
        {t().sync.with(name)}
      </button>
    {/each}
  </div>
{/if}
