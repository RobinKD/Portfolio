<script lang="ts">
  import { api, type KnownItem, type ManualValue } from "../lib/api";
  import { FormError } from "../lib/errors";
  import { formatMoney } from "../lib/exact";
  import { editDecimal, today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { dateText, readDecimal, reload, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    item: KnownItem;
    /** The value to correct, whose day stays. */
    value?: ManualValue | undefined;
    /** Asks only for the day on which it was sold or repaid. */
    ends?: boolean;
    /** Called once it is saved, before the dialog closes. */
    onsaved?: () => Promise<void>;
    onclose: () => void;
  }

  let { item, value, ends = false, onsaved, onclose }: Props = $props();

  // The dialog is created anew for each value.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    date: value?.date ?? today(),
    amount: editDecimal(value?.amount ?? "", language()),
  });

  const texts = $derived(t().property);
  const field = $derived(item.debt ? "owed" : "value");
  const title = $derived.by(() => {
    if (ends) return item.debt ? texts.endDebtTitle : texts.endTitle;
    return value ? texts.editValue : texts.addValue;
  });
  const last = $derived(
    item.current && !value
      ? texts.last(
          formatMoney(item.current.amount, item.currency, language()),
          dateText(item.current.date),
        )
      : "",
  );

  async function submit() {
    const amount = ends ? "0" : readDecimal(draft.amount, field);
    if (ends) {
      const values = await api.manualValues(item.id);
      if (values.some(({ date }) => date > draft.date))
        throw new FormError("later_values");
    }
    await api.setManualValue(item.id, { date: draft.date, amount });
    await reload();
    await onsaved?.();
    onclose();
  }
</script>

<FormDialog title={t().actions.of(title, item.name)} {submit} {onclose}>
  {#if !ends}
    <label>
      {t().withUnit(t().fields[field], item.currency)}
      <input bind:value={draft.amount} inputmode="decimal" autocomplete="off" />
    </label>
  {/if}
  <label>
    {t().fields.date}
    <input
      type="date"
      bind:value={draft.date}
      disabled={value !== undefined}
      required
    />
  </label>
  <p class="hint">
    {last}
    {ends ? texts.endText : item.debt ? texts.owedHint : texts.valueHint}
    {#if !value}{texts.replaces}{/if}
  </p>
</FormDialog>
