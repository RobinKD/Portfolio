<script lang="ts">
  import { api } from "../lib/api";
  import { describe, type Entry } from "../lib/entry";
  import { revealed } from "../lib/format";
  import { t } from "../lib/state.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";

  interface Props {
    entry: Entry;
    /** Called once it is deleted, even if the refresh then fails. */
    onremoved?: () => void;
    onclose: () => void;
  }

  let { entry, onremoved, onclose }: Props = $props();

  const { income, transaction } = $derived(entry);
</script>

<DeleteDialog
  title={income ? t().income.delete : t().transactions.delete}
  text={income?.kind === "dividend" || income?.kind === "owed_dividend"
    ? `${describe(entry)}. ${t().income.staysDeleted}`
    : revealed(() => describe(entry))}
  remove={() =>
    entry.income
      ? api.deleteIncome(entry.income.id)
      : api.deleteTransaction(entry.transaction.id)}
  change={transaction && { kind: "delete", id: transaction.id }}
  onremoved={() => {
    onremoved?.();
    return Promise.resolve();
  }}
  {onclose}
/>
