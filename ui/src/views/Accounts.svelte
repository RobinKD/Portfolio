<script lang="ts">
  import AccountForm from "../components/AccountForm.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import RowActions from "../components/RowActions.svelte";
  import { type Account, api } from "../lib/api";
  import { entities, t } from "../lib/state.svelte";

  let editing = $state.raw<{ account: Account | null } | null>(null);
  let deleting = $state.raw<Account | null>(null);
</script>

<header>
  <h1>{t().nav.accounts}</h1>
  <button class="primary" onclick={() => (editing = { account: null })}>
    {t().actions.add}
  </button>
</header>

{#if entities.accounts.length === 0}
  <p class="empty">{t().accounts.empty}</p>
{:else}
  <table>
    <thead>
      <tr>
        <th scope="col">{t().fields.name}</th>
        <th scope="col">{t().fields.currency}</th>
        <td></td>
      </tr>
    </thead>
    <tbody>
      {#each entities.accounts as account (account.id)}
        <tr>
          <th scope="row">{account.name}</th>
          <td data-label={t().fields.currency}>{account.currency}</td>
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
