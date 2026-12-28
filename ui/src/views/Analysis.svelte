<script lang="ts">
  import Allocation from "../components/Allocation.svelte";
  import Fire from "../components/Fire.svelte";
  import { t } from "../lib/state.svelte";
</script>

<!-- One section for each analysis, in a component of its own. -->
<header><h1>{t().nav.analysis}</h1></header>
<Allocation />
<Fire />
