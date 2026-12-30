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
  import Icon from "./Icon.svelte";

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
  /** Of those behind the button: the text to search stays on screen. */
  const count = $derived(
    Number(filters.kind !== "all") +
      Number(active.asset !== undefined) +
      active.tags.length,
  );
  const isActive = $derived(active.words.length > 0 || count > 0);
  const hasKinds = $derived(kinds.length > 1 || filters.kind !== "all");
  const hasAssets = $derived(assets.size > 1 || active.asset !== undefined);
  const hasTags = $derived(entities.tags.length > 0);
  let isOpen = $state(false);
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

<div class="find">
  <label>
    <span class="spoken">{texts.search}</span>
    <input
      type="search"
      autocomplete="off"
      enterkeyhint="search"
      placeholder={texts.searchHint}
      bind:value={filters.text}
      bind:this={search}
      oninput={onchange}
    />
  </label>
  {#if hasKinds || hasAssets || hasTags}
    <button
      type="button"
      aria-expanded={isOpen}
      aria-label={count > 0 ? texts.openActive(count) : undefined}
      onclick={() => (isOpen = !isOpen)}
    >
      <Icon name="filter" />
      {texts.open}
      {#if count > 0}<strong>{count}</strong>{/if}
    </button>
  {/if}
</div>
{#if isOpen}
  <div class="filters">
    {#if hasKinds}
      <Choice
        label={t().income.show}
        bind:value={filters.kind}
        options={choices.map((value) => ({ value, label: kindName(value) }))}
      />
    {/if}
    {#if hasAssets}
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
    {#if hasTags}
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
{/if}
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
