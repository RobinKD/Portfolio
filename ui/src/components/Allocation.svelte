<script lang="ts">
  import {
    type Base,
    BASES,
    type Group,
    type Grouping,
    GROUPINGS,
    groupName,
    groupsOf,
    leftOutNames,
    FIRST_GROUPS,
    shownGroups,
  } from "../lib/allocation";
  import { api } from "../lib/api";
  import type { MissingData } from "../lib/errors";
  import { formatMoney, formatPercent, isSome } from "../lib/format";
  import { latest } from "../lib/latest.svelte";
  import { showSection } from "../lib/navigation.svelte";
  import {
    firstOf,
    oldItemNotes,
    oldPriceNotes,
    oldRateNotes,
  } from "../lib/notes";
  import { language, settings } from "../lib/settings.svelte";
  import {
    assetName,
    chooseAccount,
    chosenAccount,
    dateText,
    entities,
    errorText,
    t,
    titleOf,
  } from "../lib/state.svelte";
  import { afterUpdates, refreshSections } from "../lib/update.svelte";
  import AllocationHolding from "./AllocationHolding.svelte";
  import AllocationTotals from "./AllocationTotals.svelte";
  import Choice from "./Choice.svelte";
  import Missing from "./Missing.svelte";
  import Treemap from "./Treemap.svelte";

  const texts = $derived(t().allocation);
  const account = $derived(chosenAccount());
  let base = $state<Base>("holdings");
  let wanted = $state<Grouping>("asset");
  const groupings = $derived(
    GROUPINGS.filter(
      (by) =>
        (by !== "account" || account === "") &&
        (by !== "tag" || entities.tags.length > 0),
    ),
  );
  const grouping = $derived(groupings.includes(wanted) ? wanted : "asset");
  let isWhole = $state(false);
  let opened = $state.raw<Group | null>(null);

  const result = $derived(load());
  const loaded = latest(() => result);
  const found = $derived(loaded.value);

  /** Everything known of the groups on screen, in the list and in the map. */
  const rows = $derived.by(() => {
    if (!found) return [];
    const groups = groupsOf(found, grouping);
    const rest = groups.all.length - FIRST_GROUPS;
    return shownGroups(groups, isWhole).map((group) => {
      const name = groupName(group, rest);
      const amount = formatMoney(group.value, settings.currency, language());
      const share =
        group.share === null
          ? texts.noShare
          : formatPercent(group.share, language(), "never");
      const change =
        group.returnPercent === null
          ? texts.noReturn
          : texts.returnOf(formatPercent(group.returnPercent, language()));
      return {
        key: `${group.kind} ${group.id ?? ""}`,
        name,
        group,
        amount,
        share,
        /** Names of what is in it, unless its own name says it. */
        content:
          group.kind === "asset" ? "" : firstOf(group.assets.map(assetName)),
        text: t().actions.of(name, `${share}, ${amount}, ${change}`),
      };
    });
  });

  const missing = $derived.by(() => {
    const byText: Record<string, MissingData> = {};
    for (const { error } of found?.leftOut ?? [])
      if (error.code === "missing_data")
        for (const item of error.missing) byText[JSON.stringify(item)] = item;
    return Object.values(byText);
  });
  /** Why something else has no value. */
  const problems = $derived([
    ...new Set(
      (found?.leftOut ?? [])
        .filter(({ error }) => error.code !== "missing_data")
        .map(({ error }) => errorText(error)),
    ),
  ]);
  const notes = $derived(
    found
      ? [
          ...(found.uncertain ? [t().overview.uncertain] : []),
          ...oldPriceNotes(found.old),
          ...oldRateNotes(found.oldRates),
          ...oldItemNotes(found.oldItems),
          ...(found.estimated ? [t().cash.estimated] : []),
          ...(base === "net_worth" && account && entities.items.length > 0
            ? [t().worth.withoutItems]
            : []),
          ...(grouping === "currency" ? [texts.currencyHint] : []),
          ...(grouping === "tag" && rows.length > 0 ? [texts.tagHint] : []),
          ...(grouping === "account" && rows.length > 0
            ? [texts.accountHint]
            : []),
        ]
      : [],
  );

  function load() {
    afterUpdates();
    return api.allocation(account ? { account } : {}, base, settings.currency);
  }

  /** What a line leads to, if anything. */
  function openerOf(group: Group): (() => void) | null {
    const { kind, id } = group;
    if (kind === "asset") return () => (opened = group);
    if (kind !== "account" || id === null) return null;
    return () => {
      chooseAccount(id);
      showSection("transactions");
    };
  }
</script>

{#snippet line({ name, share, amount, group, content }: (typeof rows)[number])}
  <span class="name">
    {name}
    {#if content}<small>{content}</small>{/if}
  </span>
  <span class="number"><strong>{share}</strong> <span>{amount}</span></span>
  <svg class="share" width="100%" height="8" aria-hidden="true">
    <rect
      width="{Math.min(Number(group.share ?? 0), 100).toFixed(3)}%"
      height="8"
      rx="2"
    />
  </svg>
{/snippet}

<section>
  <header><h2>{titleOf(texts.title, account)}</h2></header>
  <div class="filters">
    <Choice
      label={texts.grouping}
      bind:value={() => grouping, (value) => (wanted = value)}
      options={groupings.map((value) => ({
        value,
        label: texts.groupings[value],
      }))}
    />
    <Choice
      label={texts.base}
      bind:value={base}
      options={BASES.map((value) => ({ value, label: texts.bases[value] }))}
    />
  </div>
  <Missing {missing} onsaved={refreshSections} />
  {#if loaded.failure}
    <p class="error" role="alert">{errorText(loaded.failure.error)}</p>
  {:else if !found}
    <p class="empty">{t().loading}</p>
  {:else}
    <div class={["allocation", { waiting: !loaded.isCurrent }]}>
      <div>
        <p class="hint">{texts.hint(dateText(found.day))}</p>
        {#if found.leftOut.length > 0}
          <p class="hint">{texts.leftOut(firstOf(leftOutNames(found)))}</p>
        {/if}
        {#each problems.slice(0, FIRST_GROUPS) as problem (problem)}
          <p class="error">{problem}</p>
        {/each}
        {#each notes as note (note)}<p class="hint">{note}</p>{/each}
        {#if rows.length === 0}
          <p class="empty">
            {base === "holdings" ? texts.empty : texts.emptyWorth}
          </p>
        {:else}
          <ul class="shares">
            {#each rows as row (row.key)}
              {const onclick = $derived(openerOf(row.group))}
              <li>
                {#if onclick}
                  <button
                    title={row.group.kind === "account"
                      ? texts.openAccount
                      : t().actions.details}
                    {onclick}
                  >
                    {@render line(row)}
                  </button>
                {:else}
                  <div>{@render line(row)}</div>
                {/if}
              </li>
            {/each}
          </ul>
          {#if groupsOf(found, grouping).all.length > FIRST_GROUPS}
            <button onclick={() => (isWhole = !isWhole)}>
              {isWhole
                ? texts.showLess
                : texts.showAll(groupsOf(found, grouping).all.length)}
            </button>
          {/if}
        {/if}
      </div>
      <div>
        <!-- Its areas would count an asset with several tags several times. -->
        {#if grouping !== "tag" && rows.some( ({ group }) => isSome(group.value) )}
          <h3>{texts.map}</h3>
          <Treemap items={rows} />
        {/if}
        <AllocationTotals allocation={found} {base} />
      </div>
    </div>
  {/if}
</section>

{#if opened?.id}
  <AllocationHolding
    asset={opened.id}
    accounts={opened.accounts}
    onchanged={refreshSections}
    onclose={() => (opened = null)}
  />
{/if}
