<script lang="ts">
  import { tick } from "svelte";

  import { alerts, checkAlerts } from "../lib/alerts.svelte";
  import { type AlertStatus, api, type FiredAlert } from "../lib/api";
  import { currentRule, ruleText, valueText } from "../lib/rules";
  import { dateText, errorText, t } from "../lib/state.svelte";

  /** What alerts told, until the user has seen it. */
  const MOST = 5;

  const texts = $derived(t().alerts);
  const fired = $derived(
    alerts.list.flatMap((status) =>
      status.unseen ? [{ status, unseen: status.unseen }] : [],
    ),
  );
  const others = $derived(fired.length - MOST);
  let error = $state.raw<unknown>(null);
  let box = $state<HTMLElement>();

  async function dismiss({ alert }: AlertStatus, { on }: FiredAlert) {
    error = null;
    try {
      await api.dismissAlert(alert.id, on);
    } catch (cause) {
      error = cause;
      return;
    }
    window.alertChecks?.seen(alert.id);
    await checkAlerts();
    // The button is gone: the keyboard stays with the others.
    await tick();
    if (document.activeElement === document.body) box?.focus();
  }
</script>

{#if fired.length > 0}
  <section
    class="missing"
    aria-label={texts.fired}
    tabindex="-1"
    bind:this={box}
  >
    <h2>{texts.fired}</h2>
    {#if error !== null}
      <p class="error" role="alert">{errorText(error)}</p>
    {/if}
    <ul>
      {#each fired.slice(0, MOST) as { status, unseen } (status.alert.id)}
        {const rule = $derived(ruleText(currentRule(status)))}
        <li>
          <span role="alert">
            <strong>{rule}</strong>
            {texts.told(
              dateText(unseen.on),
              valueText(status.alert, unseen.value),
            )}
            {status.alert.note}
          </span>
          <button
            aria-label={t().actions.of(texts.dismiss, rule)}
            onclick={() => dismiss(status, unseen)}
          >
            {texts.dismiss}
          </button>
        </li>
      {/each}
    </ul>
    {#if others > 0}<p>{texts.others(others)}</p>{/if}
  </section>
{/if}
