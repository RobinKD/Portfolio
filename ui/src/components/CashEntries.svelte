<script lang="ts">
  import { api, type CashEntry } from "../lib/api";
  import { formatPrice, revealed } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { accountName, dateText, entities, t } from "../lib/state.svelte";
  import CashForm from "./CashForm.svelte";
  import Choice from "./Choice.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import Pages from "./Pages.svelte";
  import RowActions from "./RowActions.svelte";

  /** The known balances, deposits and withdrawals of the accounts, from the newest. */
  let editing = $state.raw<{ entry: CashEntry | null } | null>(null);
  let deleting = $state.raw<CashEntry | null>(null);
  let chosen = $state("");

  const texts = $derived(t().cash);
  const accounts = $derived(
    entities.accounts.filter(({ id }) =>
      entities.cash.some(({ account }) => account === id),
    ),
  );
  // The account can have lost its last entry.
  const account = $derived(
    accounts.some(({ id }) => id === chosen) ? chosen : "",
  );
  const newestFirst = $derived(
    entities.cash
      .filter((entry) => account === "" || entry.account === account)
      .toReversed(),
  );

  const amountText = ({ amount, currency }: CashEntry) =>
    formatPrice(amount, currency, language());
  const describe = (entry: CashEntry) =>
    texts.entry(
      texts.kinds[entry.kind],
      amountText(entry),
      accountName(entry.account),
      dateText(entry.date),
    );
</script>

<section>
  <header>
    <h2>{texts.title}</h2>
    <button
      disabled={entities.accounts.length === 0}
      onclick={() => (editing = { entry: null })}
    >
      {texts.add}
    </button>
  </header>
  <p class="hint">{texts.explained}</p>
  {#if accounts.length > 1}
    <div class="filters">
      <Choice
        label={t().fields.account}
        bind:value={() => account, (id) => (chosen = id)}
        options={[
          { value: "", label: texts.allAccounts },
          ...accounts.map(({ id, name }) => ({ value: id, label: name })),
        ]}
      />
    </div>
  {/if}
  {#if newestFirst.length > 0}
    <Pages items={newestFirst}>
      {#snippet children(page: CashEntry[])}
        <table aria-label={texts.title}>
          <thead>
            <tr>
              <th scope="col">{t().fields.kind}</th>
              <th scope="col">{t().fields.date}</th>
              <th scope="col">{t().fields.account}</th>
              <th scope="col" class="number">{t().fields.amount}</th>
              <td></td>
            </tr>
          </thead>
          <tbody>
            {#each page as entry (entry.id)}
              <tr>
                <th scope="row">
                  {texts.kinds[entry.kind]}
                  {#if entry.note}<small>{entry.note}</small>{/if}
                </th>
                <td data-label={t().fields.date}>{dateText(entry.date)}</td>
                <td data-label={t().fields.account} class="account">
                  {accountName(entry.account)}
                </td>
                <td data-label={t().fields.amount} class="number">
                  {amountText(entry)}
                </td>
                <td class="row-actions">
                  <RowActions
                    name={describe(entry)}
                    onedit={() => (editing = { entry })}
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
</section>

{#if editing}
  <CashForm entry={editing.entry} onclose={() => (editing = null)} />
{/if}
{#if deleting}
  {const entry = $derived(deleting)}
  <DeleteDialog
    title={texts.delete}
    text={revealed(() => describe(entry))}
    remove={() => api.deleteCash(entry.id)}
    onclose={() => (deleting = null)}
  />
{/if}
