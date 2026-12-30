<script lang="ts">
  import {
    api,
    type BlockedSale,
    type Change,
    type Currency,
    newId,
    type Transaction,
    TRANSACTION_KINDS,
    type TransactionKind,
  } from "../lib/api";
  import { tick } from "svelte";

  import { blockedTexts, blockersOf } from "../lib/blocked";
  import { FieldError } from "../lib/errors";
  import { formatQuantity } from "../lib/exact";
  import { editDecimal, isSome, today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    assetsToEnter,
    accountOfNew,
    entities,
    errorText,
    readDecimal,
    reload,
    t,
  } from "../lib/state.svelte";
  import { saveParts, TagDraft } from "../lib/drafts.svelte";
  import { updateAfterChange } from "../lib/update.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import PriceField from "./PriceField.svelte";
  import SalesDialog from "./SalesDialog.svelte";
  import TagField from "./TagField.svelte";

  interface Props {
    transaction: Transaction | null;
    /** Holding to sell or buy back completely, with the date and the quantity to fill in. */
    sale?: {
      account: string;
      asset: string;
      date: string;
      quantity: string;
      short: boolean;
    };
    /** The kind of a new one. */
    kind?: TransactionKind;
    /** The asset of a new one. */
    asset?: string;
    /** The account of a new one, instead of the one shown. */
    account?: string | undefined;
    /** Day of a new transaction, instead of today. */
    date?: string | undefined;
    /** Asks to delete what is edited. */
    ondelete?: (() => void) | undefined;
    /** Called as soon as it is saved, even if the refresh then fails. */
    onsaved?: (date: string, account: string) => void;
    onclose: () => void;
  }

  let {
    transaction,
    sale,
    kind,
    asset,
    account,
    date,
    ondelete,
    onsaved,
    onclose,
  }: Props = $props();

  // The dialog is created anew for each transaction.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: transaction?.id ?? newId(),
    account: transaction?.account ?? sale?.account ?? account ?? accountOfNew(),
    asset:
      transaction?.asset ??
      sale?.asset ??
      asset ??
      assetsToEnter()[0]?.id ??
      "",
    kind:
      transaction?.kind ??
      (sale ? (sale.short ? "buy_back" : "sell") : (kind ?? "buy")),
    date: transaction?.date ?? sale?.date ?? date ?? today(),
    quantity: editDecimal(
      transaction?.quantity ?? sale?.quantity ?? "",
      language(),
    ),
    time: transaction?.time ?? "",
    unitPrice: editDecimal(transaction?.unitPrice ?? "", language()),
    fee: editDecimal(transaction?.fee ?? "0", language()),
    note: transaction?.note ?? "",
  });
  const tags = new TagDraft("transaction", draft.id);
  // svelte-ignore state_referenced_locally
  let isNew = transaction === null;
  const assetCurrency = $derived(
    entities.assets.find((asset) => asset.id === draft.asset)?.currency ??
      "EUR",
  );
  /** Those saved or chosen. Otherwise, the fee follows the price and the price follows the asset. */
  // svelte-ignore state_referenced_locally
  const chosen = $state<{ price: Currency | null; fee: Currency | null }>({
    price: transaction?.priceCurrency ?? null,
    fee: transaction?.feeCurrency ?? null,
  });
  const priceCurrency = $derived(chosen.price ?? assetCurrency);
  const feeCurrency = $derived(chosen.fee ?? priceCurrency);
  const time = $derived(draft.time || null);
  let timeInput = $state<HTMLInputElement>();

  const named = (items: { id: string; name: string }[]) =>
    items.map(({ id, name }) => ({ value: id, label: name }));

  const isShort = $derived(
    draft.kind === "short_sell" || draft.kind === "buy_back",
  );
  let closeAllError = $state.raw<unknown>(null);

  /** Fills in all that is held, or all that is owed for a buy back. */
  async function closeAll() {
    closeAllError = null;
    try {
      const { account, asset, date } = draft;
      const { quantity, short } = await api.heldUnits(account, asset, date);
      const all = short === isShort ? quantity : "0";
      draft.quantity = editDecimal(all, language());
    } catch (error) {
      closeAllError = error;
    }
  }

  let quantityInput: HTMLInputElement;
  /** The change that other sales block, and these. */
  let blocked = $state.raw<{
    change: Change;
    sales: BlockedSale[];
    date: string;
  } | null>(null);
  /** What a sale that was refused can sell at most, and which one it was. */
  let most = $state.raw<{ quantity: string; sale: string } | null>(null);
  const sold = $derived(
    [draft.kind, draft.account, draft.asset, draft.date].join(),
  );

  function fill(quantity: string) {
    draft.quantity = editDecimal(quantity, language());
    most = null;
    // The button is gone.
    quantityInput.focus();
  }

  /** Whether other days, another asset or another currency now need prices or rates. */
  const needsPrices = () =>
    transaction?.date !== draft.date ||
    transaction.asset !== draft.asset ||
    transaction.priceCurrency !== priceCurrency ||
    transaction.feeCurrency !== feeCurrency;

  async function submit() {
    // Without its minutes, a time on screen reads as an empty field.
    if (timeInput?.validity.badInput) throw new FieldError("invalid", "time");
    tags.add();
    const entered = {
      ...draft,
      time,
      quantity: readDecimal(draft.quantity, "quantity"),
      unitPrice: readDecimal(draft.unitPrice, "unit_price"),
      priceCurrency,
      fee: readDecimal(draft.fee, "fee"),
      feeCurrency,
    };
    most = null;
    try {
      await api.saveTransaction(entered, isNew);
    } catch (error) {
      const change: Change = { kind: "save", transaction: entered, isNew };
      const blockers = await blockersOf(change, error);
      if (!blockers) throw error;
      const { own, sales } = blockers;
      if (own === null) {
        blocked = { change, sales, date: entered.date };
        return;
      }
      if (isSome(own)) most = { quantity: own, sale: sold };
      throw error;
    }
    await finish(entered.date);
  }

  async function finish(date: string) {
    // If only the refresh fails, saving again must change this entry.
    isNew = false;
    onsaved?.(date, draft.account);
    const failure = await saveParts("transaction", draft.id, { tags });
    await reload();
    if (needsPrices()) updateAfterChange(draft.asset);
    if (failure) throw failure;
    blocked = null;
    // One after the other, so that the focus ends on what opened this form.
    await tick();
    onclose();
  }
</script>

<FormDialog
  title={transaction ? t().transactions.edit : t().transactions.add}
  changed={tags.isChanged}
  committed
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
  {#if draft.kind === "short_sell"}
    <p class="hint">{t().transactions.shortHint}</p>
  {:else if draft.kind === "buy_back"}
    <p class="hint">{t().transactions.buyBackHint}</p>
  {/if}
  <Choice
    label={t().fields.asset}
    bind:value={draft.asset}
    options={named(assetsToEnter())}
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
    {t().optional(t().fields.time)}
    <input type="time" bind:value={draft.time} bind:this={timeInput} />
  </label>
  <label>
    {t().fields.quantity}
    <input
      bind:value={draft.quantity}
      bind:this={quantityInput}
      inputmode="decimal"
      autocomplete="off"
    />
  </label>
  <PriceField
    bind:value={draft.unitPrice}
    bind:currency={() => priceCurrency, (code) => (chosen.price = code)}
    asset={draft.asset}
    date={draft.date}
    {time}
    automatic={transaction === null}
  />
  <AmountField
    label={t().fields.fee}
    bind:value={draft.fee}
    bind:currency={() => feeCurrency, (code) => (chosen.fee = code)}
  />
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  <TagField draft={tags} />
  {#if (draft.kind === "sell" || draft.kind === "buy_back") && transaction === null}
    <div>
      <button type="button" onclick={closeAll}>
        {isShort ? t().overview.buyBackAll : t().overview.sellAll}
      </button>
      {#if closeAllError !== null}
        <p class="error" role="alert">{errorText(closeAllError)}</p>
      {/if}
    </div>
  {/if}
  <p class="hint">{t().transactions.hint}</p>
  {#if ondelete}
    <div>
      <button type="button" class="remove" onclick={ondelete}>
        {t().actions.delete}
      </button>
    </div>
  {/if}
  <!-- Next to the error, which can be far below the quantity. -->
  {#if most?.sale === sold}
    {const { quantity } = $derived(most)}
    <div class="update">
      <p>
        {blockedTexts(draft.kind).held(formatQuantity(quantity, language()))}
      </p>
      <button
        type="button"
        onclick={() => {
          fill(quantity);
        }}
      >
        {t().blocked.fill}
      </button>
    </div>
  {/if}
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
