<script lang="ts">
  import { api, type Merge, type MergeEffect } from "../lib/api";
  import { errorText, t } from "../lib/state.svelte";
  import { dismissSync, startSync, sync } from "../lib/sync.svelte";
  import MergeDialog from "./MergeDialog.svelte";

  /** The synchronisation under way, then its result, also when the other device started it. */
  const EFFECTS: MergeEffect[] = [
    "added",
    "replaced",
    "deleted",
    "brought_back",
  ];

  const texts = $derived(t().sync);
  const activity = $derived(sync.state?.activity ?? null);
  const last = $derived.by(() => {
    const ended = sync.state?.last ?? null;
    return ended?.number === sync.dismissed ? null : ended;
  });
  const merge = $derived(
    last && sync.received?.number === last.number ? sync.received.merge : null,
  );
  /** Its lists are still being read again. */
  const isReading = $derived(
    last !== null &&
      last.error === null &&
      sync.received?.number !== last.number,
  );

  let details = $state.raw<{
    id: number;
    merge: Merge;
    title: string;
  } | null>(null);

  function summary({ counts, problems, lookalikes }: Merge): string {
    const entered = counts.filter(({ kind }) => kind !== "fetched");
    const effects = EFFECTS.flatMap((effect) => {
      const same = entered.filter((count) => count.effect === effect);
      const total = same.reduce((sum, { count }) => sum + count, 0);
      return total > 0 ? [t().merge.counted[effect](total)] : [];
    });
    const parts = [
      effects.length > 0
        ? texts.changed(effects.join(", "))
        : counts.length > 0
          ? texts.onlyPrices
          : texts.nothing,
      problems.length > 0 ? texts.problems(problems.length) : "",
      lookalikes.some(({ kind }) => kind === "tag") ? texts.sameTags : "",
    ];
    return parts.filter(Boolean).join(" ");
  }
</script>

{#if activity || last || sync.failure !== null}
  <aside class="notice" aria-label={texts.title}>
    {#if activity}
      <!-- The share is apart: a screen reader would read each change of it. -->
      <p role="status">
        {(activity.isIncoming ? texts.asked : texts.running)(activity.device)}
        {texts.steps[activity.step]}
      </p>
      {#if activity.percent !== null}
        <progress max="100" value={activity.percent} aria-label={texts.title}
        ></progress>
      {/if}
      {#if activity.step !== "merging"}
        <div class="actions start">
          <button onclick={() => api.cancelSync()}>{t().actions.cancel}</button>
        </div>
      {/if}
    {:else if sync.failure !== null}
      <p class="error" role="alert">{errorText(sync.failure)}</p>
      <div class="actions start">
        <button onclick={dismissSync}>{t().actions.close}</button>
      </div>
    {:else if last?.error}
      <p class="error" role="alert">
        {texts.failed(last.device)}
        {errorText(last.error)}
      </p>
      <div class="actions start">
        {#if last.id}
          <button onclick={() => startSync(last.id)}>
            {t().actions.retry}
          </button>
        {/if}
        <button onclick={dismissSync}>{t().actions.close}</button>
      </div>
    {:else if last && isReading}
      <p role="status">{t().loading}</p>
    {:else if last}
      <p role="status">
        <strong>{texts.done(last.device)}</strong>
        {merge ? summary(merge) : ""}
      </p>
      <div class="actions start">
        {#if merge && last.merge !== null && merge.counts.length > 0}
          {const shown = $derived({
            id: last.merge,
            merge,
            title: texts.done(last.device),
          })}
          <button onclick={() => (details = shown)}>
            {t().actions.details}
          </button>
        {/if}
        <button onclick={dismissSync}>{t().actions.close}</button>
      </div>
    {/if}
  </aside>
{/if}

{#if details}
  <MergeDialog
    id={details.id}
    received={details}
    onmerged={() => (details = null)}
    onclose={() => (details = null)}
  />
{/if}
