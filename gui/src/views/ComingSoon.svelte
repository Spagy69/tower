<script lang="ts">
  // A page of the plan not built yet (gui/TASKS.md lists its phase).
  import Icon from "../lib/components/Icon.svelte";
  import { t } from "../lib/i18n/index.svelte";

  let { title, icon }: { title: string; icon: string } = $props();
</script>

<div class="view">
  <div class="page-head"><h1>{title}</h1></div>
  <div class="card soon">
    <Icon name={icon} size={28} stroke={1.5} />
    <h2>{t().common.comingSoon}</h2>
    <p class="muted">{t().common.comingSoonBody}</p>
  </div>
</div>

<style>
  .soon {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding: 40px 18px;
    text-align: center;
    color: var(--text-muted);
  }
  h2 {
    font-size: 15px;
    color: var(--text);
  }
  p {
    margin: 0;
  }
</style>
