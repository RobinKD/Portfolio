<script lang="ts">
  import Choice from "../components/Choice.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import IncomeForm from "../components/IncomeForm.svelte";
  import Pages from "../components/Pages.svelte";
  import RowActions from "../components/RowActions.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import { api, type Income, type Transaction } from "../lib/api";
  import { formatPrice, formatQuantity, isSome } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    dateText,
    momentText,
    entities,
    t,
  } from "../lib/state.svelte";

  type Entry =
    | { date: string; transaction: Transaction; income?: never }
    | { date: string; income: Income; transaction?: never };

  const FILTERS = ["all", "trades", "incomes"] as const;

  let editing = $state.raw<{ transaction: Transaction | null } | null>(null);
  let editingIncome = $state.raw<{ income: Income | null } | null>(null);
  let deleting = $state.raw<Entry | null>(null);
  let filter = $state<(typeof FILTERS)[number]>("all");

  const ready = $derived(
    entities.accounts.length > 0 && entities.assets.length > 0,
  );
  const trades = $derived(
    entities.transactions.map((transaction): Entry => {
      return { date: transaction.date, transaction };
    }),
  );
  const incomes = $derived(
    entities.incomes.map((income): Entry => ({ date: income.date, income })),
  );
  /** With one kind only, there is nothing to choose. */
  const filtered = $derived(trades.length > 0 && incomes.length > 0);
  const shown = $derived(filtered ? filter : "all");
  // Both lists are sorted by date already, and those of one day keep their order.
  const newestFirst = $derived(
    [
      ...(shown === "incomes" ? [] : trades),
      ...(shown === "trades" ? [] : incomes),
    ]
      .sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0))
      .reverse(),
  );

  const describe = (entry: Entry) =>
    entry.income
      ? describeIncome(entry.income)
      : describeTransaction(entry.transaction);

  function describeIncome({ kind, asset, account, date }: Income): string {
    return t().income.deleteText(
      t().income.kinds[kind],
      asset === null ? accountName(account) : assetName(asset),
      dateText(date),
    );
  }

  function amounts({ gross, tax, currency }: Income): string {
    const money = (value: string) => formatPrice(value, currency, language());
    return t().income.amounts(money(gross), isSome(tax) ? money(tax) : null);
  }

  function describeTransaction(transaction: Transaction): string {
    return t().transactions.deleteText(
      t().transactions.kinds[transaction.kind],
      formatQuantity(transaction.quantity, language()),
      assetName(transaction.asset),
      dateText(transaction.date),
    );
  }
</script>

{#snippet transactionCells(transaction: Transaction)}
  <th scope="row">
    {assetName(transaction.asset)}
    {#if transaction.note}
      <small>{transaction.note}</small>
    {/if}
  </th>
  <td data-label={t().fields.date}>
    {momentText(transaction.date, transaction.time)}
  </td>
  <td data-label={t().fields.kind} class="kind">
    {t().transactions.kinds[transaction.kind]}
  </td>
  <td data-label={t().fields.account} class="account">
    {accountName(transaction.account)}
  </td>
  <td data-label={t().fields.quantity} class="number">
    {formatQuantity(transaction.quantity, language())}
  </td>
  <td data-label={t().fields.unit_price} class="number">
    {formatPrice(transaction.unitPrice, transaction.priceCurrency, language())}
  </td>
  <td data-label={t().fields.fee} class="number">
    {formatPrice(transaction.fee, transaction.feeCurrency, language())}
  </td>
{/snippet}

{#snippet incomeCells(income: Income)}
  <th scope="row">
    {income.asset === null
      ? t().income.kinds.interest
      : assetName(income.asset)}
    {#if income.note}<small>{income.note}</small>{/if}
  </th>
  <td data-label={t().fields.date}>{dateText(income.date)}</td>
  <td data-label={t().fields.kind} class="kind">
    {t().income.kinds[income.kind]}
  </td>
  <td data-label={t().fields.account} class="account">
    {accountName(income.account)}
  </td>
  <td colspan="3" class="number">{amounts(income)}</td>
{/snippet}

<header class="wrap">
  <h1>{t().nav.transactions}</h1>
  <div class="actions">
    <button
      disabled={entities.accounts.length === 0}
      onclick={() => (editingIncome = { income: null })}
    >
      {t().income.add}
    </button>
    <button
      class="primary"
      disabled={!ready}
      onclick={() => (editing = { transaction: null })}
    >
      {t().actions.add}
    </button>
  </div>
</header>

{#if filtered}
  <div class="filters">
    <Choice
      label={t().income.show}
      bind:value={filter}
      options={FILTERS.map((value) => ({
        value,
        label: t().income.filters[value],
      }))}
    />
  </div>
{/if}
{#if newestFirst.length === 0}
  <p class="empty">
    {ready ? t().transactions.empty : t().transactions.needs}
  </p>
{:else}
  <Pages items={newestFirst}>
    {#snippet children(page: Entry[])}
      <table>
        <thead>
          <tr>
            <th scope="col">{t().fields.asset}</th>
            <th scope="col">{t().fields.date}</th>
            <th scope="col">{t().fields.kind}</th>
            <th scope="col">{t().fields.account}</th>
            <th scope="col" class="number">{t().fields.quantity}</th>
            <th scope="col" class="number">{t().fields.unit_price}</th>
            <th scope="col" class="number">{t().fields.fee}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each page as entry ((entry.income ?? entry.transaction).id)}
            <tr>
              {#if entry.income}
                {@render incomeCells(entry.income)}
              {:else}
                {@render transactionCells(entry.transaction)}
              {/if}
              <td class="row-actions">
                <RowActions
                  name={describe(entry)}
                  onedit={() => {
                    if (entry.income) editingIncome = entry;
                    else editing = entry;
                  }}
                  ondelete={() => (deleting = entry)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/snippet}
  </Pages>
{/if}

{#if editing}
  <TransactionForm
    transaction={editing.transaction}
    onclose={() => (editing = null)}
  />
{/if}
{#if editingIncome}
  <IncomeForm
    income={editingIncome.income}
    onclose={() => (editingIncome = null)}
  />
{/if}
{#if deleting}
  {const entry = $derived(deleting)}
  {const { income } = $derived(entry)}
  <DeleteDialog
    title={income ? t().income.delete : t().transactions.delete}
    text={income?.kind === "dividend"
      ? `${describe(entry)}. ${t().income.staysDeleted}`
      : describe(entry)}
    remove={() =>
      entry.income
        ? api.deleteIncome(entry.income.id)
        : api.deleteTransaction(entry.transaction.id)}
    onclose={() => (deleting = null)}
  />
{/if}
