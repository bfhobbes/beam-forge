import type { Action } from "#lib/actions/registry.svelte.js";
import type { Workspace } from "./workspace.svelte.js";

/** The inspector tabs in Prepare. */
export type InspectorTab = "properties" | "layers" | "art";

export interface ShellActionDeps {
  workspace: Workspace;
  /** Opens an inspector tab. */
  showTab: (tab: InspectorTab) => void;
  art: {
    readonly available: boolean;
    readonly canSaveSelection: boolean;
    openDialog: (mode: "add" | "save") => void;
    importLightBurn: () => void;
  };
  setup: {
    readonly available: boolean;
    reopen: () => void;
  };
}

const NEEDS_DESKTOP = "The art library needs the desktop app";

/**
 * The window's art library and machine setup actions. Each goes to the mode
 * (and inspector tab) where its panel lives.
 */
export function shellActions({ workspace, showTab, art, setup }: ShellActionDeps): Action[] {
  const showArt = () => {
    workspace.show("prepare");
    showTab("art");
  };
  return [
    {
      id: "art.show",
      title: "Show the art library",
      group: "Art",
      keywords: ["clip art", "shapes", "icons", "arrows", "frames", "library", "symbols"],
      run: showArt,
    },
    {
      id: "art.add",
      title: "Add art to the art library…",
      group: "Art",
      keywords: ["clip art", "import", "svg", "dxf", "folder", "library"],
      enabled: () => art.available,
      hint: NEEDS_DESKTOP,
      run: () => {
        showArt();
        art.openDialog("add");
      },
    },
    {
      id: "art.import-lightburn",
      title: "Import LightBurn art library…",
      group: "Art",
      keywords: ["lbart", "lightburn", "clip art", "library", "import"],
      enabled: () => art.available,
      hint: NEEDS_DESKTOP,
      run: () => {
        showArt();
        art.importLightBurn();
      },
    },
    // Saving the selection reads the design's selection, which only Prepare shows.
    ...workspace.prepareOnly([
      {
        id: "art.save-selection",
        title: "Save selection to art library…",
        group: "Art",
        keywords: ["clip art", "logo", "keep", "reuse", "library"],
        enabled: () => art.available && art.canSaveSelection,
        hint: () => (art.available ? "Select something first" : NEEDS_DESKTOP),
        run: () => {
          showTab("art");
          art.openDialog("save");
        },
      },
    ]),
    {
      id: "machine.setup",
      title: "Set up this machine…",
      group: "Machine",
      keywords: ["setup", "wizard", "checklist", "first run", "calibrate", "profile"],
      enabled: () => setup.available,
      hint: "Connect to a machine first",
      run: () => {
        workspace.show("machine");
        setup.reopen();
      },
    },
  ];
}
