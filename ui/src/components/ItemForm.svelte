<script lang="ts">
  import {
    api,
    CURRENCIES,
    ITEM_KINDS,
    type KnownItem,
    type ManualItem,
    newId,
  } from "../lib/api";
  import { today } from "../lib/format";
  import { readDecimal, reload, t } from "../lib/state.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    /** `null` for a new one, which starts with its first value. */
    item: KnownItem | null;
    onclose: () => void;
  }

  let { item, onclose }: Props = $props();

  // The dialog is created anew for each item.
  // svelte-ignore state_referenced_locally
  const draft = $state<ManualItem>({
    id: item?.id ?? newId(),
    name: item?.name ?? "",
    kind: item?.kind ?? "real_estate",
    currency: item?.currency ?? "EUR",
    note: item?.note ?? "",
  });
  const first = $state({ date: today(), amount: "" });
  // svelte-ignore state_referenced_locally
  let isNew = item === null;

  const texts = $derived(t().property);
  const isDebt = $derived(
    ["mortgage", "loan", "other_debt"].includes(draft.kind),
  );
  const field = $derived(isDebt ? "owed" : "value");

  async function submit() {
    if (isNew) {
      const amount = readDecimal(first.amount, field);
      await api.addManualItem({ ...draft }, { ...first, amount });
    } else {
      await api.updateManualItem({ ...draft });
    }
    // If only the refresh fails, saving again must change this item.
    isNew = false;
    await reload();
    onclose();
  }
</script>

<FormDialog title={item ? texts.edit : texts.add} {submit} {onclose}>
  <label>
    {t().fields.name}
    <input bind:value={draft.name} autocomplete="off" />
  </label>
  <Choice
    label={t().fields.kind}
    bind:value={draft.kind}
    options={ITEM_KINDS.map((kind) => ({
      value: kind,
      label: texts.kinds[kind],
    }))}
  />
  {#if item}
    <Choice
      label={t().fields.currency}
      bind:value={draft.currency}
      options={CURRENCIES.map((code) => ({ value: code, label: code }))}
    />
  {:else}
    <AmountField
      label={t().fields[field]}
      bind:value={first.amount}
      bind:currency={draft.currency}
    />
    <label>
      {t().fields.date}
      <input type="date" bind:value={first.date} required />
    </label>
  {/if}
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  {#if !item}
    <p class="hint">
      {isDebt ? texts.owedHint : texts.valueHint}
      {#if draft.kind === "savings"}{texts.savingsHint}{/if}
    </p>
  {/if}
  <p class="hint" role="status">
    {item && item.currency !== draft.currency
      ? texts.currencyHint(item.currency, draft.currency)
      : ""}
  </p>
</FormDialog>
