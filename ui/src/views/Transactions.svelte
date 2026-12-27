<script lang="ts">
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import Pages from "../components/Pages.svelte";
  import RowActions from "../components/RowActions.svelte";
  import TransactionForm from "../components/TransactionForm.svelte";
  import { api, type Transaction } from "../lib/api";
  import { formatPrice, formatQuantity } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import {
    accountName,
    assetName,
    dateText,
    momentText,
    entities,
    t,
  } from "../lib/state.svelte";

  let editing = $state.raw<{ transaction: Transaction | null } | null>(null);
  let deleting = $state.raw<Transaction | null>(null);

  const ready = $derived(
    entities.accounts.length > 0 && entities.assets.length > 0,
  );
  const newestFirst = $derived(entities.transactions.toReversed());

  function describe(transaction: Transaction): string {
    return t().transactions.deleteText(
      t().transactions.kinds[transaction.kind],
      formatQuantity(transaction.quantity, language()),
      assetName(transaction.asset),
      dateText(transaction.date),
    );
  }
</script>

<header>
  <h1>{t().nav.transactions}</h1>
  <button
    class="primary"
    disabled={!ready}
    onclick={() => (editing = { transaction: null })}
  >
    {t().actions.add}
  </button>
</header>

{#if entities.transactions.length === 0}
  <p class="empty">
    {ready ? t().transactions.empty : t().transactions.needs}
  </p>
{:else}
  <Pages items={newestFirst}>
    {#snippet children(shown: Transaction[])}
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
          {#each shown as transaction (transaction.id)}
            <tr>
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
                {formatPrice(
                  transaction.unitPrice,
                  transaction.priceCurrency,
                  language(),
                )}
              </td>
              <td data-label={t().fields.fee} class="number">
                {formatPrice(
                  transaction.fee,
                  transaction.feeCurrency,
                  language(),
                )}
              </td>
              <td class="row-actions">
                <RowActions
                  name={describe(transaction)}
                  onedit={() => (editing = { transaction })}
                  ondelete={() => (deleting = transaction)}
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
{#if deleting}
  {const transaction = $derived(deleting)}
  <DeleteDialog
    title={t().transactions.delete}
    text={describe(transaction)}
    remove={() => api.deleteTransaction(transaction.id)}
    onclose={() => (deleting = null)}
  />
{/if}
