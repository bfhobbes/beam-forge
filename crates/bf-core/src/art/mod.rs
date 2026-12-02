//! The art library: reusable vector art to place in a design.
//!
//! The [built-in](BUILT_IN) starter set is SVG drawn for Beam Forge
//! (`crates/bf-core/art`), embedded in the build and read-only. User
//! libraries live in the app data directory, one folder each:
//! `art/<library id>/library.json` names the library and lists its items
//! (no geometry, so the catalogue reads fast however big the art is), and
//! `art/<library id>/items/<item id>.json` holds each item's paths. Items are
//! copied in (from SVG/DXF files, a saved selection or a LightBurn library,
//! see [`lightburn`]), not linked, so a library survives its sources moving.
//!
//! An item is paths in millimetres with their colours, like an imported
//! drawing. Placing one is the UI's job (`src/lib/art`).

pub mod lightburn;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::import::{ImportError, ImportedPath, LengthUnit, dxf, svg};
use crate::machine::valid_id;
use crate::presets::write_atomically;

/// The library index format this build writes: format 2 is a folder per
/// library. Format 1 (one JSON file per library, items included) is
/// migrated when the catalogue is read.
pub const ART_FORMAT: u32 = 2;
const SINGLE_FILE_FORMAT: u32 = 1;

/// Marks a file as a Beam Forge art library.
pub const ART_KIND: &str = "beam-forge-art-library";

/// The built-in library's id. No user library can have it.
pub const BUILT_IN: &str = "built-in";

/// Ids of items that came from a LightBurn library start with this, so a
/// re-import knows which to replace.
const LIGHTBURN_ITEM: &str = "lightburn-";

/// One piece of art.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtItem {
    /// Unique within its library.
    pub id: String,
    pub name: String,
    pub category: String,
    /// Bottom to top, in mm, Y up. Where they sit doesn't matter: placing
    /// an item centres it.
    pub paths: Vec<ImportedPath>,
}

/// A whole library with its geometry: the built-in set.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtLibrary {
    pub id: String,
    pub name: String,
    pub items: Vec<ArtItem>,
}

/// An item as the catalogue lists it: no geometry, so listing stays cheap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtItemInfo {
    pub id: String,
    pub name: String,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtLibraryInfo {
    pub id: String,
    pub name: String,
    /// The read-only starter set.
    pub built_in: bool,
    pub items: Vec<ArtItemInfo>,
}

/// Every library: the built-in one first, then the user's by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtCatalog {
    pub libraries: Vec<ArtLibraryInfo>,
    /// Library files that couldn't be read, each with the reason. They are
    /// left on disk for the user to repair.
    pub problems: Vec<String>,
}

/// Which user library new items go into.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub enum ArtTarget {
    Existing { id: String },
    New { name: String },
}

/// What adding files or importing a library did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtAdded {
    /// The library the items went into, after adding them.
    pub library: ArtLibraryInfo,
    pub added: u32,
    /// Items an import replaced: those from an earlier import of the same file.
    pub replaced: u32,
    /// Files and shapes left out, and DXFs read in millimetres because they
    /// didn't say, each worded for the user.
    pub notes: Vec<String>,
}

/// What importing LightBurn libraries did, file by file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "art/")]
pub struct ArtImported {
    /// One per file that brought in some art.
    pub libraries: Vec<ArtAdded>,
    /// Files that brought in nothing, each with the reason.
    pub failed: Vec<String>,
}

/// Why the art library couldn't be read or changed, worded for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtError(String);

impl fmt::Display for ArtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ArtError {}

fn error(text: impl Into<String>) -> ArtError {
    ArtError(text.into())
}

impl ArtItem {
    fn info(&self) -> ArtItemInfo {
        ArtItemInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            category: self.category.clone(),
        }
    }

    fn validate(&self) -> Result<(), ArtError> {
        if !valid_id(&self.id) {
            return Err(error(format!("{} isn't an art item id.", self.id)));
        }
        if self.name.trim().is_empty() {
            return Err(error("An art item has no name."));
        }
        if self.paths.is_empty() {
            return Err(error(format!("“{}” has no shapes.", self.name)));
        }
        Ok(())
    }
}

impl ArtLibrary {
    pub fn info(&self, built_in: bool) -> ArtLibraryInfo {
        ArtLibraryInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            built_in,
            items: self.items.iter().map(ArtItem::info).collect(),
        }
    }
}

/// A library's `library.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LibraryIndex {
    kind: String,
    format_version: u32,
    id: String,
    name: String,
    items: Vec<ArtItemInfo>,
}

/// A format 1 library file, items and all.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SingleFileLibrary {
    id: String,
    name: String,
    items: Vec<ArtItem>,
}

/// Checks a library file's kind and format and reads it.
fn parse<T: serde::de::DeserializeOwned>(json: &str, format: u32) -> Result<T, ArtError> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| error(format!("the JSON is malformed ({e})")))?;
    if value.get("kind").and_then(Value::as_str) != Some(ART_KIND) {
        return Err(error("it isn't a Beam Forge art library"));
    }
    match value.get("formatVersion").and_then(Value::as_u64) {
        Some(version) if version > u64::from(ART_FORMAT) => Err(error(format!(
            "it was saved by a newer Beam Forge (format {version})"
        ))),
        Some(version) if version == u64::from(format) => {
            serde_json::from_value(value).map_err(|e| error(format!("it isn't valid: {e}")))
        }
        _ => Err(error(format!("expected a format {format} art library"))),
    }
}

impl LibraryIndex {
    fn new(id: String, name: &str) -> Self {
        LibraryIndex {
            kind: ART_KIND.to_string(),
            format_version: ART_FORMAT,
            id,
            name: name.trim().to_string(),
            items: Vec::new(),
        }
    }

    fn info(&self) -> ArtLibraryInfo {
        ArtLibraryInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            built_in: false,
            items: self.items.clone(),
        }
    }

    fn from_json(json: &str) -> Result<Self, ArtError> {
        let index: LibraryIndex = parse(json, ART_FORMAT)?;
        index.validate()?;
        Ok(index)
    }

    fn validate(&self) -> Result<(), ArtError> {
        if !valid_id(&self.id) || self.id == BUILT_IN {
            return Err(error(format!("{} isn't an art library id.", self.id)));
        }
        if self.name.is_empty() {
            return Err(error("An art library has no name."));
        }
        let mut ids = std::collections::HashSet::new();
        for item in &self.items {
            if !valid_id(&item.id) || !ids.insert(item.id.as_str()) {
                return Err(error(format!(
                    "Art item id “{}” is invalid or used twice.",
                    item.id
                )));
            }
        }
        Ok(())
    }

    /// An item id no item here has.
    fn new_item_id(&self) -> String {
        loop {
            let id = new_id("item");
            if !self.items.iter().any(|other| other.id == id) {
                return id;
            }
        }
    }
}

/// An id from the clock and a counter: unique within a run and unlikely to
/// clash across runs.
fn new_id(prefix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_nanos() as u64)
        .unwrap_or_default();
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{nanos:x}-{count:x}")
}

/// Lower-case ASCII letters and digits with single hyphens between runs:
/// "D&D (1)" → "d-d-1". Empty if nothing is left.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// The library id a LightBurn file imports into, the same every time.
pub fn lightburn_library_id(file_stem: &str) -> String {
    let mut slug = slug(file_stem);
    if slug.is_empty() {
        slug = "library".into();
    }
    let mut id = format!("lightburn-{slug}");
    id.truncate(64);
    id.trim_end_matches('-').to_string()
}

/// The built-in SVGs: (category, file stem, markup).
const BUILT_IN_SVGS: &[(&str, &str, &str)] = &[
    (
        "Shapes",
        "square",
        include_str!("../../art/shapes/square.svg"),
    ),
    (
        "Shapes",
        "rectangle",
        include_str!("../../art/shapes/rectangle.svg"),
    ),
    (
        "Shapes",
        "rounded-rectangle",
        include_str!("../../art/shapes/rounded-rectangle.svg"),
    ),
    (
        "Shapes",
        "circle",
        include_str!("../../art/shapes/circle.svg"),
    ),
    ("Shapes", "oval", include_str!("../../art/shapes/oval.svg")),
    (
        "Shapes",
        "triangle",
        include_str!("../../art/shapes/triangle.svg"),
    ),
    (
        "Shapes",
        "diamond",
        include_str!("../../art/shapes/diamond.svg"),
    ),
    (
        "Shapes",
        "pentagon",
        include_str!("../../art/shapes/pentagon.svg"),
    ),
    (
        "Shapes",
        "hexagon",
        include_str!("../../art/shapes/hexagon.svg"),
    ),
    (
        "Shapes",
        "octagon",
        include_str!("../../art/shapes/octagon.svg"),
    ),
    ("Shapes", "star", include_str!("../../art/shapes/star.svg")),
    (
        "Shapes",
        "heart",
        include_str!("../../art/shapes/heart.svg"),
    ),
    (
        "Arrows",
        "arrow-right",
        include_str!("../../art/arrows/arrow-right.svg"),
    ),
    (
        "Arrows",
        "arrow-left",
        include_str!("../../art/arrows/arrow-left.svg"),
    ),
    (
        "Arrows",
        "arrow-up",
        include_str!("../../art/arrows/arrow-up.svg"),
    ),
    (
        "Arrows",
        "double-arrow",
        include_str!("../../art/arrows/double-arrow.svg"),
    ),
    (
        "Arrows",
        "chevron",
        include_str!("../../art/arrows/chevron.svg"),
    ),
    (
        "Arrows",
        "curved-arrow",
        include_str!("../../art/arrows/curved-arrow.svg"),
    ),
    (
        "Frames & borders",
        "double-frame",
        include_str!("../../art/frames/double-frame.svg"),
    ),
    (
        "Frames & borders",
        "rounded-frame",
        include_str!("../../art/frames/rounded-frame.svg"),
    ),
    (
        "Frames & borders",
        "ring",
        include_str!("../../art/frames/ring.svg"),
    ),
    (
        "Frames & borders",
        "oval-frame",
        include_str!("../../art/frames/oval-frame.svg"),
    ),
    (
        "Frames & borders",
        "scalloped-frame",
        include_str!("../../art/frames/scalloped-frame.svg"),
    ),
    (
        "Frames & borders",
        "stitched-border",
        include_str!("../../art/frames/stitched-border.svg"),
    ),
    ("Icons", "house", include_str!("../../art/icons/house.svg")),
    (
        "Icons",
        "paw-print",
        include_str!("../../art/icons/paw-print.svg"),
    ),
    (
        "Icons",
        "crescent-moon",
        include_str!("../../art/icons/crescent-moon.svg"),
    ),
    ("Icons", "sun", include_str!("../../art/icons/sun.svg")),
    (
        "Icons",
        "lightning-bolt",
        include_str!("../../art/icons/lightning-bolt.svg"),
    ),
    ("Icons", "leaf", include_str!("../../art/icons/leaf.svg")),
    (
        "Icons",
        "check-mark",
        include_str!("../../art/icons/check-mark.svg"),
    ),
    ("Icons", "cross", include_str!("../../art/icons/cross.svg")),
    (
        "Icons",
        "music-note",
        include_str!("../../art/icons/music-note.svg"),
    ),
];

/// "rounded-rectangle" → "Rounded rectangle".
fn display_name(stem: &str) -> String {
    let words = stem.replace(['-', '_'], " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The starter set, read once. Its SVGs are part of the build, so one
/// failing to read is a bug the tests catch.
pub fn built_in() -> &'static ArtLibrary {
    static LIBRARY: OnceLock<ArtLibrary> = OnceLock::new();
    LIBRARY.get_or_init(|| ArtLibrary {
        id: BUILT_IN.to_string(),
        name: "Built-in".to_string(),
        items: BUILT_IN_SVGS
            .iter()
            .map(|(category, stem, markup)| ArtItem {
                id: (*stem).to_string(),
                name: display_name(stem),
                category: (*category).to_string(),
                paths: svg::import_svg_str(markup)
                    .map(|drawing| drawing.paths)
                    .unwrap_or_else(|e| panic!("built-in art {stem} doesn't read: {e}")),
            })
            .collect(),
    })
}

/// File types that can be added to a library.
pub const ART_EXTENSIONS: &[&str] = &["svg", "svgz", "dxf"];

fn is_art_file(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ART_EXTENSIONS
            .iter()
            .any(|allowed| extension.eq_ignore_ascii_case(allowed))
    })
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The art files under `dir`, in name order, subfolders included.
fn art_files(dir: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            art_files(&path, found)?;
        } else if is_art_file(&path) {
            found.push(path);
        }
    }
    Ok(())
}

/// Reads one SVG or DXF as an item named after the file, in the category
/// named after its folder. A DXF that doesn't give its units is read in
/// millimetres, and `notes` says so.
fn read_item(path: &Path, notes: &mut Vec<String>) -> Result<ArtItem, String> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", file_name(path)))?;
    let is_dxf = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dxf"));
    let drawing = if is_dxf {
        match dxf::import_dxf(&data, None, crate::text::system_fonts()) {
            Err(ImportError::NeedsUnits { .. }) => {
                notes.push(format!(
                    "{}: no units given, read in millimetres.",
                    file_name(path)
                ));
                dxf::import_dxf(
                    &data,
                    Some(LengthUnit::Millimeters),
                    crate::text::system_fonts(),
                )
            }
            result => result,
        }
    } else {
        svg::import_svg(&data)
    }
    .map_err(|e| format!("{}: {e}", file_name(path)))?;
    let category = path
        .parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(ArtItem {
        id: String::new(),
        name: stem(path),
        category,
        paths: drawing.paths,
    })
}

/// User libraries on disk, a folder each, plus the built-in set.
#[derive(Debug, Clone)]
pub struct ArtStore {
    dir: PathBuf,
}

fn not_found(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::NotFound
}

impl ArtStore {
    /// Libraries in `dir`, usually `<app data>/art`.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        ArtStore { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder for user library `id`.
    fn library_dir(&self, id: &str) -> Result<PathBuf, ArtError> {
        if id == BUILT_IN {
            return Err(error("The built-in art can't be changed."));
        }
        if !valid_id(id) {
            return Err(error(format!("{id} isn't an art library id.")));
        }
        Ok(self.dir.join(id))
    }

    fn item_path(&self, library: &str, id: &str) -> Result<PathBuf, ArtError> {
        if !valid_id(id) {
            return Err(error(format!("{id} isn't an art item id.")));
        }
        Ok(self
            .library_dir(library)?
            .join("items")
            .join(format!("{id}.json")))
    }

    /// The built-in library, then each user library by name. Libraries
    /// still in the single-file format are moved to a folder first. One that
    /// can't be read is listed in `problems` instead of failing the rest.
    pub fn catalog(&self) -> Result<ArtCatalog, ArtError> {
        let mut problems = Vec::new();
        let entries: Vec<PathBuf> = match fs::read_dir(&self.dir) {
            Ok(entries) => entries.filter_map(Result::ok).map(|e| e.path()).collect(),
            Err(e) if not_found(&e) => Vec::new(),
            Err(e) => return Err(error(format!("Couldn't read the art library folder: {e}"))),
        };
        let mut folders = Vec::new();
        for path in entries {
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                match self.migrate(&path) {
                    Ok(folder) => folders.push(folder),
                    Err(e) => problems.push(format!("{}: {e}", file_name(&path))),
                }
            }
        }
        folders.sort();
        folders.dedup();
        let mut users = Vec::new();
        for folder in folders {
            let index = folder.join("library.json");
            match fs::read_to_string(&index)
                .map_err(|e| error(e.to_string()))
                .and_then(|json| LibraryIndex::from_json(&json))
            {
                Ok(library) if folder.file_name() == Some(library.id.as_ref()) => {
                    users.push(library.info());
                }
                Ok(library) => problems.push(format!(
                    "{}: names library {} instead.",
                    file_name(&folder),
                    library.id
                )),
                Err(e) => problems.push(format!("{}: {e}", file_name(&folder))),
            }
        }
        users.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        problems.sort();
        let mut libraries = vec![built_in().info(true)];
        libraries.extend(users);
        Ok(ArtCatalog {
            libraries,
            problems,
        })
    }

    /// Moves a format 1 library file into its own folder and deletes it.
    fn migrate(&self, file: &Path) -> Result<PathBuf, ArtError> {
        let json = fs::read_to_string(file).map_err(|e| error(e.to_string()))?;
        let old: SingleFileLibrary = parse(&json, SINGLE_FILE_FORMAT)?;
        if file.file_stem() != Some(old.id.as_ref()) {
            return Err(error(format!("names library {} instead", old.id)));
        }
        let folder = self.library_dir(&old.id)?;
        if folder.join("library.json").exists() {
            return Err(error("a library with its id already has a folder"));
        }
        let mut index = LibraryIndex::new(old.id, &old.name);
        index.validate()?;
        for item in old.items {
            item.validate()?;
            self.write_item(&index.id, &item)?;
            index.items.push(item.info());
        }
        self.write_index(&index)?;
        fs::remove_file(file).map_err(|e| error(e.to_string()))?;
        Ok(folder)
    }

    /// A user library's index. One that's gone is an error.
    fn read_index(&self, id: &str) -> Result<LibraryIndex, ArtError> {
        let path = self.library_dir(id)?.join("library.json");
        let json = fs::read_to_string(&path).map_err(|e| {
            if not_found(&e) {
                error("That art library no longer exists.")
            } else {
                error(format!("Couldn't read the art library: {e}"))
            }
        })?;
        let index = LibraryIndex::from_json(&json)
            .map_err(|e| error(format!("Couldn't read the art library: {e}.")))?;
        if index.id != id {
            return Err(error(
                "Couldn't read the art library: it names another library.",
            ));
        }
        Ok(index)
    }

    fn write_index(&self, index: &LibraryIndex) -> Result<(), ArtError> {
        index.validate()?;
        let path = self.library_dir(&index.id)?.join("library.json");
        let json = serde_json::to_string_pretty(index).map_err(|e| error(e.to_string()))?;
        write_atomically(&path, &json)
            .map_err(|e| error(format!("Couldn't save the art library: {e}")))
    }

    fn write_item(&self, library: &str, item: &ArtItem) -> Result<(), ArtError> {
        let path = self.item_path(library, &item.id)?;
        let json = serde_json::to_string(item).map_err(|e| error(e.to_string()))?;
        write_atomically(&path, &json)
            .map_err(|e| error(format!("Couldn't save the art library: {e}")))
    }

    /// One item, built-in or the user's.
    pub fn item(&self, library: &str, id: &str) -> Result<ArtItem, ArtError> {
        if library == BUILT_IN {
            return built_in()
                .items
                .iter()
                .find(|item| item.id == id)
                .cloned()
                .ok_or_else(|| error("That art item no longer exists."));
        }
        let path = self.item_path(library, id)?;
        let json = fs::read_to_string(&path).map_err(|e| {
            if not_found(&e) {
                error("That art item no longer exists.")
            } else {
                error(format!("Couldn't read the art item: {e}"))
            }
        })?;
        let item: ArtItem = serde_json::from_str(&json)
            .map_err(|e| error(format!("Couldn't read the art item: {e}")))?;
        if item.id != id {
            return Err(error("Couldn't read the art item: it names another item."));
        }
        Ok(item)
    }

    /// The library `target` names, or a new empty one (not yet saved).
    fn open(&self, target: &ArtTarget) -> Result<LibraryIndex, ArtError> {
        match target {
            ArtTarget::Existing { id } => self.read_index(id),
            ArtTarget::New { name } => {
                if name.trim().is_empty() {
                    return Err(error("Give the new art library a name."));
                }
                Ok(LibraryIndex::new(new_id("art"), name))
            }
        }
    }

    /// Gives `item` a new id, saves it and lists it in `index` (which the
    /// caller then saves).
    fn push(&self, index: &mut LibraryIndex, mut item: ArtItem) -> Result<ArtItemInfo, ArtError> {
        item.id = index.new_item_id();
        item.name = item.name.trim().to_string();
        item.category = item.category.trim().to_string();
        item.validate()?;
        self.write_item(&index.id, &item)?;
        index.items.push(item.info());
        Ok(item.info())
    }

    /// Adds the SVG and DXF files among `paths` to `target`; a folder adds
    /// every such file under it. Each item is named after its file and
    /// filed under its folder's name. Files that can't be read are left out
    /// and listed in `notes`; if none can be, nothing is saved.
    pub fn add_files(&self, target: &ArtTarget, paths: &[PathBuf]) -> Result<ArtAdded, ArtError> {
        let mut index = self.open(target)?;
        let mut files = Vec::new();
        let mut notes = Vec::new();
        for path in paths {
            if path.is_dir() {
                art_files(path, &mut files)
                    .map_err(|e| error(format!("Couldn't read {}: {e}", path.display())))?;
            } else if is_art_file(path) {
                files.push(path.clone());
            } else {
                notes.push(format!("{}: not an SVG or DXF file.", file_name(path)));
            }
        }
        let mut items = Vec::new();
        for path in &files {
            match read_item(path, &mut notes) {
                Ok(item) => items.push(item),
                Err(note) => notes.push(note),
            }
        }
        if items.is_empty() {
            let why = notes.first().cloned().unwrap_or_default();
            return Err(error(if files.is_empty() && notes.is_empty() {
                "There are no SVG or DXF files there.".to_string()
            } else {
                format!("No art could be added. {why}")
            }));
        }
        let added = items.len() as u32;
        for item in items {
            self.push(&mut index, item)?;
        }
        self.write_index(&index)?;
        Ok(ArtAdded {
            library: index.info(),
            added,
            replaced: 0,
            notes,
        })
    }

    /// Saves paths (e.g. the selection) as a new item in `target`.
    pub fn save(
        &self,
        target: &ArtTarget,
        name: &str,
        category: &str,
        paths: Vec<ImportedPath>,
    ) -> Result<(ArtItemInfo, ArtLibraryInfo), ArtError> {
        let mut index = self.open(target)?;
        let item = self.push(
            &mut index,
            ArtItem {
                id: String::new(),
                name: name.to_string(),
                category: category.to_string(),
                paths,
            },
        )?;
        self.write_index(&index)?;
        Ok((item, index.info()))
    }

    /// Imports a LightBurn art library (`.lbart`) as a library named after
    /// the file. Importing the same file again replaces the items it brought
    /// in before, keeping any added since. Bitmaps and text without an
    /// outline are left out and listed in `notes`.
    pub fn import_lightburn(&self, path: &Path) -> Result<ArtAdded, ArtError> {
        let name = stem(path);
        let data = fs::read(path).map_err(|e| error(format!("Couldn't read it: {e}")))?;
        let items = lightburn::read_lbart(&data)
            .map_err(|e| error(format!("This isn't a LightBurn art library: {e}.")))?;
        let notes = lightburn::notes(&items);
        let usable: Vec<_> = items
            .into_iter()
            .enumerate()
            .filter(|(_, item)| !item.paths.is_empty())
            .collect();
        if usable.is_empty() {
            let why = notes.join(" ");
            return Err(error(format!("Nothing in it can be cut as vectors. {why}")));
        }
        let id = lightburn_library_id(&name);
        let mut index = match self.read_index(&id) {
            Ok(index) => index,
            Err(_) if !self.library_dir(&id)?.join("library.json").exists() => {
                LibraryIndex::new(id.clone(), &name)
            }
            Err(e) => return Err(e),
        };
        let (old, kept): (Vec<_>, Vec<_>) = index
            .items
            .drain(..)
            .partition(|item| item.id.starts_with(LIGHTBURN_ITEM));
        let mut fresh = Vec::new();
        for (n, item) in usable {
            let item = ArtItem {
                id: format!("{LIGHTBURN_ITEM}{n}"),
                name: if item.name.is_empty() {
                    format!("Item {}", n + 1)
                } else {
                    item.name
                },
                category: String::new(),
                paths: item.paths,
            };
            self.write_item(&id, &item)?;
            fresh.push(item.info());
        }
        // Items the earlier import had that this one doesn't.
        for gone in old.iter().filter(|o| !fresh.iter().any(|f| f.id == o.id)) {
            let _ = fs::remove_file(self.item_path(&id, &gone.id)?);
        }
        let added = fresh.len() as u32;
        index.items = fresh.into_iter().chain(kept).collect();
        index.name = name.trim().to_string();
        if index.name.is_empty() {
            index.name = "LightBurn library".into();
        }
        self.write_index(&index)?;
        Ok(ArtAdded {
            library: index.info(),
            added,
            replaced: old.len() as u32,
            notes,
        })
    }

    /// Imports several LightBurn libraries; a file that fails doesn't stop
    /// the rest.
    pub fn import_lightburn_files(&self, paths: &[PathBuf]) -> ArtImported {
        let mut imported = ArtImported {
            libraries: Vec::new(),
            failed: Vec::new(),
        };
        for path in paths {
            match self.import_lightburn(path) {
                Ok(added) => imported.libraries.push(added),
                Err(e) => imported.failed.push(format!("{}: {e}", file_name(path))),
            }
        }
        imported
    }

    /// Removes one item from a user library.
    pub fn delete_item(&self, library: &str, id: &str) -> Result<ArtCatalog, ArtError> {
        let mut index = self.read_index(library)?;
        let before = index.items.len();
        index.items.retain(|item| item.id != id);
        if index.items.len() != before {
            self.write_index(&index)?;
            match fs::remove_file(self.item_path(library, id)?) {
                Err(e) if !not_found(&e) => {
                    return Err(error(format!("Couldn't delete the art item: {e}")));
                }
                _ => {}
            }
        }
        self.catalog()
    }

    /// Deletes a user library and its items.
    pub fn delete_library(&self, id: &str) -> Result<ArtCatalog, ArtError> {
        let folder = self.library_dir(id)?;
        match fs::remove_dir_all(&folder) {
            Ok(()) => {}
            Err(e) if not_found(&e) => {}
            Err(e) => return Err(error(format!("Couldn't delete the art library: {e}"))),
        }
        self.catalog()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use super::*;
    use crate::import::{ImportedPoint, ImportedSegment, ImportedSubpath};

    fn temp_dir(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bf-core-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// The paths' bounding box over their end and control points: (min x,
    /// min y, max x, max y).
    fn bounds(paths: &[ImportedPath]) -> (f64, f64, f64, f64) {
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut add = |p: ImportedPoint| {
            b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
        };
        for subpath in paths.iter().flat_map(|path| &path.subpaths) {
            add(subpath.start);
            for segment in &subpath.segments {
                add(segment.to());
            }
        }
        b
    }

    fn square(size: f64) -> Vec<ImportedPath> {
        let p = |x, y| ImportedPoint { x, y };
        vec![ImportedPath {
            name: String::new(),
            color: "#ff0000".into(),
            subpaths: vec![ImportedSubpath {
                start: p(0.0, 0.0),
                segments: [p(size, 0.0), p(size, size), p(0.0, size)]
                    .into_iter()
                    .map(|to| ImportedSegment::Line { to })
                    .collect(),
                closed: true,
            }],
        }]
    }

    const SVG_10MM: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect width="10" height="10" fill="none" stroke="black"/></svg>"#;

    #[test]
    fn the_built_in_set_reads_with_its_categories_and_sizes() {
        let library = built_in();
        assert!(library.items.len() >= 30, "{}", library.items.len());
        let categories: std::collections::BTreeSet<_> =
            library.items.iter().map(|i| i.category.as_str()).collect();
        assert_eq!(
            categories.into_iter().collect::<Vec<_>>(),
            ["Arrows", "Frames & borders", "Icons", "Shapes"]
        );
        for item in &library.items {
            assert!(!item.paths.is_empty(), "{}", item.id);
        }
        let square = library.items.iter().find(|i| i.id == "square").unwrap();
        assert_eq!(square.name, "Square");
        let (x0, y0, x1, y1) = bounds(&square.paths);
        assert!(((x1 - x0) - 20.0).abs() < 1e-6, "{x0} {x1}");
        assert!(((y1 - y0) - 20.0).abs() < 1e-6, "{y0} {y1}");
        let rounded = library
            .items
            .iter()
            .find(|i| i.id == "rounded-rectangle")
            .unwrap();
        assert_eq!(rounded.name, "Rounded rectangle");
    }

    #[test]
    fn a_new_store_lists_only_the_built_in_set() {
        let store = ArtStore::new(temp_dir("art"));
        let catalog = store.catalog().unwrap();
        assert_eq!(catalog.libraries.len(), 1);
        assert!(catalog.libraries[0].built_in);
        assert_eq!(catalog.libraries[0].id, BUILT_IN);
        assert!(catalog.problems.is_empty());
        let item = store.item(BUILT_IN, "heart").unwrap();
        assert_eq!(item.category, "Shapes");
    }

    #[test]
    fn saving_a_selection_persists_and_lists_it() {
        let store = ArtStore::new(temp_dir("art"));
        let new = ArtTarget::New {
            name: " Logos ".into(),
        };
        let (item, library) = store.save(&new, " Badge ", "Mine", square(12.0)).unwrap();
        assert_eq!(item.name, "Badge");
        assert_eq!(library.name, "Logos");
        assert!(store.dir().join(&library.id).join("library.json").exists());

        // Another item into the same library.
        let existing = ArtTarget::Existing {
            id: library.id.clone(),
        };
        let (second, _) = store.save(&existing, "Tag", "Mine", square(5.0)).unwrap();
        assert_ne!(item.id, second.id);

        // A fresh store on the same folder (a restart) sees both.
        let again = ArtStore::new(store.dir());
        let catalog = again.catalog().unwrap();
        assert_eq!(catalog.libraries.len(), 2);
        let logos = &catalog.libraries[1];
        assert_eq!(logos.name, "Logos");
        assert!(!logos.built_in);
        assert_eq!(
            logos
                .items
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>(),
            ["Badge", "Tag"]
        );
        assert_eq!(
            again.item(&library.id, &item.id).unwrap().paths,
            square(12.0)
        );
    }

    #[test]
    fn adding_files_and_folders_copies_them_in() {
        let dir = temp_dir("art-add");
        let source = dir.join("source");
        fs::create_dir_all(source.join("Badges")).unwrap();
        fs::write(source.join("plain.svg"), SVG_10MM).unwrap();
        fs::write(source.join("Badges").join("round.svg"), SVG_10MM).unwrap();
        fs::write(source.join("Badges").join("broken.svg"), "<nope").unwrap();
        fs::write(source.join("notes.txt"), "not art").unwrap();
        let unitless_dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n0\nENDSEC\n0\nEOF\n";
        fs::write(source.join("line.dxf"), unitless_dxf).unwrap();
        let store = ArtStore::new(dir.join("art"));

        // A folder: every SVG/DXF under it, by subfolder.
        let added = store
            .add_files(
                &ArtTarget::New {
                    name: "Shop".into(),
                },
                std::slice::from_ref(&source),
            )
            .unwrap();
        assert_eq!(added.added, 3, "{:?}", added.notes);
        let items: Vec<_> = added
            .library
            .items
            .iter()
            .map(|i| (i.category.as_str(), i.name.as_str()))
            .collect();
        assert_eq!(
            items,
            [("Badges", "round"), ("source", "line"), ("source", "plain")]
        );
        assert!(
            added.notes.iter().any(|n| n.starts_with("broken.svg")),
            "{:?}",
            added.notes
        );
        assert!(
            added
                .notes
                .iter()
                .any(|n| n.contains("line.dxf: no units given")),
            "{:?}",
            added.notes
        );

        // Files: into the same library. The copies outlive the source.
        let target = ArtTarget::Existing {
            id: added.library.id.clone(),
        };
        let more = store
            .add_files(
                &target,
                &[source.join("plain.svg"), source.join("notes.txt")],
            )
            .unwrap();
        assert_eq!(more.added, 1);
        assert_eq!(more.library.items.len(), 4);
        assert!(more.notes[0].contains("not an SVG or DXF"));
        fs::remove_dir_all(&source).unwrap();
        let catalog = ArtStore::new(store.dir()).catalog().unwrap();
        assert_eq!(catalog.libraries[1].items.len(), 4);
        let plain = &catalog.libraries[1].items[2];
        let item = store.item(&added.library.id, &plain.id).unwrap();
        let (x0, _, x1, _) = bounds(&item.paths);
        assert!(((x1 - x0) - 10.0).abs() < 1e-6);

        // Nothing addable: an error, and no empty library is left behind.
        let error = store
            .add_files(
                &ArtTarget::New {
                    name: "Empty".into(),
                },
                &[dir.join("art")],
            )
            .unwrap_err();
        assert!(error.to_string().contains("no SVG or DXF"), "{error}");
        assert_eq!(store.catalog().unwrap().libraries.len(), 2);
    }

    #[test]
    fn items_and_libraries_can_be_deleted_but_not_built_ins() {
        let store = ArtStore::new(temp_dir("art"));
        let (a, library) = store
            .save(
                &ArtTarget::New {
                    name: "Mine".into(),
                },
                "A",
                "",
                square(1.0),
            )
            .unwrap();
        let target = ArtTarget::Existing {
            id: library.id.clone(),
        };
        let (b, _) = store.save(&target, "B", "", square(2.0)).unwrap();
        let catalog = store.delete_item(&library.id, &a.id).unwrap();
        assert_eq!(catalog.libraries[1].items, vec![b]);
        let catalog = store.delete_library(&library.id).unwrap();
        assert_eq!(catalog.libraries.len(), 1);

        for result in [
            store.delete_item(BUILT_IN, "heart").map(|_| ()),
            store.delete_library(BUILT_IN).map(|_| ()),
            store
                .save(
                    &ArtTarget::Existing {
                        id: BUILT_IN.into(),
                    },
                    "X",
                    "",
                    square(1.0),
                )
                .map(|_| ()),
        ] {
            assert!(result.unwrap_err().to_string().contains("built-in"));
        }
        assert!(store.item(BUILT_IN, "heart").is_ok());
    }

    #[test]
    fn bad_input_and_corrupt_files_fail_clearly() {
        let store = ArtStore::new(temp_dir("art"));
        let unnamed = store.save(&ArtTarget::New { name: " ".into() }, "A", "", square(1.0));
        assert!(unnamed.unwrap_err().to_string().contains("name"));
        let empty = store.save(&ArtTarget::New { name: "L".into() }, "A", "", Vec::new());
        assert!(empty.unwrap_err().to_string().contains("no shapes"));
        let evil = store.item("../evil", "x").unwrap_err();
        assert!(evil.to_string().contains("isn't an art library id"));
        let evil = store.item("art-1", "../x").unwrap_err();
        assert!(evil.to_string().contains("isn't an art item id"));

        fs::create_dir_all(store.dir().join("art-1")).unwrap();
        fs::write(store.dir().join("art-1").join("library.json"), "{ nope").unwrap();
        let catalog = store.catalog().unwrap();
        assert_eq!(catalog.libraries.len(), 1, "the rest still list");
        assert!(
            catalog.problems[0].contains("malformed"),
            "{:?}",
            catalog.problems
        );
        let error = store.delete_item("art-1", "x").unwrap_err().to_string();
        assert!(error.contains("malformed"), "{error}");
        let newer = r#"{"kind":"beam-forge-art-library","formatVersion":9}"#;
        assert!(
            LibraryIndex::from_json(newer)
                .unwrap_err()
                .to_string()
                .contains("newer Beam Forge")
        );
        assert_eq!(
            fs::read_to_string(store.dir().join("art-1").join("library.json")).unwrap(),
            "{ nope"
        );
    }

    #[test]
    fn the_catalogue_reads_no_item_geometry() {
        let store = ArtStore::new(temp_dir("art"));
        let (item, library) = store
            .save(&ArtTarget::New { name: "Big".into() }, "A", "", square(1.0))
            .unwrap();
        let file = store.item_path(&library.id, &item.id).unwrap();
        fs::write(&file, "not even JSON").unwrap();
        let catalog = store.catalog().unwrap();
        assert_eq!(catalog.libraries[1].items, vec![item.clone()]);
        assert!(catalog.problems.is_empty());
        assert!(store.item(&library.id, &item.id).is_err());
    }

    #[test]
    fn single_file_libraries_move_into_folders() {
        let store = ArtStore::new(temp_dir("art"));
        fs::create_dir_all(store.dir()).unwrap();
        let old = serde_json::json!({
            "kind": ART_KIND, "formatVersion": 1, "id": "art-old", "name": "Old",
            "items": [{ "id": "item-1", "name": "Box", "category": "", "paths": square(3.0) }]
        });
        fs::write(store.dir().join("art-old.json"), old.to_string()).unwrap();
        let catalog = store.catalog().unwrap();
        assert!(catalog.problems.is_empty(), "{:?}", catalog.problems);
        assert_eq!(catalog.libraries[1].name, "Old");
        assert!(!store.dir().join("art-old.json").exists());
        assert_eq!(store.item("art-old", "item-1").unwrap().paths, square(3.0));
        assert_eq!(store.catalog().unwrap(), catalog, "only once");
    }

    #[test]
    fn importing_a_lightburn_library_and_again_replaces_its_items() {
        use lightburn::tests::{SQUARE, lbart, shapes};
        let dir = temp_dir("art-lightburn");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("D&D Stuff.lbart");
        let bitmap = r#"<Shape Type="Bitmap" CutIndex="0" W="1" H="1"/>"#;
        fs::write(
            &file,
            lbart(&[
                ("Dragon", 10.0, 10.0, &shapes(false, SQUARE)),
                ("Photo", 1.0, 1.0, &shapes(false, bitmap)),
                (
                    "Shield",
                    10.0,
                    10.0,
                    &shapes(false, &format!("{SQUARE}{bitmap}")),
                ),
            ]),
        )
        .unwrap();
        let store = ArtStore::new(dir.join("art"));
        let added = store.import_lightburn(&file).unwrap();
        assert_eq!(added.library.id, "lightburn-d-d-stuff");
        assert_eq!(added.library.name, "D&D Stuff");
        assert_eq!((added.added, added.replaced), (2, 0));
        let names: Vec<_> = added
            .library
            .items
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(names, ["Dragon", "Shield"]);
        assert_eq!(
            added.notes,
            [
                "Left out 1 item with only images: Photo.",
                "Left the images out of 1 item: Shield."
            ]
        );

        // The user adds their own item, then imports the file again.
        let target = ArtTarget::Existing {
            id: added.library.id.clone(),
        };
        let (mine, _) = store.save(&target, "Mine", "", square(2.0)).unwrap();
        fs::write(
            &file,
            lbart(&[("Dragon v2", 10.0, 10.0, &shapes(false, SQUARE))]),
        )
        .unwrap();
        let again = store.import_lightburn(&file).unwrap();
        assert_eq!((again.added, again.replaced), (1, 2));
        let names: Vec<_> = again
            .library
            .items
            .iter()
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(names, ["Dragon v2", "Mine"]);
        assert!(store.item(&again.library.id, &mine.id).is_ok());
        let shield = &added.library.items[1].id;
        assert!(
            store.item(&again.library.id, shield).is_err(),
            "the dropped item is gone"
        );
        assert_eq!(
            store.catalog().unwrap().libraries.len(),
            2,
            "not duplicated"
        );

        // A file with nothing cuttable brings in nothing; others still import.
        let photos = dir.join("BMP Misc.lbart");
        fs::write(
            &photos,
            lbart(&[("Photo", 1.0, 1.0, &shapes(false, bitmap))]),
        )
        .unwrap();
        let junk = dir.join("junk.lbart");
        fs::write(&junk, b"nope").unwrap();
        let result = store.import_lightburn_files(&[photos, junk, file]);
        assert_eq!(result.libraries.len(), 1);
        assert_eq!(
            result.failed,
            [
                concat!(
                    "BMP Misc.lbart: Nothing in it can be cut as vectors. ",
                    "Left out 1 item with only images: Photo."
                ),
                "junk.lbart: This isn't a LightBurn art library: the file is too short.",
            ]
        );
        assert_eq!(store.catalog().unwrap().libraries.len(), 2);
    }

    #[test]
    fn lightburn_library_ids_are_stable_and_valid() {
        assert_eq!(lightburn_library_id("States (1)"), "lightburn-states-1");
        assert_eq!(lightburn_library_id("★"), "lightburn-library");
        let long = lightburn_library_id(&"a-".repeat(60));
        assert!(
            valid_id(&long) && long.len() <= 64 && !long.ends_with('-'),
            "{long}"
        );
    }
}
