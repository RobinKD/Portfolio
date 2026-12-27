<script lang="ts">
  import { editDecimal, today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { entities, readDecimal, t } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  /** Form for a price or an exchange rate, which its day identifies. */
  interface Props {
    title: string;
    field: "price" | "rate";
    /** Asset of a price. */
    asset: string | null;
    date?: string;
    /** Current value. The date of a recorded value is fixed. */
    value?: string;
    save: (date: string, value: string) => Promise<void>;
    onclose: () => void;
  }

  let { title, field, asset, date, value, save, onclose }: Props = $props();

  // The dialog is created anew for each value.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    date: date ?? today(),
    value: editDecimal(value ?? "", language()),
  });
  const currency = $derived(
    entities.assets.find(({ id }) => id === asset)?.currency,
  );

  async function submit() {
    await save(draft.date, readDecimal(draft.value, field));
    onclose();
  }
</script>

<FormDialog {title} {submit} {onclose}>
  <label>
    {t().fields.date}
    <input
      type="date"
      bind:value={draft.date}
      disabled={value !== undefined}
      required
    />
  </label>
  <label>
    {currency ? t().withUnit(t().fields[field], currency) : t().fields[field]}
    <input bind:value={draft.value} inputmode="decimal" autocomplete="off" />
  </label>
  <p class="hint">
    {field === "price" ? t().market.priceHint : t().market.rateHint}
  </p>
</FormDialog>
