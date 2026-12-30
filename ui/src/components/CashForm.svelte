<script lang="ts">
  import {
    api,
    CASH_KINDS,
    type CashEntry,
    type CashKind,
    type Currency,
    newId,
  } from "../lib/api";
  import { FormError } from "../lib/errors";
  import { formatGain, formatMoney } from "../lib/exact";
  import { editDecimal, isSome, parseDecimal, today } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language } from "../lib/settings.svelte";
  import {
    accountOfNew,
    chosenAccount,
    entities,
    readDecimal,
    reload,
    t,
  } from "../lib/state.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    entry: CashEntry | null;
    /** Called with the account it changes, the one shown if it is one of them. */
    onsaved?: (account: string) => void;
    onclose: () => void;
  }

  let { entry, onsaved, onclose }: Props = $props();

  const NOTHING = Promise.resolve(null);

  // The dialog is created anew for each entry.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: entry?.id ?? newId(),
    account: entry?.account ?? accountOfNew(),
    date: entry?.date ?? today(),
    amount: editDecimal(entry?.amount ?? "", language()),
    note: entry?.note ?? "",
  });
  /** The other half of a transfer. */
  const received = $state({
    id: newId(),
    account:
      entities.accounts.find(({ id }) => id !== draft.account)?.id ??
      draft.account,
  });
  // svelte-ignore state_referenced_locally
  let isNew = $state(entry === null);
  // svelte-ignore state_referenced_locally
  let wanted = $state<CashKind | "transfer" | null>(entry?.kind ?? null);
  // svelte-ignore state_referenced_locally
  let chosen = $state<Currency | null>(entry?.currency ?? null);
  let chosenReceived = $state<Currency | null>(null);
  let typedReceived = $state<string | null>(null);

  const currencyOf = (account: string) =>
    entities.accounts.find(({ id }) => id === account)?.currency ?? "EUR";
  const currency = $derived(chosen ?? currencyOf(draft.account));
  const receivedCurrency = $derived(
    chosenReceived ?? currencyOf(received.account),
  );
  /** What leaves arrives, unless it changes currency or the user says otherwise. */
  const receivedAmount = $derived(
    typedReceived ?? (receivedCurrency === currency ? draft.amount : ""),
  );

  const hasBalance = (id: string) =>
    entities.cash.some(
      ({ kind, account }) => kind === "balance" && account === id,
    );
  /** Until the user chooses, what the account needs first: nothing counts without a balance. */
  const kind = $derived(
    wanted ?? (hasBalance(draft.account) ? "deposit" : "balance"),
  );
  const transfers = $derived(kind === "transfer");

  const texts = $derived(t().cash);
  const accounts = $derived(
    entities.accounts.map(({ id, name }) => ({ value: id, label: name })),
  );
  const kinds = $derived(
    [
      ...CASH_KINDS.map((kind) => ({ value: kind, label: texts.kinds[kind] })),
      { value: "transfer" as const, label: texts.transfer },
      // Once saved, each half of a transfer is an entry of its own: neither must be left behind.
    ].filter(({ value }) => isNew || (value === "transfer") === transfers),
  );
  const isBalance = $derived(kind === "balance");
  const isFollowed = $derived(
    [draft.account, ...(transfers ? [received.account] : [])].every(hasBalance),
  );

  const gap = $derived.by(() => {
    const amount = parseDecimal(draft.amount, language());
    return isBalance && amount.ok && draft.date !== ""
      ? api.cashGap({
          ...draft,
          kind: "balance",
          amount: amount.value,
          currency,
        })
      : NOTHING;
  });
  const loaded = latest(() => gap);
  const gapText = $derived.by(() => {
    if (!loaded.value || !loaded.isCurrent) return "";
    const { computed, difference, estimated } = loaded.value;
    return texts.gap(
      formatMoney(computed, currency, language()),
      formatGain(difference, currency, language()),
      estimated,
    );
  });

  /** Whether units sold short are still owed at the end of the day of the balance. */
  const owes = $derived.by(async () => {
    const { account, date } = draft;
    if (!isBalance || date === "") return false;
    const sales = entities.transactions.filter(
      (trade) =>
        trade.kind === "short_sell" &&
        trade.account === account &&
        trade.date <= date,
    );
    const assets = [...new Set(sales.map(({ asset }) => asset))];
    const units = await Promise.all(
      assets.map((asset) => api.heldUnits(account, asset, date)),
    );
    return units.some(({ quantity, short }) => short && isSome(quantity));
  });
  const owing = latest(() => owes);

  function entries(): CashEntry[] {
    const amount = readDecimal(draft.amount, "amount");
    const first = { ...draft, amount, currency };
    if (kind !== "transfer") return [{ ...first, kind }];
    if (draft.account === received.account && currency === receivedCurrency)
      throw new FormError("same_cash");
    return [
      { ...first, kind: "withdrawal" },
      {
        ...first,
        ...received,
        kind: "deposit",
        amount: readDecimal(receivedAmount, "received"),
        currency: receivedCurrency,
      },
    ];
  }

  async function submit() {
    await api.saveCash(entries(), isNew);
    // If only the refresh fails, saving again must change these entries.
    isNew = false;
    onsaved?.(
      transfers && received.account === chosenAccount()
        ? received.account
        : draft.account,
    );
    await reload();
    onclose();
  }
</script>

<FormDialog title={entry ? texts.edit : texts.addTitle} {submit} {onclose}>
  <Choice
    label={t().fields.kind}
    bind:value={() => kind, (chosen) => (wanted = chosen)}
    options={kinds}
  />
  <label>
    {t().fields.date}
    <input type="date" bind:value={draft.date} required />
  </label>
  <Choice
    label={transfers ? texts.from : t().fields.account}
    bind:value={draft.account}
    options={accounts}
  />
  <AmountField
    label={isBalance ? texts.balance : t().fields.amount}
    bind:value={draft.amount}
    bind:currency={() => currency, (code) => (chosen = code)}
    signed={isBalance}
  />
  {#if transfers}
    <Choice label={texts.to} bind:value={received.account} options={accounts} />
    <AmountField
      label={t().fields.received}
      bind:value={() => receivedAmount, (text) => (typedReceived = text)}
      bind:currency={() => receivedCurrency, (code) => (chosenReceived = code)}
    />
  {/if}
  <label>
    {t().optional(t().fields.note)}
    <input bind:value={draft.note} autocomplete="off" />
  </label>
  <p class="hint">
    {isBalance ? texts.balanceHint : texts.moveHint}
    {#if !isBalance && !isFollowed}{texts.notFollowed}{/if}
  </p>
  {#if owing.value && owing.isCurrent}
    <p class="hint" role="status">{texts.shortBalanceHint}</p>
  {/if}
  <p class="hint" role="status">{gapText}</p>
</FormDialog>
