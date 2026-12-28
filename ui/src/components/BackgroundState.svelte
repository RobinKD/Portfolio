<script lang="ts">
  import {
    background,
    backgroundState,
    hasBackground,
    lacksBackground,
  } from "../lib/background.svelte";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    /** Whether to propose the checks if they are off. */
    offers?: boolean;
  }

  let { offers = false }: Props = $props();

  /** Whether the alerts are checked while the application is closed. */
  const state = $derived(
    hasBackground()
      ? backgroundState()
      : lacksBackground()
        ? "impossible"
        : "none",
  );
</script>

<div class="spaced">
  <p class="hint" role="status">{t().background.states[state]}</p>
  {#if background.failure !== null}
    <p class="error" role="alert">{errorText(background.failure)}</p>
  {/if}
  {#if state === "forbidden"}
    <div class="actions start">
      <button onclick={() => window.alertChecks?.allow()}>
        {t().background.allow}
      </button>
    </div>
  {:else if state === "off" && offers}
    <div class="actions start">
      <button onclick={() => (background.asking = true)}>
        {t().background.offer}
      </button>
    </div>
  {/if}
</div>
