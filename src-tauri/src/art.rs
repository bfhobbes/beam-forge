//! Art library commands over `bf_core::art`. User libraries are stored in
//! `art/` in the app data directory, next to `presets/`; the built-in set
//! is part of the build. LightBurn `.lbart` libraries import as user
//! libraries. Reading and writing libraries runs off the main thread, since
//! a library of many drawings can be large.

use std::path::PathBuf;
use std::sync::Mutex;

use bf_core::art::{
    ART_EXTENSIONS, ArtAdded, ArtCatalog, ArtImported, ArtItem, ArtItemInfo, ArtLibraryInfo,
    ArtStore, ArtTarget,
};
use bf_core::import::ImportedPath;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};
use ts_rs::TS;

use crate::files;

const ART_FILES: &[files::Filter] = &[("SVG or DXF", ART_EXTENSIONS)];
const LIGHTBURN_FILES: &[files::Filter] = &[("LightBurn art library", &["lbart"])];

/// A saved item and the library it is now in.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct SavedArt {
    pub item: ArtItemInfo,
    pub library: ArtLibraryInfo,
}

/// Where user libraries are stored (`<app data>/art` unless a test says
/// otherwise), and the paths the next "add" uses instead of asking, for
/// tests (the native dialog can't run under the mock runtime).
#[derive(Default)]
pub struct Art {
    dir: Mutex<Option<PathBuf>>,
    picked: Mutex<Option<Vec<PathBuf>>>,
}

impl Art {
    #[cfg(test)]
    pub fn use_dir(&self, dir: PathBuf) {
        *self.dir.lock().unwrap() = Some(dir);
    }

    #[cfg(test)]
    pub fn pick(&self, paths: Vec<PathBuf>) {
        *self.picked.lock().unwrap() = Some(paths);
    }

    fn store<R: Runtime>(app: &AppHandle<R>) -> Result<ArtStore, String> {
        let mut dir = app.state::<Art>().inner().dir.lock().unwrap();
        if dir.is_none() {
            let data = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Couldn't find the app data folder: {error}"))?;
            *dir = Some(data.join("art"));
        }
        Ok(ArtStore::new(dir.clone().unwrap_or_default()))
    }

    fn picked<R: Runtime>(app: &AppHandle<R>) -> Option<Vec<PathBuf>> {
        app.state::<Art>().inner().picked.lock().unwrap().take()
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

/// Every library's items, without their geometry.
#[tauri::command]
pub async fn art_catalog<R: Runtime>(app: AppHandle<R>) -> Result<ArtCatalog, String> {
    blocking(move || Art::store(&app)?.catalog().map_err(|e| e.to_string())).await
}

/// One item with its paths, to draw a thumbnail or place it.
#[tauri::command]
pub async fn art_item<R: Runtime>(
    app: AppHandle<R>,
    library: String,
    id: String,
) -> Result<ArtItem, String> {
    blocking(move || {
        Art::store(&app)?
            .item(&library, &id)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Asks for SVG/DXF files (or, with `folder`, a folder of them) and copies
/// them into `target`. Null if the user cancelled.
#[tauri::command]
pub async fn art_add<R: Runtime>(
    app: AppHandle<R>,
    target: ArtTarget,
    folder: bool,
) -> Result<Option<ArtAdded>, String> {
    blocking(move || {
        let paths = match Art::picked(&app) {
            Some(paths) => paths,
            None if folder => match files::pick_folder(&app, "Add a folder of art") {
                Some(path) => vec![path],
                None => return Ok(None),
            },
            None => match files::pick_files(&app, "Add art", ART_FILES) {
                Some(paths) => paths,
                None => return Ok(None),
            },
        };
        Art::store(&app)?
            .add_files(&target, &paths)
            .map(Some)
            .map_err(|e| e.to_string())
    })
    .await
}

/// Asks for LightBurn art libraries (`.lbart`) and imports each as a
/// library named after its file, replacing what an earlier import of the
/// same file brought in. Null if the user cancelled.
#[tauri::command]
pub async fn art_import_lightburn<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Option<ArtImported>, String> {
    blocking(move || {
        let paths = match Art::picked(&app) {
            Some(paths) => paths,
            None => {
                match files::pick_files(&app, "Import LightBurn art libraries", LIGHTBURN_FILES) {
                    Some(paths) => paths,
                    None => return Ok(None),
                }
            }
        };
        Ok(Some(Art::store(&app)?.import_lightburn_files(&paths)))
    })
    .await
}

/// Saves paths (the selection, flattened) as a new item in `target`.
#[tauri::command]
pub async fn art_save<R: Runtime>(
    app: AppHandle<R>,
    target: ArtTarget,
    name: String,
    category: String,
    paths: Vec<ImportedPath>,
) -> Result<SavedArt, String> {
    blocking(move || {
        let (item, library) = Art::store(&app)?
            .save(&target, &name, &category, paths)
            .map_err(|e| e.to_string())?;
        Ok(SavedArt { item, library })
    })
    .await
}

#[tauri::command]
pub async fn art_delete_item<R: Runtime>(
    app: AppHandle<R>,
    library: String,
    id: String,
) -> Result<ArtCatalog, String> {
    blocking(move || {
        Art::store(&app)?
            .delete_item(&library, &id)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn art_delete_library<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> Result<ArtCatalog, String> {
    blocking(move || {
        Art::store(&app)?
            .delete_library(&id)
            .map_err(|e| e.to_string())
    })
    .await
}
