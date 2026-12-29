<script lang="ts">
  import { tick } from "svelte";

  import type { Operation } from "../lib/calendar";
  import {
    activeFilters,
    clearFilters,
    filters,
    type KindFilter,
  } from "../lib/filters.svelte";
  import { isolated } from "../lib/format";
  import { entities, t } from "../lib/state.svelte";
  import { tagName } from "../lib/tags";
  import Choice from "./Choice.svelte";

  /** The filters of the transactions. What is active always stays visible. */
  interface Props {
    /** Those of the operations to choose from. */
    kinds: Operation[];
    assets: ReadonlySet<string>;
    /** Whether there are both trades and income. */
    isMixed: boolean;
    shown: number;
    total: number;
    /** Not for the kind, which leaves the calendar where it is. */
    onchange: () => void;
  }

  let { kinds, assets, isMixed, shown, total, onchange }: Props = $props();

  const texts = $derived(t().filters);
  const active = $derived(activeFilters());
  const isActive = $derived(
    active.words.length > 0 ||
      active.asset !== undefined ||
      active.tags.length > 0 ||
      filters.kind !== "all",
  );
  const choices = $derived.by(() => {
    const several = isMixed ? (["trades", "incomes"] as const) : [];
    // Also the chosen one, if the account shown has nothing of it.
    return [
      ...new Set<KindFilter>(["all", ...several, ...kinds, filters.kind]),
    ];
  });
  let search: HTMLInputElement;
  /** Back to nothing at once: the list only adds, and what it added is no longer in it. */
  let added = $state("");

  async function add(id: string) {
    if (id === "") return;
    added = id;
    filters.tags = [...active.tags, id];
    await tick();
    added = "";
  }

  const kindName = (kind: KindFilter) =>
    kind === "all" || kind === "trades" || kind === "incomes"
      ? t().income.filters[kind]
      : t().calendar.operations[kind];

  async function remove(action: () => void) {
    action();
    onchange();
    await tick();
    // The button is gone.
    search.focus({ preventScroll: true });
  }
</script>

{#snippet chip(name: string, action: () => void)}
  <li>
    <span>{name}</span>
    <button
      type="button"
      aria-label={texts.remove(name)}
      onclick={() => remove(action)}
    >
      ×
    </button>
  </li>
{/snippet}

<div class="filters">
  <label>
    {texts.search}
    <input
      type="search"
      autocomplete="off"
      enterkeyhint="search"
      bind:value={filters.text}
      bind:this={search}
      oninput={onchange}
    />
  </label>
  {#if kinds.length > 1 || filters.kind !== "all"}
    <Choice
      label={t().income.show}
      bind:value={filters.kind}
      options={choices.map((value) => ({ value, label: kindName(value) }))}
    />
  {/if}
  {#if assets.size > 1 || active.asset}
    <Choice
      label={t().fields.asset}
      bind:value={() => active.asset?.id ?? "", (id) => (filters.asset = id)}
      options={[
        { value: "", label: texts.anyAsset },
        ...entities.assets
          .filter(({ id }) => assets.has(id) || id === active.asset?.id)
          .map(({ id, name }) => ({ value: id, label: isolated(name) })),
      ]}
      {onchange}
    />
  {/if}
  {#if entities.tags.length > 0}
    <Choice
      label={texts.tag}
      bind:value={() => added, (id) => void add(id)}
      options={[
        {
          value: "",
          label: active.tags.length > 0 ? texts.anotherTag : texts.anyTag,
        },
        ...entities.tags
          .filter(({ id }) => !active.tags.includes(id))
          .map(({ id, name }) => ({ value: id, label: isolated(name) })),
      ]}
      {onchange}
    />
  {/if}
</div>
<!-- Always there, so that a screen reader follows it. -->
<div class={["active-filters", { spaced: isActive }]}>
  <p role="status">
    {isActive ? texts.count(shown, total) : ""}
  </p>
  {#if isActive}
    <ul class="chips" aria-label={texts.active}>
      {#if active.words.length > 0}
        {@render chip(texts.searched(isolated(filters.text.trim())), () => {
          filters.text = "";
        })}
      {/if}
      {#if filters.kind !== "all"}
        {@render chip(kindName(filters.kind), () => {
          filters.kind = "all";
        })}
      {/if}
      {#if active.asset}
        {@render chip(isolated(active.asset.name), () => {
          filters.asset = "";
        })}
      {/if}
      {#each active.tags as id (id)}
        {@render chip(t().actions.of(texts.tag, tagName(id)), () => {
          filters.tags = active.tags.filter((other) => other !== id);
        })}
      {/each}
    </ul>
    {#if active.tags.length > 0}
      <p class="hint">{texts.tagHint}</p>
    {/if}
    <button type="button" onclick={() => remove(clearFilters)}>
      {texts.clear}
    </button>
  {/if}
</div>
