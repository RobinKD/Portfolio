<script lang="ts">
  import { type Account, api, CURRENCIES, newId } from "../lib/api";
  import { reload, t } from "../lib/state.svelte";
  import { NoteDraft, saveParts } from "../lib/drafts.svelte";
  import Choice from "./Choice.svelte";
  import FormDialog from "./FormDialog.svelte";
  import NoteField from "./NoteField.svelte";

  interface Props {
    account: Account | null;
    onclose: () => void;
  }

  let { account, onclose }: Props = $props();

  // The dialog is created anew for each account.
  // svelte-ignore state_referenced_locally
  const draft = $state({
    id: account?.id ?? newId(),
    name: account?.name ?? "",
    currency: account?.currency ?? "EUR",
  });

  const note = new NoteDraft("account", draft.id);
  // svelte-ignore state_referenced_locally
  let isNew = account === null;

  async function submit() {
    note.check();
    await api.saveAccount(draft, isNew);
    // If only the refresh fails, saving again must change this entry.
    isNew = false;
    const failure = await saveParts("account", draft.id, { note });
    await reload();
    if (failure) throw failure;
    onclose();
  }
</script>

<FormDialog
  title={account ? t().accounts.edit : t().accounts.add}
  committed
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
  <NoteField draft={note} />
</FormDialog>
