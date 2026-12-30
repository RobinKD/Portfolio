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
    onsaved?: () => void;
    onclose: () => void;
  }

  let { item, onsaved, onclose }: Props = $props();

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
  /** The day of the first value of a new item, once both are saved. */
  let savedDate: string | null = null;

  const texts = $derived(t().property);
  const isDebt = $derived(
    ["mortgage", "loan", "other_debt"].includes(draft.kind),
  );
  const field = $derived(isDebt ? "owed" : "value");

  async function saveNew() {
    const value = { ...first, amount: readDecimal(first.amount, field) };
    if (savedDate === null) {
      await api.addManualItem({ ...draft }, value);
    } else {
      // Only the refresh failed: what was changed since must change this item and its value.
      await api.updateManualItem({ ...draft });
      await api.setManualValue(draft.id, value);
      if (savedDate !== value.date)
        await api.deleteManualValue(draft.id, savedDate);
    }
    savedDate = value.date;
  }

  async function submit() {
    if (item) await api.updateManualItem({ ...draft });
    else await saveNew();
    onsaved?.();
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
