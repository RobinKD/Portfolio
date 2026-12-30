<script lang="ts">
  import { onMount } from "svelte";

  import {
    api,
    type Merge,
    MERGE_KINDS,
    type MergeEffect,
    type MergeKind,
    type MergeProblem,
  } from "../lib/api";
  import { dateText, errorText, t, timeText } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import MergeChanges from "./MergeChanges.svelte";
  import Pages from "./Pages.svelte";

  interface Props {
    /** Number of the backup. */
    id: number;
    /** What a synchronisation already merged: there is nothing left to confirm. */
    received?: { merge: Merge; title: string } | undefined;
    /** Called when the dialog closes after a merge. */
    onmerged: () => void;
    onclose: () => void;
  }

  let { id, received, onmerged, onclose }: Props = $props();

  /** Longer lists of names are cut. */
  const MAX_NAMES = 5;

  let merge = $state.raw<Merge | null>(null);
  let failure = $state.raw<unknown>(null);
  let done = $state(false);
  let status = $state<HTMLElement>();

  const texts = $derived(t().merge);
  const isEmpty = $derived(merge?.counts.length === 0);

  onMount(async () => {
    if (received) {
      merge = received.merge;
      done = true;
      return;
    }
    try {
      merge = await api.previewMerge(id);
    } catch (error) {
      failure = error;
    }
  });

  async function submit() {
    merge = await api.mergeBackup(id);
    done = true;
    // The button that had the focus is gone.
    status?.focus();
  }

  const message = $derived.by(() => {
    if (!merge) return texts.comparing;
    if (received) return t().sync.received;
    if (done) return texts.doneText;
    return isEmpty ? texts.nothing : texts.text;
  });

  /** Each kind that changes, with how many of each effect. */
  const summary = $derived(
    MERGE_KINDS.map((kind) => ({
      kind,
      effects: (merge?.counts ?? [])
        .filter((count) => count.kind === kind)
        .map(({ effect, count }) => counted(effect, count)),
    })).filter(({ effects }) => effects.length > 0),
  );

  const counted = (effect: MergeEffect, count: number) =>
    texts.counted[effect](count);

  /** Tags with the same name count nothing twice, so they have a message of their own. */
  const alike = $derived({
    tags: namesOf((kind) => kind === "tag"),
    others: namesOf((kind) => kind !== "tag"),
  });

  function namesOf(isShown: (kind: MergeKind) => boolean): string {
    const found = (merge?.lookalikes ?? []).filter(({ kind }) => isShown(kind));
    const names = found.map(({ name }) => name);
    const shown = names.slice(0, MAX_NAMES).join(", ");
    const others = names.length - MAX_NAMES;
    return others > 0 ? t().overview.andOthers(shown, others) : shown;
  }

  function problemText(problem: MergeProblem): string {
    switch (problem.kind) {
      case "held_and_short":
        return texts.heldAndShort(
          problem.asset,
          problem.account,
          dateText(problem.date),
        );
      case "oversell":
      case "over_buy_back":
        return t().errors[problem.kind](
          problem.asset,
          problem.account,
          dateText(problem.date),
        );
      case "two_balances":
        return texts.twoBalances(
          problem.account,
          problem.currency,
          dateText(problem.date),
        );
      case "two_splits": {
        const [first, second] = problem.dates;
        return texts.twoSplits(
          problem.asset,
          dateText(first),
          dateText(second),
        );
      }
      case "two_currencies":
        return texts.twoCurrencies(problem.asset);
      case "twice":
        return texts.twice[problem.entries](problem.account, problem.count);
    }
  }
</script>

<FormDialog
  title={received?.title ?? (done ? texts.done : texts.title)}
  submitLabel={merge && !done && !isEmpty ? texts.confirm : null}
  cancelLabel={done || isEmpty ? t().actions.close : t().actions.cancel}
  {submit}
  committed
  onclose={() => {
    if (done) onmerged();
    else onclose();
  }}
>
  {#if failure !== null}
    <p class="error" role="alert">{errorText(failure)}</p>
  {:else}
    <p role="status" tabindex="-1" bind:this={status}>{message}</p>
  {/if}
  {#if merge}
    {#if merge.ahead !== null}
      <p class="error">{texts.ahead(timeText(merge.ahead))}</p>
    {/if}
    {#if alike.others && (received || !done)}
      <p class="error">
        {(received ? t().sync : texts).lookalikes(alike.others)}
      </p>
    {/if}
    {#if alike.tags}
      <p>{texts.sameTags(alike.tags)}</p>
    {/if}
    {#if summary.length > 0}
      <dl class="summary">
        {#each summary as { kind, effects } (kind)}
          <div>
            <dt>{texts.counts[kind]}</dt>
            <dd>{effects.join(", ")}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    {#if merge.problems.length > 0}
      <div>
        <h3>{done ? texts.problems : texts.problemsAfter}</h3>
        <Pages items={merge.problems} size={10}>
          {#snippet children(problems: MergeProblem[])}
            <ul class="changes">
              {#each problems as problem (problem)}
                <li>{problemText(problem)}</li>
              {/each}
            </ul>
          {/snippet}
        </Pages>
      </div>
    {/if}
    {#if merge.changes > 0}
      <div>
        <h3>{texts.changes}</h3>
        <!-- The merge can change other things than the preview told. -->
        {#key merge}
          <Pages
            items={Array.from({ length: merge.changes }, (_, index) => index)}
            size={merge.page}
          >
            {#snippet children([start = 0]: number[])}
              <MergeChanges {id} {start} isConfirming={!done} />
            {/snippet}
          </Pages>
        {/key}
      </div>
    {/if}
  {/if}
</FormDialog>
