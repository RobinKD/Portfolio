<script lang="ts">
  import { api, newId, type Transaction, TRANSACTION_KINDS } from "../lib/api";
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
    id: transaction?.id ?? newId(),
    account:
      transaction?.account ?? sale?.account ?? entities.accounts[0]?.id ?? "",
    asset: transaction?.asset ?? sale?.asset ?? entities.assets[0]?.id ?? "",
    kind: transaction?.kind ?? (sale ? "sell" : "buy"),
    date: transaction?.date ?? sale?.date ?? today(),
    quantity: editDecimal(
      transaction?.quantity ?? sale?.quantity ?? "",
      language(),
    ),
    time: transaction?.time ?? null,
    unitPrice: editDecimal(transaction?.unitPrice ?? "", language()),
    fee: editDecimal(transaction?.fee ?? "0", language()),
    note: transaction?.note ?? "",
  });
  // svelte-ignore state_referenced_locally
  let isNew = transaction === null;
  const assetCurrency = $derived(
    entities.assets.find((asset) => asset.id === draft.asset)?.currency ??
      "EUR",
  );
  // An amount already saved keeps its currency.
  const priceCurrency = $derived(transaction?.priceCurrency ?? assetCurrency);
  const feeCurrency = $derived(transaction?.feeCurrency ?? assetCurrency);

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
    const entered = {
      ...draft,
      quantity: readDecimal(draft.quantity, "quantity"),
      unitPrice: readDecimal(draft.unitPrice, "unit_price"),
      priceCurrency,
      fee: readDecimal(draft.fee, "fee"),
      feeCurrency,
    };
    await api.saveTransaction(entered, isNew);
    // If only the refresh fails, saving again must change this entry.
    isNew = false;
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
    {t().withUnit(t().fields.unit_price, priceCurrency)}
    <input
      bind:value={draft.unitPrice}
      inputmode="decimal"
      autocomplete="off"
    />
  </label>
  <label>
    {t().withUnit(t().fields.fee, feeCurrency)}
    <input bind:value={draft.fee} inputmode="decimal" autocomplete="off" />
  </label>
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  {#if draft.kind === "sell" && transaction === null}
    <div>
      <button type="button" onclick={sellAll}>{t().overview.sellAll}</button>
      {#if sellAllError !== null}
        <p class="error" role="alert">{errorText(sellAllError)}</p>
      {/if}
    </div>
  {/if}
  <p class="hint">{t().transactions.hint}</p>
</FormDialog>
