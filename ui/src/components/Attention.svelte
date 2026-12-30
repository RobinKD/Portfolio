<script lang="ts">
  import { tick } from "svelte";

  import type { PendingSplit, ProposedDividend } from "../lib/api";
  import { t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import PendingDividends from "./PendingDividends.svelte";
  import PendingSplits from "./PendingSplits.svelte";

  /** What waits for an answer: one short row each, which opens the rest. */
  interface Props {
    splits: PendingSplit[];
    dividends: ProposedDividend[];
    /** Whether a single account is shown, while a split is about all of them. */
    ofAccount: boolean;
    onsplit: () => void;
    ondividend: () => void;
    /** The last one was answered, and its row is gone. */
    ondone: () => void;
  }

  let { splits, dividends, ofAccount, onsplit, ondividend, ondone }: Props =
    $props();

  const texts = $derived(t().overview);
  const counts = $derived({
    splits: splits.length,
    dividends: dividends.length,
  });
  const rows = $derived([
    { key: "splits" as const, name: texts.splitsToDecide(counts.splits) },
    {
      key: "dividends" as const,
      name: texts.dividendsToConfirm(counts.dividends),
    },
  ]);
  let opened = $state<keyof typeof counts | null>(null);

  // Otherwise the dialog would open by itself when the next one arrives.
  $effect(() => {
    if (opened === null || counts[opened] > 0) return;
    opened = null;
    void tick().then(ondone);
  });

  const onclose = () => (opened = null);
</script>

{#each rows as { key, name } (key)}
  {#if counts[key] > 0}
    <button
      type="button"
      class="todo waits"
      aria-haspopup="dialog"
      onclick={() => (opened = key)}
    >
      {name}
      <Icon name="next" />
    </button>
  {/if}
{/each}

{#if opened === "splits" && counts.splits > 0}
  <PendingSplits {splits} {ofAccount} onsaved={onsplit} {onclose} />
{:else if opened === "dividends" && counts.dividends > 0}
  <PendingDividends {dividends} onsaved={ondividend} {onclose} />
{/if}
