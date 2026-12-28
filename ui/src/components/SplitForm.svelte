<script lang="ts">
  import { api, type Split } from "../lib/api";
  import { today } from "../lib/format";
  import { readDecimal, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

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

  async function submit() {
    const { numerator, denominator } = draft;
    const read = {
      ...draft,
      numerator: readDecimal(numerator, "numerator"),
      denominator: readDecimal(denominator, "denominator"),
    };
    await api.saveSplit(read, savedDate);
    // If only the refresh fails, saving again must change this entry.
    savedDate = draft.date;
    await onsaved();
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
