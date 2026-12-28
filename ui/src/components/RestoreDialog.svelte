<script lang="ts">
  import { api, type Comparison, type Summary } from "../lib/api";
  import { t, timeText } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";

  interface Props {
    comparison: Comparison;
    onrestored: () => void;
    onclose: () => void;
  }

  let { comparison, onrestored, onclose }: Props = $props();

  const contents = $derived([
    { title: t().backup.current, summary: comparison.current },
    { title: t().backup.replacement, summary: comparison.backup },
  ]);

  const figures = (summary: Summary) => [
    { label: t().nav.accounts, value: summary.accounts },
    { label: t().nav.assets, value: summary.assets },
    { label: t().nav.transactions, value: summary.transactions },
    { label: t().income.title, value: summary.incomes },
    { label: t().cash.title, value: summary.cashEntries },
    {
      label: t().backup.lastChange,
      value: summary.lastChange === null ? "–" : timeText(summary.lastChange),
    },
  ];

  let replacing = false;

  async function submit() {
    replacing = true;
    try {
      await api.restoreBackup(comparison.id);
    } finally {
      replacing = false;
    }
    onrestored();
  }

  /** Too late to cancel once it has started: closing would suggest that nothing was replaced. */
  function close() {
    if (!replacing) onclose();
  }
</script>

<FormDialog
  title={t().backup.confirm}
  submitLabel={t().backup.replace}
  danger
  {submit}
  onclose={close}
>
  {#each contents as { title, summary } (title)}
    <div>
      <h3>{title}</h3>
      {#if summary}
        <dl class="summary">
          {#each figures(summary) as { label, value } (label)}
            <div>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          {/each}
        </dl>
      {:else}
        <p>{t().backup.unreadable}</p>
      {/if}
    </div>
  {/each}
  <p>
    {comparison.current ? t().backup.confirmText : t().backup.confirmUnreadable}
  </p>
</FormDialog>
