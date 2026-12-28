<script lang="ts">
  import {
    accountChoices,
    accountName,
    chooseAccount,
    chosenAccount,
    t,
  } from "../lib/state.svelte";
  import FormDialog from "./FormDialog.svelte";
  import Icon from "./Icon.svelte";

  /** The account shown, in the bar at the top, to choose another one from any section. */
  interface Props {
    /** Whether the section on screen depends on it. */
    applies: boolean;
  }

  let { applies }: Props = $props();

  const texts = $derived(t().accounts);
  const chosen = $derived(chosenAccount());
  const name = $derived(chosen ? accountName(chosen) : texts.all);
  let choosing = $state(false);
</script>

<button
  type="button"
  aria-haspopup="dialog"
  aria-label={texts.shownAs(name)}
  onclick={() => (choosing = true)}
>
  <span>{name}</span>
</button>

{#if choosing}
  <FormDialog
    title={texts.shown}
    cancelLabel={t().actions.close}
    submitLabel={null}
    menu
    submit={() => undefined}
    onclose={() => (choosing = false)}
  >
    {#if !applies}<p class="hint">{texts.elsewhereHint}</p>{/if}
    <ul class="results sections choices">
      {#each accountChoices() as { id, name } (id)}
        <li>
          <button
            type="button"
            aria-current={id === chosen ? "true" : undefined}
            onclick={() => {
              choosing = false;
              chooseAccount(id);
            }}
          >
            <span>{name}</span>
            {#if id === chosen}<Icon name="check" />{/if}
          </button>
        </li>
      {/each}
    </ul>
  </FormDialog>
{/if}
