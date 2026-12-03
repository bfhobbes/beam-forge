# Workspace modes: Prepare / Preview / Machine

Status: decided 2026-12-03 (#67). The user chose the recommended option for every open question below. Implementation is split into follow-up issues (see [Follow-up issues](#follow-up-issues)).

## The question

Today everything is one screen (`src/routes/+page.svelte`): tool rail and canvas (`src/lib/shell/CanvasArea.svelte`) on the left, an inspector (`src/lib/shell/Inspector.svelte`) on the right with four tabs (Properties, Layers, Art, Machine). The Machine tab stacks `ConnectionPanel`, `SetupChecklist`, `JobPanel`, `JogPad` and `MachineConsole`. The toolpath preview is a Design/Toolpath toggle over the same canvas (`src/lib/toolpath/preview.svelte.ts`, `ToolpathBar.svelte`). Frame and Run sit in the top bar (`src/lib/shell/TopBar.svelte`).

Designing, previewing and running compete for one screen: machine controls share the inspector with layers and art, the preview is a hidden canvas mode, and during a job the progress, overrides and jog pad are one tab of four. Bambu Studio splits these stages into top-level tabs (Prepare, Preview, Device) and switches to Device when a print starts (screenshots in the first comment on #67). Should Beam Forge do the same?

## Decision

Three workspace modes, chosen from a mode bar under the title bar:

- **Prepare**: design the job.
- **Preview**: check the toolpath and the pre-run checks, then frame and run.
- **Machine**: connect, set up, jog, and watch and control the running job on a live bed view.

Starting a design run or a file run switches to Machine. Nothing switches back when the job ends. A compact job strip shows the running job in Prepare and Preview. A jog popover reaches the head from any mode.

## Prototype

Branch [`prototype/workspace-modes`](https://github.com/bfhobbes/beam-forge/tree/prototype/workspace-modes) (throwaway, never merged). Run `npm run dev` on that branch and open the browser preview. It adds `src/lib/prototype/` (mode bar, Preview panel, job card, a fake toolpath planner and a simulated job) and rewires `+page.svelte`. Draw some shapes, press Ctrl+2 for Preview, then Run: the app switches to Machine and the simulated job burns across the bed view. Go back to Prepare (Ctrl+1) to see the job strip.

| Prepare                                 | Preview                                 |
| --------------------------------------- | --------------------------------------- |
| ![Prepare](workspace-modes/prepare.png) | ![Preview](workspace-modes/preview.png) |

| Machine, job running                    | Prepare with a job running, jog popover open                  |
| --------------------------------------- | ------------------------------------------------------------- |
| ![Machine](workspace-modes/machine.png) | ![Job strip and jog popover](workspace-modes/jog-popover.png) |

The prototype runs in the browser preview, which has no planner and no machine, so it fakes both: the toolpath is each object's bounding outline (scan lines on Fill layers) timed at feed rate, the job advances on a timer, and the jog popover moves a fake position. The Preview checks are made up. None of this is how the real modes should get their data.

### What changed after trying it

- **The canvas stays mounted across modes.** The first plan was a separate screen per mode. Keeping one `CanvasArea` and changing what is around it (tool rail in Prepare only, a different right column per mode, the job card under the canvas in Machine) keeps zoom and pan when switching, and switching is instant. The real implementation should do the same.
- **The design preview and the live job view need separate state.** `toolpathPreview` is one object that either plays back the planned design or follows a running job (`follow`/`unfollow`). With modes, the user can be in Preview checking the next design while a job runs, so one object can't do both: the prototype had to stop following when you entered Preview. The Machine issue splits them: a job view that owns the running job's toolpath and progress, and the design preview that keeps playback.
- **Frame and Run in one place only.** The prototype first had Run and Frame both in the mode bar and at the bottom of the Preview panel; two Run buttons on one screen felt wrong. They stay in the mode bar (every mode). The Preview panel keeps Export GCode. `JobPanel`'s own Start job… and Frame buttons duplicate the mode bar too; in Machine it keeps only Run file….
- **The job card belongs under the bed view, not in the side column.** A full-width strip under the canvas gives a long progress bar, and Pause and Stop sit next to what they act on. The side column keeps connection, setup, jog, test fire and console, and is still long: the setup checklist should collapse once done, and the console should be a collapsible section at the bottom.
- **Machine with no job shows the design, read-only.** Useful to see where the design sits on the bed relative to the head. Kept.
- **The mode bar's right side gets crowded** with the job strip, machine chip, estimate, Frame and Run. Below about 1280 px wide the job strip drops the time left and truncates the name.

## Layout

Two rows at the top, like Bambu Studio: the title bar from #64, then the mode bar.

```
┌─────────────────────────────────────────────────────────────────────────────────────┐
│ ◆ Beam Forge  File ▾  💾  ↶ ↷  │ Coaster ● │ Lid │ + │        Updates  ⓘ   ─ □ ✕ │  title bar (#64, #65)
├─────────────────────────────────────────────────────────────────────────────────────┤
│ [✎ Prepare] [👁 Preview] [⚙ Machine •]   [job strip] [● Idle ✥] ~3:20 [Frame] [Run] │  mode bar
├─────────────────────────────────────────────────────────────────────────────────────┤
│                                   (mode content)                                     │
├─────────────────────────────────────────────────────────────────────────────────────┤
│ Connected COM3 · Idle · Work X.. Y.. · Machine X.. Y..                 Cursor X.. Y.. │  status bar
└─────────────────────────────────────────────────────────────────────────────────────┘
```

- The machine chip (`● Idle ✥`) shows the connection and machine state and opens the jog popover.
- The dot on the Machine tab shows a job is running while you are in another mode.
- The job strip shows only while a job runs and you are not in Machine.

### Prepare

```
┌──┬──────────────────────────────────────────────┬───────────────────────────────┐
│ ↖│                              [Fills] [Snap]  │ Properties │ Layers │ Art      │
│ ▭│                                              ├───────────────────────────────┤
│ ◯│                design canvas                 │ selection properties /        │
│ ✎│               (editable, bed)                │ layer list and settings /     │
│ ⬡│                                              │ art library                   │
│ T│                                              │                               │
└──┴──────────────────────────────────────────────┴───────────────────────────────┘
```

The inspector loses its Machine tab. Everything else is as today.

### Preview

```
┌──────────────────────────────────────────────────┬───────────────────────────────┐
│                                                  │ Estimate  ~3:20               │
│                                                  │  ■ Cut      1:05              │
│          toolpath on the bed (read-only):        │  ■ Engrave  2:15              │
│          done moves solid, rest faint,           │ Bounds 120 × 80 mm at X10 Y10 │
│          head marker at the playhead             │ Placement: start from, anchor │
│                                                  │ Before you run                │
│                                                  │  ✓ Inside the bed             │
├──────────────────────────────────────────────────┤  ⚠ Not framed since change   │
│ ▶  ═══════════●══════════  1:12 / 3:20  1× 2× 5× │                               │
│ Layer Engrave (2 of 2) · Move 140 of 380          │ [Export GCode…]               │
└──────────────────────────────────────────────────┴───────────────────────────────┘
```

The Design/Toolpath toggle goes away: Preview is the toolpath view. Selection and drawing tools are off, as they are while the toolpath is shown today. The placement (start from, job origin anchor) moves out of the job dialog into this panel, so Run from Preview confirms in one step; Run from Prepare still opens the job dialog.

### Machine

```
┌──────────────────────────────────────────────────┬───────────────────────────────┐
│                                                  │ Machine  ● Connected COM3     │
│        live bed view: running job's toolpath,    │  status readout, settings…    │
│        burned so far solid, head at the          │ Set up this machine (collapses│
│        reported position; the design read-only   │  once done)                   │
│        when no job                               │ Jog pad, Home, Unlock,        │
│                                                  │  Set/Clear origin, air assist │
├──────────────────────────────────────────────────┤ Laser test fire               │
│ Coaster   Running   ═════════════▷── 62%         │ Run file…                     │
│ Layer Cut (1 of 2) · 4:10 elapsed · ~2:30 left   │ ▸ Console                     │
│ Feed ─●─ 100%  Power ─●─ 100%   [Pause] [Stop]   │                               │
└──────────────────────────────────────────────────┴───────────────────────────────┘
```

The job card under the bed view carries what `JobPanel` shows during and after a job: progress, layer, time left, overrides, Pause/Resume/Stop, the rejected-line prompt, the outcome (actual vs estimated time) and, after a test grid burn, "Save a test cell as preset…".

### Where each current panel goes

| Today                                                                                                 | Mode                                                                              |
| ----------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `ToolRail`, design canvas, Fills / Snap toggles                                                       | Prepare                                                                           |
| Inspector: Properties (`SelectionProperties`), Layers (`LayersPanel`), Art (`ArtPanel`)               | Prepare                                                                           |
| Design/Toolpath toggle                                                                                | Removed: the Prepare and Preview modes                                            |
| `ToolpathBar` (playback, scrubber, speed)                                                             | Preview                                                                           |
| `JobTimeEstimate` (top bar)                                                                           | Mode bar (all modes); per-layer times in the Preview panel                        |
| Frame, Run (top bar)                                                                                  | Mode bar (all modes)                                                              |
| `JobSetupDialog`: placement, bounds, checklist                                                        | Placement and bounds: Preview panel. Dialog stays for Run from Prepare and Export |
| `PreflightChecklist`                                                                                  | Preview panel (live), and the run dialogs as today                                |
| Export GCode (palette)                                                                                | Preview panel button, palette                                                     |
| `ConnectionPanel` (with `StatusReadout`, `SafetyNotice`, `LaserModeWarning`, `MachineSettingsDialog`) | Machine, side column                                                              |
| `SetupChecklist`                                                                                      | Machine, side column (collapses once done)                                        |
| `JobPanel` progress, overrides (`OverrideSliders`), pause/stop, outcome, test-grid preset             | Machine, job card under the bed view                                              |
| `JobPanel` Start job… / Frame                                                                         | Removed (mode bar)                                                                |
| `JobPanel` Run file…                                                                                  | Machine, side column; palette                                                     |
| `JobPanel` "Material test grid…"                                                                      | Prepare: palette and the Art tab (it adds to the design)                          |
| `JogPad` (jog, home, unlock, origin, air assist, test fire)                                           | Machine, side column; essentials also in the jog popover                          |
| `MachineConsole`                                                                                      | Machine, collapsible section at the bottom of the side column                     |
| `RunFileChecklist`, `TestGridDialog`, `ArtLibraryDialog`                                              | Dialogs, unchanged (open over any mode)                                           |
| `StatusBar` (connection, state, job %, positions, cursor)                                             | Every mode, unchanged                                                             |
| `UpdateManager`, `AboutPopover`                                                                       | Title bar (#64)                                                                   |

Shown in every mode: the mode bar (machine chip, estimate, Frame, Run), the job strip while a job runs (not in Machine), and the status bar.

## Answers to the open questions

Each was put to the user on 2026-12-03 with the alternatives below; the user chose the recommended option every time.

### 1. Mode contents

**Decided:** three modes as laid out above. A compact job strip (name, progress, time left, Pause, Stop; click opens Machine) shows in Prepare and Preview while a job runs.

Alternatives considered:

- Two modes, Design and Machine, keeping Preview as a canvas toggle. Smaller change, but the pre-run checks and placement stay in a dialog and the preview stays hidden.
- One screen, with Machine as its own resizable pane instead of an inspector tab. Machine controls stop competing with layers, but the canvas gets narrower and the job still has no full-size view.

### 2. Switching

**Decided:**

| Event                                                   | Mode change                                                    |
| ------------------------------------------------------- | -------------------------------------------------------------- |
| A design run starts (job dialog or checklist confirmed) | Switch to Machine                                              |
| A file run starts (Run file… checklist confirmed)       | Switch to Machine                                              |
| Frame (design or file, #40)                             | None                                                           |
| Test fire, jog, home                                    | None                                                           |
| Job finishes, stops or fails                            | None: Machine shows the result                                 |
| Run pressed in Prepare                                  | Opens the job dialog as today; Preview is not forced           |
| Run pressed in Preview                                  | Starts after the checklist (placement is already in the panel) |

The switch happens when the job actually starts, not when Run is pressed, so cancelling the dialog leaves you where you were. Bambu Studio also never switches back.

Alternatives considered: also switching for framing (framing is short and you usually want to stay on the design to adjust it), or never auto-switching (the job strip alone; but during a job the bed view and Stop button are what matter most).

### 3. Jogging outside Machine

**Decided:** a jog popover from the machine chip in the mode bar, in every mode: 8-way jog with step size, go to origin, Set origin, low-power test fire and the live position, plus "Open Machine for the full controls". This covers the Prepare-side features that need the head: user origin, "use current position" for the park position (#60) and test fire. The full jog pad stays in Machine. Arrow-key jogging keeps its rule (canvas focused, nothing selected); in Prepare the arrows nudge the selection as today.

Alternatives considered: always switching to Machine for anything that needs the head (an extra round trip for a two-second task), or a small docked jog panel at the bottom of Prepare's inspector (always taking space for something used occasionally).

### 4. Where the mode tabs go, and project tabs

**Decided:** two rows like Bambu Studio. Row 1 is #64's title bar (logo, File, Save, Undo/Redo, project tabs, Updates, About, window controls). Row 2 is the mode bar: modes on the left; job strip, machine chip, estimate, Frame and Run on the right. **Frame, Run and the estimate move from the title bar to the mode bar**, which makes #64's bar smaller.

The mode is **per window, not per project tab** (#65). Switching project tabs keeps the mode; Prepare and Preview show the active tab. Machine always shows the running job, whichever tab started it, labelled with that project's name. A job running from tab A while tab B is active: the job strip and Machine show A's job; Run is disabled (one machine, one job) with the hint "A job is running (A)"; clicking the strip goes to Machine, not to tab A.

Alternatives considered: one row with the modes as a segmented control in the title bar (crowded once #65 adds several project tabs), or modes per project tab (a tab could hide the running job, and Machine is about the one machine, not a project).

### 5. Keyboard and palette

**Decided:** Ctrl+1 / Ctrl+2 / Ctrl+3 for Prepare / Preview / Machine (free today; Ctrl+Tab stays with #65's project tabs), palette entries "Go to Prepare", "Go to Preview", "Go to Machine", and Space plays or pauses the toolpath in Preview. The "Toggle toolpath preview" action (`view.toolpath`) is replaced by "Go to Preview"; "Set up this machine…" (`machine.setup`) goes to Machine instead of the Machine tab.

Alternatives considered: F1/F2/F3 (F1 is conventionally help), or palette only.

### 6. Browser preview

Machine has the same layout with no fake data: the connection panel's existing "machine connection needs the desktop app" note, the bed view shows the design read-only, the job card says there is no job, and the jog popover's controls are disabled with the same note. Preview shows the planner's existing browser-preview message in place of the toolpath. The prototype's fake planner and job are prototype-only.

## Effect on other issues

- **#64 (custom title bar):** Frame, Run and the job estimate move to the mode bar. If #64 lands first it keeps them on the right of the title bar, and the mode bar issue moves them. Nothing else changes.
- **#65 (project tabs):** modes are per window; the running job belongs to its tab (as #65 says) but Machine and the job strip show it from any tab. The canvas view per tab (#65) also applies to Preview, which shows the same canvas.
- **#60 (park position):** "Use current position" in the profile editor can use the jog popover to move the head without leaving the dialog's context.
- **#40 (frame a file):** framing a file does not switch modes.
- **#61 (keep awake):** its Job panel toggle moves with the job card to Machine.

## Follow-up issues

Filed with label `triage`, one PR each:

- #68 Workspace modes: the mode bar with Prepare / Preview / Machine, Ctrl+1/2/3 and palette entries. No dependencies.
- #69 Preview mode panel: estimate by layer, bounds, placement and the live pre-run checklist. After #68.
- #70 Machine mode: live bed view and the job card under it, separate from the design preview. After #68.
- #71 Switch to Machine when a job starts, and the job strip in the other modes. After #68 and #70.
- #72 Jog popover from the machine chip on the mode bar. After #68.

#69, #70 and #72 are independent of each other once #68 is in.
