<script lang="ts">
  import { api, type Transaction, TRANSACTION_KINDS } from "../lib/api";
  import { editDecimal, today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    entities,
    errorText,
    readDecimal,
    reload,
    t,
  } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    transaction: Transaction | null;
    /** Holding to sell completely, with the date and the quantity to fill in. */
    sale?: { account: string; asset: string; date: string; quantity: string };
    onclose: () => void;
  }

  let { transaction, sale, onclose }: Props = $props();

  // The dialog is created anew for each transaction.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: transaction?.id ?? null,
    account:
      transaction?.account ?? sale?.account ?? entities.accounts[0]?.id ?? "",
    asset: transaction?.asset ?? sale?.asset ?? entities.assets[0]?.id ?? "",
    kind: transaction?.kind ?? (sale ? "sell" : "buy"),
    date: transaction?.date ?? sale?.date ?? today(),
    quantity: editDecimal(
      transaction?.quantity ?? sale?.quantity ?? "",
      language(),
    ),
    unitPrice: editDecimal(transaction?.unitPrice ?? "", language()),
    fee: editDecimal(transaction?.fee ?? "0", language()),
    note: transaction?.note ?? "",
  });
  const currency = $derived(
    entities.assets.find((asset) => asset.id === draft.asset)?.currency ?? "",
  );

  const named = (items: { id: string; name: string }[]) =>
    items.map(({ id, name }) => ({ value: id, label: name }));

  let sellAllError = $state.raw<unknown>(null);

  async function sellAll() {
    sellAllError = null;
    try {
      const { account, asset, date } = draft;
      const held = await api.heldQuantity(account, asset, date);
      draft.quantity = editDecimal(held, language());
    } catch (error) {
      sellAllError = error;
    }
  }

  async function submit() {
    await api.saveTransaction({
      ...draft,
      quantity: readDecimal(draft.quantity, "quantity"),
      unitPrice: readDecimal(draft.unitPrice, "unit_price"),
      fee: readDecimal(draft.fee, "fee"),
    });
    await reload();
    onclose();
  }
</script>

<FormDialog
  title={transaction ? t().transactions.edit : t().transactions.add}
  {submit}
  {onclose}
>
  <Choice
    label={t().fields.kind}
    bind:value={draft.kind}
    options={TRANSACTION_KINDS.map((kind) => ({
      value: kind,
      label: t().transactions.kinds[kind],
    }))}
  />
  <Choice
    label={t().fields.asset}
    bind:value={draft.asset}
    options={named(entities.assets)}
  />
  <Choice
    label={t().fields.account}
    bind:value={draft.account}
    options={named(entities.accounts)}
  />
  <label>
    {t().fields.date}
    <input type="date" bind:value={draft.date} required />
  </label>
  <label>
    {t().fields.quantity}
    <input bind:value={draft.quantity} inputmode="decimal" autocomplete="off" />
  </label>
  <label>
    {t().withUnit(t().fields.unit_price, currency)}
    <input
      bind:value={draft.unitPrice}
      inputmode="decimal"
      autocomplete="off"
    />
  </label>
  <label>
    {t().withUnit(t().fields.fee, currency)}
    <input bind:value={draft.fee} inputmode="decimal" autocomplete="off" />
  </label>
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  {#if draft.kind === "sell" && draft.id === null}
    <div>
      <button type="button" onclick={sellAll}>{t().overview.sellAll}</button>
      {#if sellAllError !== null}
        <p class="error" role="alert">{errorText(sellAllError)}</p>
      {/if}
    </div>
  {/if}
  <p class="hint">{t().transactions.hint}</p>
</FormDialog>
