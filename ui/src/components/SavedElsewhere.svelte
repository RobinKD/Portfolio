<script lang="ts">
  import {
    elsewhere,
    focusAdd,
    forgetSaved,
    type Saved,
  } from "../lib/saved.svelte";
  import { accountName, chosenAccount, t } from "../lib/state.svelte";

  /** Says where something was saved if the chosen account hides it. */
  let { onshow }: { onshow: (saved: Saved) => unknown } = $props();

  const saved = $derived(elsewhere());
  $effect(() => {
    if (saved && saved.shown !== chosenAccount()) forgetSaved();
  });
  $effect(() => forgetSaved);
</script>

<div role="status" class={{ notice: saved }}>
  {#if saved}
    <p>
      {saved.account
        ? t().accounts.savedElsewhere(
            accountName(saved.account),
            accountName(saved.shown),
          )
        : t().accounts.savedForAll(accountName(saved.shown))}
    </p>
    <div class="actions start">
      <button onclick={() => onshow(saved)}>
        {saved.account ? t().accounts.showSaved : t().accounts.showAll}
      </button>
      <button
        onclick={() => {
          forgetSaved();
          focusAdd();
        }}
      >
        {t().actions.close}
      </button>
    </div>
  {/if}
</div>
