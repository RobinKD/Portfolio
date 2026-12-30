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

  /** What few use is only counted if there is some. */
  const has = (key: "manualItems" | "alerts" | "watched") =>
    contents.some(({ summary }) => summary && summary[key] > 0);

  const figures = (summary: Summary) => [
    { label: t().nav.accounts, value: summary.accounts },
    { label: t().nav.assets, value: summary.assets },
    { label: t().transactions.title, value: summary.transactions },
    { label: t().income.title, value: summary.incomes },
    { label: t().cash.title, value: summary.cashEntries },
    ...(has("manualItems")
      ? [{ label: t().nav.property, value: summary.manualItems }]
      : []),
    ...(has("alerts")
      ? [{ label: t().nav.alerts, value: summary.alerts }]
      : []),
    ...(has("watched")
      ? [{ label: t().merge.counts.watched, value: summary.watched }]
      : []),
    {
      label: t().backup.lastChange,
      value: summary.lastChange === null ? "–" : timeText(summary.lastChange),
    },
  ];

  async function submit() {
    await api.restoreBackup(comparison.id);
    onrestored();
  }
</script>

<FormDialog
  title={t().backup.confirm}
  submitLabel={t().backup.replace}
  danger
  {submit}
  committed
  {onclose}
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
