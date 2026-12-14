<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { live } from "../live.svelte";
  import { overall } from "../status";

  const info = $derived(overall(live.gateway, live.link, live.status, live.app?.simulated ?? false));
</script>

<span class="pill {info.tone}" data-status={info.key}>
  <span class="dot"></span>
  {t().status[info.key]}
</span>

<style>
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-2);
  }
  .dot {
    flex-shrink: 0;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
  }
  .good .dot {
    background: var(--good);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--good) 20%, transparent);
  }
  .warn .dot {
    background: var(--warning);
  }
  .bad .dot {
    background: var(--critical);
  }
</style>
