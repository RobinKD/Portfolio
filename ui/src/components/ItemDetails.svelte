<script lang="ts">
  import { api, type KnownItem, type ManualValue } from "../lib/api";
  import { onBack } from "../lib/back";
  import { formatMoney } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";
  import DatedList from "./DatedList.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import ItemEvolution from "./ItemEvolution.svelte";
  import ItemForm from "./ItemForm.svelte";
  import ItemValueForm from "./ItemValueForm.svelte";

  /** A thing without a market price, or a debt, with its known values. */
  interface Props {
    item: KnownItem;
    onback: () => void;
  }

  let { item, onback }: Props = $props();

  let values = $state.raw<ManualValue[]>([]);
  let loading = $state(load());
  let dialog = $state<"edit" | "end" | "delete" | null>(null);
  /** The value to correct, or a new one. */
  let editing = $state.raw<{ value?: ManualValue } | null>(null);

  const texts = $derived(t().property);

  // The back button of a phone shows the list again.
  $effect(() =>
    onBack(() => {
      onback();
    }),
  );

  async function load() {
    values = await api.manualValues(item.id);
  }

  const amountText = ({ amount }: ManualValue) =>
    formatMoney(amount, item.currency, language());
</script>

<header>
  <h1>{item.name}</h1>
  <button onclick={onback}>{t().actions.back}</button>
</header>
<p class="hint">
  {[texts.kinds[item.kind], item.note].filter(Boolean).join(" · ")}
</p>
<div class="actions start">
  <button onclick={() => (dialog = "edit")}>{t().actions.edit}</button>
  {#if !item.current?.ended}
    <button onclick={() => (dialog = "end")}>
      {item.debt ? texts.endDebt : texts.end}
    </button>
  {/if}
  <button onclick={() => (dialog = "delete")}>{t().actions.delete}</button>
</div>

{#await loading then}
  {#if values.length > 0}
    <ItemEvolution {item} {values} />
  {/if}
  <DatedList
    title={texts.values}
    addLabel={texts.addValue}
    empty={texts.none}
    items={values}
    text={amountText}
    onadd={() => (editing = {})}
    onedit={(value: ManualValue) => (editing = { value })}
    remove={async ({ date }: ManualValue) => {
      await api.deleteManualValue(item.id, date);
      await load();
    }}
  />
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
  <button onclick={() => (loading = load())}>{t().actions.retry}</button>
{/await}

{#if editing}
  <ItemValueForm
    {item}
    value={editing.value}
    onsaved={load}
    onclose={() => (editing = null)}
  />
{/if}
{#if dialog === "edit"}
  <ItemForm {item} onclose={() => (dialog = null)} />
{:else if dialog === "end"}
  <ItemValueForm {item} ends onsaved={load} onclose={() => (dialog = null)} />
{:else if dialog === "delete"}
  <DeleteDialog
    title={texts.delete}
    text={texts.deleteText(item.name)}
    remove={() => api.deleteManualItem(item.id)}
    onclose={() => (dialog = null)}
  />
{/if}
