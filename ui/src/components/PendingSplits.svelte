<script lang="ts">
  import { api, type PendingSplit } from "../lib/api";
  import { formatHeld } from "../lib/format";
  import { language } from "../lib/settings.svelte";
  import { assetName, dateText, errorText, t } from "../lib/state.svelte";

  interface Props {
    splits: PendingSplit[];
    onsaved: () => void;
  }

  let { splits, onsaved }: Props = $props();

  const texts = $derived(t().reportedSplit);
  let error = $state.raw<unknown>(null);
  /** A second click would answer again. */
  let busy = $state(false);

  const describe = (split: PendingSplit) =>
    texts.found(
      assetName(split.asset),
      t().market.ratio(split.numerator, split.denominator),
      dateText(split.date),
    );

  async function answer(split: PendingSplit, apply: boolean) {
    busy = true;
    error = null;
    try {
      await api.answerSplit(split, apply);
      onsaved();
    } catch (cause) {
      error = cause;
      busy = false;
    }
  }
</script>

<div class="missing">
  {#if error !== null}<p class="error" role="alert">{errorText(error)}</p>{/if}
  <ul>
    {#each splits as split (`${split.asset} ${split.date}`)}
      <li>
        <span>
          {describe(split)}
          {texts.effect(
            formatHeld(split.heldBefore, language()),
            formatHeld(split.heldAfter, language()),
          )}
        </span>
        <span>
          {#each [true, false] as apply (apply)}
            {const label = $derived(apply ? texts.apply : texts.ignore)}
            <button
              aria-label={t().actions.of(label, describe(split))}
              disabled={busy}
              onclick={() => answer(split, apply)}
            >
              {label}
            </button>
          {/each}
        </span>
      </li>
    {/each}
  </ul>
  <p class="hint">{texts.hint}</p>
</div>
