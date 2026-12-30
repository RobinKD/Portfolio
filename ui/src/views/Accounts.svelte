<script lang="ts">
  import AccountForm from "../components/AccountForm.svelte";
  import CashEntries from "../components/CashEntries.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import RowActions from "../components/RowActions.svelte";
  import RowLabels from "../components/RowLabels.svelte";
  import { type Account, api } from "../lib/api";
  import { latest } from "../lib/latest.svelte";
  import { balanceNotes, balanceText } from "../lib/notes";
  import {
    canChooseAccount,
    chooseAccount,
    chosenAccount,
    dateText,
    entities,
    errorText,
    t,
  } from "../lib/state.svelte";
  import { afterUpdates } from "../lib/update.svelte";

  const NONE = Promise.resolve([]);

  let editing = $state.raw<{ account: Account | null } | null>(null);
  let deleting = $state.raw<Account | null>(null);

  // Read again after each change, which replaces all entities, and each update of the rates.
  const balances = $derived.by(() => {
    afterUpdates();
    return entities.cash.some(({ kind }) => kind === "balance")
      ? api.cashBalances()
      : NONE;
  });
  const loaded = latest(() => balances);
  const followed = $derived(loaded.value ?? []);
  const balancesOf = (id: string) =>
    followed.filter(({ account }) => account === id);
</script>

{#snippet choice(id: string, name: string)}
  <label class="check">
    <input
      type="radio"
      name="shown-account"
      checked={chosenAccount() === id}
      onchange={() => {
        chooseAccount(id);
      }}
    />
    <span>{name}</span>
  </label>
{/snippet}

<header>
  <h1>{t().nav.accounts}</h1>
  <button class="primary" onclick={() => (editing = { account: null })}>
    {t().accounts.add}
  </button>
</header>

{#if entities.accounts.length === 0}
  <p class="empty">{t().accounts.empty}</p>
{:else}
  {#if canChooseAccount()}<p class="hint spaced">
      {t().accounts.choiceHint}
    </p>{/if}
  <table>
    <thead>
      <tr>
        <th scope="col">{t().fields.name}</th>
        <th scope="col">{t().fields.currency}</th>
        {#if followed.length > 0}
          <th scope="col" class="number">{t().cash.today}</th>
        {/if}
        <td></td>
      </tr>
    </thead>
    <tbody>
      {#if canChooseAccount()}
        <tr>
          <th scope="row" colspan={followed.length > 0 ? 4 : 3}>
            {@render choice("", t().accounts.all)}
            <small>{t().accounts.allHint}</small>
          </th>
        </tr>
      {/if}
      {#each entities.accounts as account (account.id)}
        <tr>
          <th scope="row">
            {#if canChooseAccount()}
              {@render choice(account.id, account.name)}
            {:else}
              {account.name}
            {/if}
            {#each balanceNotes(balancesOf(account.id)) as note (note)}
              <small>{note}</small>
            {/each}
            <RowLabels kind="account" id={account.id} />
          </th>
          <td data-label={t().fields.currency}>{account.currency}</td>
          {#if followed.length > 0}
            {const own = $derived(balancesOf(account.id))}
            <td data-label={t().cash.today} class="number">
              <div>
                {#each own as balance (balance.currency)}
                  <div class={{ loss: balance.negative }}>
                    {balanceText(balance)}
                    <small>{t().cash.since(dateText(balance.known))}</small>
                  </div>
                {:else}
                  –
                {/each}
              </div>
            </td>
          {/if}
          <td class="row-actions">
            <RowActions
              name={account.name}
              onedit={() => (editing = { account })}
              ondelete={() => (deleting = account)}
            />
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

{#if loaded.failure}
  <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
{/if}
{#if entities.accounts.length > 0}
  <CashEntries />
{/if}

{#if editing}
  <AccountForm account={editing.account} onclose={() => (editing = null)} />
{/if}
{#if deleting}
  {const account = $derived(deleting)}
  <DeleteDialog
    title={t().accounts.delete}
    text={t().accounts.deleteText(account.name)}
    remove={() => api.deleteAccount(account.id)}
    onclose={() => (deleting = null)}
  />
{/if}
