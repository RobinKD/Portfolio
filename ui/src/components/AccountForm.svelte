<script lang="ts">
  import { type Account, api, CURRENCIES } from "../lib/api";
  import { reload, t } from "../lib/state.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    account: Account | null;
    onclose: () => void;
  }

  let { account, onclose }: Props = $props();

  // The dialog is created anew for each account.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: account?.id ?? null,
    name: account?.name ?? "",
    currency: account?.currency ?? "EUR",
  });

  async function submit() {
    await api.saveAccount(draft);
    await reload();
    onclose();
  }
</script>

<FormDialog
  title={account ? t().accounts.edit : t().accounts.add}
  {submit}
  {onclose}
>
  <label>
    {t().fields.name}
    <input bind:value={draft.name} required autocomplete="off" />
  </label>
  <Choice
    label={t().fields.currency}
    bind:value={draft.currency}
    options={CURRENCIES.map((code) => ({ value: code, label: code }))}
  />
</FormDialog>
