<script lang="ts">
  import { api } from "../lib/api";
  import { changeFields, changeTitle } from "../lib/merge";
  import { errorText, t } from "../lib/state.svelte";

  interface Props {
    /** Number of the backup. */
    id: number;
    /** First of the changes to show. */
    start: number;
    /** Whether the user has to confirm them, with their amounts. */
    isConfirming: boolean;
  }

  let { id, start, isConfirming }: Props = $props();

  const loading = $derived(api.mergeChanges(id, start));
</script>

{#await loading}
  <p class="empty">{t().loading}</p>
{:then changes}
  <ul class="changes">
    {#each changes as change, index (index)}
      <li>
        <strong>{changeTitle(change)}</strong>
        <span class="hint">{t().merge.effects[change.effect]}</span>
        {#each changeFields(change, isConfirming) as field (field.label)}
          <span>
            {t().actions.of(
              field.label,
              change.effect === "replaced"
                ? t().merge.instead(field.new, field.old)
                : change.new
                  ? field.new
                  : field.old,
            )}
          </span>
        {/each}
      </li>
    {/each}
  </ul>
{:catch error}
  <p class="error" role="alert">{errorText(error)}</p>
{/await}
