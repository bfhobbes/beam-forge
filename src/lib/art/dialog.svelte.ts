/** Which art library dialog is open: adding files, saving the selection, or none. */
export type ArtDialogMode = "add" | "save";

export class ArtDialog {
  mode = $state<ArtDialogMode | null>(null);

  open(mode: ArtDialogMode): void {
    this.mode = mode;
  }

  close(): void {
    this.mode = null;
  }
}

export const artDialog = new ArtDialog();
