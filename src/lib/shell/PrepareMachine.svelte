<script lang="ts">
  import { ChevronDown, RefreshCw, Settings } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import ConnectionRow from "#lib/machine/ConnectionRow.svelte";
  import MachineSettingsDialog from "#lib/machine/MachineSettingsDialog.svelte";
  import { machineSettings, PROFILE_LOCKED } from "#lib/machine/settings.svelte.js";
  import { rememberedFlag } from "./remembered-flag.js";

  /**
   * Prepare's machine section: which laser the design is for (its profile sets
   * the bed the canvas draws) and the connection to it. Collapsible; the
   * choice is remembered.
   */

  const SETTINGS = "settings";
  const remembered = rememberedFlag("beam-forge:prepare-machine-open", true);
  let open = $state(remembered.read());
  let settingsOpen = $state(false);

  const bed = $derived(machineSettings.bed);
  const bedText = $derived(`${bed.width} × ${bed.height} mm bed`);
  const summary = $derived(machineSettings.profile?.name ?? "Default bed");

  function toggle() {
    open = !open;
    remembered.save(open);
  }

  function choose(select: HTMLSelectElement) {
    if (select.value === SETTINGS) {
      settingsOpen = true;
    } else {
      machineSettings.selectProfile(select.value);
    }
    // The native select shows the choice; put it back to the active profile.
    select.value = machineSettings.profile?.id ?? "";
  }
</script>

<section aria-label="Machine" class="border-b">
  <button
    type="button"
    class="flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-muted/50"
    aria-expanded={open}
    aria-controls="prepare-machine-body"
    onclick={toggle}
  >
    <ChevronDown class="size-4 shrink-0 transition-transform {open ? '' : '-rotate-90'}" />
    <span class="font-medium">Machine</span>
    {#if !open}
      <span class="min-w-0 truncate text-muted-foreground">{summary}</span>
    {/if}
  </button>
  {#if open}
    <div id="prepare-machine-body" class="space-y-2 px-3 pb-3">
      <select
        aria-label="Machine profile"
        class="h-8 w-full min-w-0 rounded-lg border border-input bg-background px-2 text-sm disabled:opacity-50"
        value={machineSettings.profile?.id ?? ""}
        disabled={machineSettings.locked}
        title={machineSettings.locked ? PROFILE_LOCKED : undefined}
        onchange={(event) => choose(event.currentTarget)}
      >
        {#each machineSettings.profiles as profile (profile.id)}
          <option value={profile.id}>{profile.name}</option>
        {:else}
          <option value="">Default bed</option>
        {/each}
        <option disabled>──────────</option>
        <option value={SETTINGS}>Machine settings…</option>
      </select>
      <p class="text-xs text-muted-foreground">
        {bedText}{#if machineSettings.profiles.length === 0}. Connect a machine to set it up.{/if}
      </p>
      {#if machineSettings.locked}
        <div class="flex items-center gap-2">
          <p class="mr-auto text-xs text-muted-foreground">{PROFILE_LOCKED}</p>
          {#if machineSettings.configurable}
            <Button
              size="sm"
              variant="outline"
              disabled={machineSettings.loading}
              onclick={() => machineSettings.read()}
            >
              <RefreshCw class={machineSettings.loading ? "animate-spin" : ""} />Sync settings
            </Button>
          {/if}
          <Button
            size="icon-sm"
            variant="outline"
            aria-label="Machine settings…"
            title="Machine settings…"
            onclick={() => (settingsOpen = true)}
          >
            <Settings />
          </Button>
        </div>
      {/if}
      <ConnectionRow />
      {#if machineSettings.error && machineSettings.error !== PROFILE_LOCKED}
        <p role="alert" class="text-sm text-destructive">{machineSettings.error}</p>
      {/if}
    </div>
  {/if}
  <MachineSettingsDialog bind:open={settingsOpen} trigger={false} />
</section>
