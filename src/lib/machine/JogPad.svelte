<script lang="ts">
  import { Crosshair, Flame, House, LocateOff, LockOpen, Wind } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import NumberField from "#lib/shell/NumberField.svelte";
  import { NOT_READY as notReady } from "./chip.js";
  import {
    machineControl as control,
    TEST_FIRE_MAX_MS,
    TEST_FIRE_MAX_POWER,
  } from "./control.svelte.js";
  import JogGrid from "./JogGrid.svelte";
</script>

<section aria-label="Jog" class="space-y-3">
  <h2 class="text-sm font-medium">Jog</h2>

  <JogGrid>
    <NumberField
      wide
      label="Speed"
      unit="mm/min"
      digits={0}
      value={control.feed}
      oncommit={(feed) => control.setFeed(feed)}
    />
  </JogGrid>

  <div class="grid grid-cols-2 gap-1.5">
    <Button
      size="sm"
      variant="outline"
      disabled={!control.canHome}
      title={control.homingEnabled
        ? "Run the homing cycle ($H)"
        : "Homing isn't configured on this machine ($22=0)."}
      onclick={() => control.command({ command: "home" })}
    >
      <House />Home
    </Button>
    <Button
      size="sm"
      variant="outline"
      disabled={!control.canUnlock}
      title="Clear the alarm without homing ($X)"
      onclick={() => control.command({ command: "unlock" })}
    >
      <LockOpen />Unlock
    </Button>
    <Button
      size="sm"
      variant="outline"
      disabled={!control.idle}
      title="Make the head's position work X0 Y0"
      onclick={() => control.command({ command: "setOrigin" })}
    >
      <Crosshair />Set origin
    </Button>
    <Button
      size="sm"
      variant="outline"
      disabled={!control.idle}
      title="Put work X0 Y0 back on machine X0 Y0"
      onclick={() => control.command({ command: "clearOrigin" })}
    >
      <LocateOff />Clear origin
    </Button>
    <Button
      size="sm"
      variant={control.airAssist ? "default" : "outline"}
      class="col-span-2"
      aria-pressed={control.airAssist ?? false}
      disabled={!control.idle}
      title="Air assist (M8 on, M9 off)"
      onclick={() => control.toggleAirAssist()}
    >
      <Wind />Air assist {control.airAssist ? "on" : "off"}
    </Button>
  </div>

  <div class="space-y-2 rounded-lg border border-destructive/40 p-2">
    <div class="flex items-center justify-between gap-2">
      <h3 class="text-xs font-medium">Laser test fire</h3>
      <span class="text-xs text-muted-foreground">
        max {TEST_FIRE_MAX_POWER}% · {TEST_FIRE_MAX_MS} ms
      </span>
    </div>
    <NumberField
      wide
      label="Power"
      unit="%"
      digits={1}
      value={control.power}
      oncommit={(power) => control.setPower(power)}
    />
    <NumberField
      wide
      label="Duration"
      unit="ms"
      digits={0}
      value={control.durationMs}
      oncommit={(ms) => control.setDuration(ms)}
    />
    <Button
      size="sm"
      variant="destructive"
      class="w-full"
      disabled={!control.idle}
      title={control.idle ? "The laser turns on. Wear eye protection." : notReady}
      onclick={() => control.testFire()}
    >
      <Flame />{control.firing
        ? "Firing…"
        : `Fire laser ${control.power}% · ${control.durationMs} ms`}
    </Button>
  </div>

  <p class="text-xs text-muted-foreground">
    Arrow keys jog one step while the canvas has focus and nothing is selected.
  </p>

  {#if control.error}
    <p role="alert" class="text-sm text-destructive">{control.error}</p>
  {/if}
</section>
