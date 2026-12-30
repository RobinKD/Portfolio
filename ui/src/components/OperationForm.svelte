<script lang="ts">
  import { tick } from "svelte";

  import type { Entry } from "../lib/entry";
  import type { Saved } from "../lib/saved.svelte";
  import IncomeForm from "./IncomeForm.svelte";
  import OperationDeletion from "./OperationDeletion.svelte";
  import TransactionForm from "./TransactionForm.svelte";

  /** The form of a recorded operation, which can also delete it. */
  interface Props {
    entry: Entry;
    onsaved?: (saved: Saved) => void;
    onclose: () => void;
  }

  let { entry, onsaved, onclose }: Props = $props();

  let deleting = $state(false);
  let isDeleted = false;

  const ondelete = () => (deleting = true);
  const save = (date: string, account: string) =>
    onsaved?.({ date, account, id: (entry.income ?? entry.transaction).id });

  /** The form has nothing left to change, even if the refresh then failed. */
  async function closeDeletion() {
    deleting = false;
    if (!isDeleted) return;
    // One after the other, so that the focus ends on what opened the form.
    await tick();
    onclose();
  }
</script>

{#if entry.income}
  <IncomeForm income={entry.income} {ondelete} onsaved={save} {onclose} />
{:else}
  <TransactionForm
    transaction={entry.transaction}
    {ondelete}
    onsaved={save}
    {onclose}
  />
{/if}
{#if deleting}
  <OperationDeletion
    {entry}
    onremoved={() => (isDeleted = true)}
    onclose={closeDeletion}
  />
{/if}
