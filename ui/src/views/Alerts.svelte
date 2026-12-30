<script lang="ts">
  import AlertForm from "../components/AlertForm.svelte";
  import BackgroundState from "../components/BackgroundState.svelte";
  import DeleteDialog from "../components/DeleteDialog.svelte";
  import Pages from "../components/Pages.svelte";
  import RowActions from "../components/RowActions.svelte";
  import { alerts, checkAlerts } from "../lib/alerts.svelte";
  import { type AlertStatus, api } from "../lib/api";
  import { revealed } from "../lib/format";
  import { currentRule, ruleText, stateText, valueText } from "../lib/rules";
  import { language } from "../lib/settings.svelte";
  import { errorText, t } from "../lib/state.svelte";

  let editing = $state.raw<{ status: AlertStatus | null } | null>(null);
  let deleting = $state.raw<AlertStatus | null>(null);
  let error = $state.raw<unknown>(null);

  const texts = $derived(t().alerts);
  /** By asset, and always in the same place: not by the last change. */
  const rows = $derived(
    alerts.list
      .map((status) => ({ status, rule: ruleText(currentRule(status)) }))
      .sort((a, b) =>
        a.rule.localeCompare(b.rule, language(), { numeric: true }),
      ),
  );

  async function toggle(status: AlertStatus) {
    const { alert } = status;
    error = null;
    try {
      const changed = { ...alert, ...currentRule(status) };
      await api.saveAlert({ ...changed, paused: !alert.paused }, false);
    } catch (cause) {
      error = cause;
    }
    await checkAlerts();
  }
</script>

<header>
  <h1>{t().nav.alerts}</h1>
  <button class="primary" onclick={() => (editing = { status: null })}>
    {t().alerts.add}
  </button>
</header>
<p class="hint">{texts.explained}</p>
<BackgroundState offers />
{#if error !== null}
  <p class="error" role="alert">{errorText(error)}</p>
{/if}
{#if alerts.failure !== null}
  <p class="error" role="alert">{errorText(alerts.failure)}</p>
  <button onclick={checkAlerts}>{t().actions.retry}</button>
{/if}

{#if rows.length > 0}
  <Pages items={rows}>
    {#snippet children(shown: typeof rows)}
      <table>
        <thead>
          <tr>
            <th scope="col">{t().fields.condition}</th>
            <th scope="col" class="number">{texts.now}</th>
            <th scope="col">{texts.state}</th>
            <td></td>
          </tr>
        </thead>
        <tbody>
          {#each shown as { status, rule } (status.alert.id)}
            {const { alert, adjusted, now } = $derived(status)}
            {const pausing = $derived(
              alert.paused ? texts.resume : texts.pause,
            )}
            <tr>
              <th scope="row">
                {rule}
                {#if adjusted}
                  <small>
                    {texts.adjusted(valueText(alert, alert.threshold))}
                  </small>
                {/if}
                {#if alert.note}<small>{alert.note}</small>{/if}
              </th>
              <td data-label={texts.now} class="number">
                {"reading" in now ? valueText(alert, now.reading.value) : "–"}
              </td>
              <td data-label={texts.state}>{stateText(status)}</td>
              <td class="row-actions">
                <button
                  aria-label={t().actions.of(pausing, rule)}
                  onclick={() => toggle(status)}
                >
                  {pausing}
                </button>
                <RowActions
                  name={rule}
                  onedit={() => (editing = { status })}
                  ondelete={() => (deleting = status)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/snippet}
  </Pages>
{:else if alerts.failure === null}
  <p class="empty">{texts.empty}</p>
{/if}

{#if editing}
  <AlertForm status={editing.status} onclose={() => (editing = null)} />
{/if}
{#if deleting}
  {const status = $derived(deleting)}
  <DeleteDialog
    title={texts.delete}
    text={revealed(() => ruleText(currentRule(status)))}
    remove={() => api.deleteAlert(status.alert.id)}
    onclose={() => (deleting = null)}
  />
{/if}
