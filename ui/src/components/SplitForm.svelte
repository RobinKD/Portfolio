<script lang="ts">
  import { tick } from "svelte";

  import { api, type BlockedSale, type Change, type Split } from "../lib/api";
  import { blockersOf } from "../lib/blocked";
  import { today } from "../lib/format";
  import { readDecimal, reload, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import SalesDialog from "./SalesDialog.svelte";

  interface Props {
    asset: string;
    split: Split | null;
    onsaved: () => Promise<void>;
    onclose: () => void;
  }

  let { asset, split, onsaved, onclose }: Props = $props();

  // The dialog is created anew for each split.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    asset,
    date: split?.date ?? today(),
    numerator: split?.numerator ?? "",
    denominator: split?.denominator ?? "1",
  });

  // svelte-ignore state_referenced_locally
  let savedDate = split?.date ?? null;

  /** The change that sales block, and these. */
  let blocked = $state.raw<{
    change: Change;
    sales: BlockedSale[];
    date: string;
  } | null>(null);

  async function submit() {
    const { numerator, denominator } = draft;
    const read = {
      ...draft,
      numerator: readDecimal(numerator, "numerator"),
      denominator: readDecimal(denominator, "denominator"),
    };
    try {
      await api.saveSplit(read, savedDate);
    } catch (error) {
      const change: Change = {
        kind: "save_split",
        split: read,
        oldDate: savedDate,
      };
      const blockers = await blockersOf(change, error);
      if (!blockers) throw error;
      blocked = { change, sales: blockers.sales, date: read.date };
      return;
    }
    await finish(read.date);
  }

  async function finish(date: string) {
    // If only the refresh fails, saving again must change this entry.
    savedDate = date;
    await onsaved();
    // The sales changed with it.
    if (blocked) await reload();
    blocked = null;
    await tick();
    onclose();
  }
</script>

<FormDialog
  title={split ? t().market.editSplit : t().market.addSplit}
  {submit}
  {onclose}
>
  <label>
    {t().fields.date}
    <input type="date" bind:value={draft.date} required />
  </label>
  <label>
    {t().fields.denominator}
    <input
      bind:value={draft.denominator}
      inputmode="numeric"
      autocomplete="off"
    />
  </label>
  <label>
    {t().fields.numerator}
    <input
      bind:value={draft.numerator}
      inputmode="numeric"
      autocomplete="off"
    />
  </label>
  <p class="hint">{t().market.splitHint}</p>
</FormDialog>

{#if blocked}
  {const { change, sales, date } = $derived(blocked)}
  <SalesDialog
    {change}
    {sales}
    onsaved={() => finish(date)}
    onclose={(saved: boolean) => {
      blocked = null;
      if (saved) onclose();
    }}
  />
{/if}
