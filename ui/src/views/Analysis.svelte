<script lang="ts">
  import Benchmark from "../components/Benchmark.svelte";
  import { t } from "../lib/state.svelte";
</script>

<!-- One section for each analysis, in a component of its own. -->
<header><h1>{t().nav.analysis}</h1></header>
<Benchmark />
