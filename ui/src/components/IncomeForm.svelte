<script lang="ts">
  import {
    api,
    type Currency,
    type Income,
    INCOME_KINDS,
    type IncomeKind,
    newId,
    type ProposedDividend,
    type Transaction,
  } from "../lib/api";
  import { editDecimal, today } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    assetsToEnter,
    accountName,
    accountOfNew,
    assetName,
    dateText,
    entities,
    hasShortSales,
    isCost,
    readDecimal,
    reload,
    t,
  } from "../lib/state.svelte";
  import { saveParts, TagDraft } from "../lib/drafts.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import TagField from "./TagField.svelte";

  interface Props {
    /** Entry to edit. */
    income?: Income | null;
    /** Reported dividend to confirm, whose account and asset are known. */
    proposed?: ProposedDividend | null;
    /** The kind of a new entry, instead of the most likely one. */
    kind?: IncomeKind;
    /** The asset and the account of a new entry. */
    asset?: string;
    account?: string | undefined;
    /** Day of a new entry, instead of today. */
    date?: string | undefined;
    /** Asks to delete what is edited. */
    ondelete?: (() => void) | undefined;
    /** Called as soon as it is saved, even if the refresh then fails. */
    onsaved?: (date: string, account: string) => void;
    onclose: (saved: boolean) => void;
  }

  let {
    income = null,
    proposed = null,
    kind,
    asset,
    account,
    date,
    ondelete,
    onsaved,
    onclose,
  }: Props = $props();

  // The dialog is created anew for each entry.
  // svelte-ignore state_referenced_locally
  const known = income ?? proposed;
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: income?.id ?? proposed?.incomeId ?? newId(),
    kind:
      income?.kind ??
      kind ??
      (proposed?.owed
        ? "owed_dividend"
        : known || entities.assets.length > 0
          ? "dividend"
          : "interest"),
    account: known?.account ?? account ?? accountOfNew(),
    // Empty for interest that is not of an asset.
    asset: known
      ? (known.asset ?? "")
      : (asset ?? assetsToEnter()[0]?.id ?? ""),
    date: income?.date ?? proposed?.exDate ?? date ?? today(),
    gross: editDecimal(known?.gross ?? "", language()),
    tax: editDecimal(income?.tax ?? proposed?.usualTax ?? "0", language()),
    note: income?.note ?? "",
  });
  const tags = new TagDraft("income", draft.id);
  // svelte-ignore state_referenced_locally
  let isNew = income === null;
  let chosen = $state<Currency | null>(known?.currency ?? null);
  /** Until the user chooses, that of the asset, or of the account without one. */
  const currency = $derived(
    chosen ??
      entities.assets.find(({ id }) => id === draft.asset)?.currency ??
      entities.accounts.find(({ id }) => id === draft.account)?.currency ??
      "EUR",
  );
  const texts = $derived(t().income);
  const reported = $derived(t().reportedDividend);
  const isPaid = $derived(isCost(draft.kind));
  // Without a short sale, there is nothing to pay for one.
  const kinds = $derived(
    INCOME_KINDS.filter(
      (kind) => !isCost(kind) || hasShortSales() || kind === income?.kind,
    ),
  );

  const shortSales = $derived(
    entities.transactions.filter(({ kind }) => kind === "short_sell"),
  );
  /** A cost is one of an asset sold short. */
  const assets = $derived(
    isPaid
      ? entities.assets.filter(
          ({ id }) =>
            id === income?.asset ||
            shortSales.some(({ asset }) => asset === id),
        )
      : assetsToEnter(),
  );

  /**
   * The asset of the last short sale of the account, unless the chosen one has one. Without any in
   * the account, a new entry goes to the account of the last one; an earlier entry stays in its own.
   */
  function chooseShort() {
    const own = shortSales.filter(({ account }) => account === draft.account);
    if (own.some(({ asset }) => asset === draft.asset)) return;
    const choices = own.length > 0 || income ? own : shortSales;
    const last = choices.reduce<Transaction | null>(
      (latest, sale) => (latest && latest.date >= sale.date ? latest : sale),
      null,
    );
    if (last) ({ account: draft.account, asset: draft.asset } = last);
  }

  // svelte-ignore state_referenced_locally
  if (kind && isCost(kind)) chooseShort();

  const named = (items: { id: string; name: string }[]) =>
    items.map(({ id, name }) => ({ value: id, label: name }));

  async function submit() {
    tags.add();
    const entered = {
      ...draft,
      gross: readDecimal(draft.gross, "gross"),
      // Nothing is withheld from what is paid.
      tax: isPaid ? "0" : readDecimal(draft.tax, "tax"),
      currency,
    };
    // Once confirmed, it is an income like the others.
    if (proposed && isNew) {
      const { account, asset, exDate, owed } = proposed;
      const { date, gross, tax, note } = entered;
      await api.confirmDividends([
        { account, asset, exDate, owed, date, gross, tax, currency, note },
      ]);
    } else {
      await api.saveIncome({ ...entered, asset: draft.asset || null }, isNew);
    }
    // If only the refresh fails, saving again must change this entry.
    isNew = false;
    onsaved?.(entered.date, entered.account);
    const failure = await saveParts("income", draft.id, { tags });
    await reload();
    if (failure) throw failure;
    onclose(true);
  }
</script>

<FormDialog
  title={proposed
    ? reported.confirmTitle
    : income
      ? isCost(income.kind)
        ? texts.editCost
        : texts.edit
      : hasShortSales()
        ? texts.addAnyTitle
        : texts.addTitle}
  submitLabel={proposed ? reported.save : t().actions.save}
  changed={tags.isChanged}
  committed
  {submit}
  onclose={() => {
    // It can be saved even if the refresh failed.
    onclose(!isNew);
  }}
>
  {#if proposed}
    <p>
      {reported.found(
        assetName(proposed.asset),
        accountName(proposed.account),
        dateText(proposed.exDate),
      )}
    </p>
    {#if proposed.owed}<p>{reported.owed}</p>{/if}
  {:else}
    <Choice
      label={t().fields.kind}
      bind:value={draft.kind}
      options={kinds.map((kind) => ({
        value: kind,
        label: texts.kinds[kind],
      }))}
      onchange={() => {
        // Interest rarely has an asset; everything else always does.
        if (draft.kind === "interest") draft.asset = "";
        else if (isCost(draft.kind)) chooseShort();
        else draft.asset ||= assetsToEnter()[0]?.id ?? "";
      }}
    />
    <Choice
      label={draft.kind === "interest"
        ? t().optional(t().fields.asset)
        : t().fields.asset}
      bind:value={draft.asset}
      options={[
        ...(draft.kind === "interest"
          ? [{ value: "", label: texts.noAsset }]
          : []),
        ...named(assets),
      ]}
    />
    <Choice
      label={t().fields.account}
      bind:value={draft.account}
      options={named(entities.accounts)}
    />
  {/if}
  <label>
    {t().fields.date}
    <input type="date" bind:value={draft.date} required />
  </label>
  <AmountField
    label={isPaid ? t().fields.amount : t().fields.gross}
    bind:value={draft.gross}
    bind:currency={() => currency, (code) => (chosen = code)}
  />
  {#if !isPaid}
    <label>
      {t().withUnit(t().fields.tax, currency)}
      <input bind:value={draft.tax} inputmode="decimal" autocomplete="off" />
    </label>
  {/if}
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  <TagField draft={tags} />
  <p class="hint">
    {proposed
      ? reported.dateHint
      : isPaid
        ? texts.costHints[
            draft.kind === "borrow_fee" ? "borrow_fee" : "owed_dividend"
          ]
        : texts.hint}
    {#if proposed?.usualTax}{reported.usualTax}{/if}
  </p>
  {#if ondelete}
    <div>
      <button type="button" class="remove" onclick={ondelete}>
        {t().actions.delete}
      </button>
    </div>
  {/if}
</FormDialog>
