<script lang="ts">
  import {
    api,
    CASH_KINDS,
    type CashEntry,
    type Currency,
    newId,
  } from "../lib/api";
  import { FormError } from "../lib/errors";
  import {
    editDecimal,
    formatGain,
    formatMoney,
    parseDecimal,
    today,
  } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { language } from "../lib/settings.svelte";
  import { entities, readDecimal, reload, t } from "../lib/state.svelte";
  import AmountField from "./AmountField.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    entry: CashEntry | null;
    onclose: () => void;
  }

  let { entry, onclose }: Props = $props();

  const NOTHING = Promise.resolve(null);

  // The dialog is created anew for each entry.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: entry?.id ?? newId(),
    kind:
      entry?.kind ??
      (entities.cash.some(({ kind }) => kind === "balance")
        ? "deposit"
        : "balance"),
    account: entry?.account ?? entities.accounts[0]?.id ?? "",
    date: entry?.date ?? today(),
    amount: editDecimal(entry?.amount ?? "", language()),
    note: entry?.note ?? "",
  });
  /** The other half of a transfer. */
  const received = $state({
    id: newId(),
    account: entities.accounts[1]?.id ?? entities.accounts[0]?.id ?? "",
  });
  // svelte-ignore state_referenced_locally
  let isNew = entry === null;
  let transfers = $state(false);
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

  const texts = $derived(t().cash);
  const accounts = $derived(
    entities.accounts.map(({ id, name }) => ({ value: id, label: name })),
  );
  const kinds = $derived([
    ...CASH_KINDS.map((kind) => ({ value: kind, label: texts.kinds[kind] })),
    // Each half of a transfer is then an entry of its own.
    ...(entry ? [] : [{ value: "transfer" as const, label: texts.transfer }]),
  ]);
  const isBalance = $derived(!transfers && draft.kind === "balance");
  const isFollowed = $derived(
    [draft.account, ...(transfers ? [received.account] : [])].every((id) =>
      entities.cash.some(
        ({ kind, account }) => kind === "balance" && account === id,
      ),
    ),
  );

  const gap = $derived.by(() => {
    const amount = parseDecimal(draft.amount, language());
    return isBalance && amount.ok && draft.date !== ""
      ? api.cashGap({ ...draft, amount: amount.value, currency })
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

  function entries(): CashEntry[] {
    const amount = readDecimal(draft.amount, "amount");
    const first = { ...draft, amount, currency };
    if (!transfers) return [first];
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
    await reload();
    onclose();
  }
</script>

<FormDialog title={entry ? texts.edit : texts.addTitle} {submit} {onclose}>
  <Choice
    label={t().fields.kind}
    bind:value={
      () => (transfers ? "transfer" : draft.kind),
      (kind) => {
        transfers = kind === "transfer";
        if (kind !== "transfer") draft.kind = kind;
      }
    }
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
  <p class="hint" role="status">{gapText}</p>
</FormDialog>
