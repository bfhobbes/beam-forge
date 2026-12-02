//! Reads LightBurn art libraries (`.lbart`) into art items.
//!
//! The file is big-endian: a `u32` offset of the index table and a `u32`
//! item count, then each item's PNG thumbnail and shape block, then the
//! index. Each index record is 136 bytes: the name (UTF-16BE, NUL-padded,
//! 104 bytes), the thumbnail's offset and length, the shape block's offset
//! and length (`u32`s), and the item's width and height in mm (`f64`s).
//!
//! A shape block is Qt `qCompress` data (a `u32` uncompressed length, then
//! zlib) holding `<LightBurnShapes>` XML: `Path`, `Group`, `Rect`,
//! `Ellipse`, `Text` and `Bitmap` shapes, each with an `XForm`. Coordinates
//! are mm with Y up, except that `MirrorY="True"` (or `MirrorX`) on the root
//! means the item was stored flipped in that axis.
//!
//! Bitmaps, and text LightBurn didn't keep an outline for, can't be cut as
//! vectors: they are left out and reported.

use std::collections::BTreeMap;
use std::fmt;
use std::io::Read;

use flate2::read::ZlibDecoder;
use roxmltree::{Document, Node};

use crate::import::{ImportedPath, ImportedPoint, ImportedSegment, ImportedSubpath};

/// Bytes per index record.
const RECORD: usize = 136;
/// Bytes of name at the start of a record.
const NAME: usize = 104;
/// A shape block bigger than this is not a real art item.
const MAX_SHAPES: usize = 256 * 1024 * 1024;

/// The colour for each LightBurn layer (`CutIndex`). 00 is black; 01–29
/// follow Beam Forge's layer palette, whose first 16 entries are the
/// common laser-software colours LightBurn uses too. 30 and 31 are
/// LightBurn's T1 and T2 tool layers.
const PALETTE: [&str; 30] = [
    "#000000", "#0000ff", "#ff0000", "#00e000", "#d0d000", "#ff8000", "#00e0e0", "#ff00ff",
    "#b4b4b4", "#0000a0", "#a00000", "#00a000", "#a0a000", "#c08000", "#00a0ff", "#a000a0",
    "#808080", "#8000ff", "#ff0080", "#80ff00", "#00ff80", "#ff80c0", "#80c0ff", "#c0a080",
    "#804000", "#408080", "#800040", "#ffc000", "#6060c0", "#c06060",
];
const TOOL_LAYER: &str = "#606060";

fn color(cut_index: Option<&str>) -> &'static str {
    match cut_index.and_then(|index| index.parse::<usize>().ok()) {
        Some(index) if index < PALETTE.len() => PALETTE[index],
        Some(_) => TOOL_LAYER,
        None => PALETTE[0],
    }
}

/// Why part of an item was left out.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skip {
    Image,
    TextWithoutOutline,
    /// A shape this reader doesn't know, by its `Type`.
    Other(String),
    /// The item's shapes couldn't be read at all.
    Broken(String),
}

impl fmt::Display for Skip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Skip::Image => f.write_str("images"),
            Skip::TextWithoutOutline => f.write_str("text saved without an outline"),
            Skip::Other(kind) => write!(f, "{kind} shapes"),
            Skip::Broken(reason) => write!(f, "unreadable shapes ({reason})"),
        }
    }
}

/// One item from the library.
#[derive(Debug, Clone, PartialEq)]
pub struct LbartItem {
    pub name: String,
    /// The size LightBurn recorded, mm: the item's exact bounds.
    pub width: f64,
    pub height: f64,
    /// Bottom to top, mm, Y up.
    pub paths: Vec<ImportedPath>,
    /// What was left out, once per kind.
    pub skipped: Vec<Skip>,
}

/// Whether the bytes look like a LightBurn art library.
pub fn looks_like(data: &[u8]) -> bool {
    header(data).is_ok()
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
}

fn f64_at(data: &[u8], at: usize) -> Option<f64> {
    let bytes = data.get(at..at.checked_add(8)?)?;
    Some(f64::from_be_bytes(bytes.try_into().ok()?))
}

/// The index offset and item count, checked against the file's length.
fn header(data: &[u8]) -> Result<(usize, usize), String> {
    let (Some(index), Some(count)) = (u32_at(data, 0), u32_at(data, 4)) else {
        return Err("the file is too short".into());
    };
    let fits = count
        .checked_mul(RECORD)
        .and_then(|size| index.checked_add(size))
        .is_some_and(|end| end == data.len());
    if index < 8 || !fits {
        return Err("its index doesn't fit the file".into());
    }
    Ok((index, count))
}

/// Reads every item. Fails only if the file isn't an art library at all;
/// an item whose shapes can't be read comes back with no paths and a
/// [`Skip::Broken`].
pub fn read_lbart(data: &[u8]) -> Result<Vec<LbartItem>, String> {
    let (index, count) = header(data)?;
    Ok((0..count)
        .map(|n| read_item(data, &data[index + n * RECORD..index + (n + 1) * RECORD]))
        .collect())
}

fn read_item(data: &[u8], record: &[u8]) -> LbartItem {
    let units: Vec<u16> = record[..NAME]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_be_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    let name = String::from_utf16_lossy(&units).trim().to_string();
    let block = (|| {
        let offset = u32_at(record, NAME + 8)?;
        let length = u32_at(record, NAME + 12)?;
        data.get(offset..offset.checked_add(length)?)
    })();
    let mut item = LbartItem {
        name,
        width: f64_at(record, NAME + 16).unwrap_or(0.0),
        height: f64_at(record, NAME + 24).unwrap_or(0.0),
        paths: Vec::new(),
        skipped: Vec::new(),
    };
    let result = block
        .ok_or_else(|| "its data is outside the file".to_string())
        .and_then(uncompress)
        .and_then(|xml| convert(&xml, &mut item.paths, &mut item.skipped));
    if let Err(reason) = result {
        item.paths.clear();
        item.skipped = vec![Skip::Broken(reason)];
    }
    item
}

/// Qt's `qUncompress`: a `u32` length, then a zlib stream.
fn uncompress(block: &[u8]) -> Result<String, String> {
    let length = u32_at(block, 0).ok_or("the shape data is empty")?;
    if length > MAX_SHAPES {
        return Err("the shape data is implausibly large".into());
    }
    let mut text = String::with_capacity(length);
    ZlibDecoder::new(&block[4..])
        .take(MAX_SHAPES as u64)
        .read_to_string(&mut text)
        .map_err(|e| format!("the shape data doesn't decompress: {e}"))?;
    Ok(text)
}

/// A 2×3 affine transform `[a b c d e f]`: x' = a·x + c·y + e, y' = b·x + d·y + f.
type Xform = [f64; 6];

const IDENTITY: Xform = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `outer` applied after `inner`.
fn then(outer: &Xform, inner: &Xform) -> Xform {
    let [a, b, c, d, e, f] = *outer;
    let [ia, ib, ic, id, ie, if_] = *inner;
    [
        a * ia + c * ib,
        b * ia + d * ib,
        a * ic + c * id,
        b * ic + d * id,
        a * ie + c * if_ + e,
        b * ie + d * if_ + f,
    ]
}

/// `t` applied to a point, rounded to a nanometre: transforms leave float
/// noise (`1.988507000000002`) that only bloats the stored item.
fn apply(t: &Xform, (x, y): (f64, f64)) -> ImportedPoint {
    let round = |v: f64| (v * 1e6).round() / 1e6;
    ImportedPoint {
        x: round(t[0] * x + t[2] * y + t[4]),
        y: round(t[1] * x + t[3] * y + t[5]),
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|c| c.has_tag_name(name))
}

/// A shape's own transform; none means identity.
fn xform(node: Node) -> Result<Xform, String> {
    let Some(text) = child(node, "XForm").and_then(|x| x.text()) else {
        return Ok(IDENTITY);
    };
    let numbers: Vec<f64> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| format!("a transform isn't numbers: {text}"))?;
    numbers
        .try_into()
        .map_err(|_| format!("a transform isn't six numbers: {text}"))
}

fn attr(node: Node, name: &str) -> Result<f64, String> {
    node.attribute(name)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| {
            format!(
                "a {} has no {name}",
                node.attribute("Type").unwrap_or("shape")
            )
        })
}

fn convert(
    xml: &str,
    paths: &mut Vec<ImportedPath>,
    skipped: &mut Vec<Skip>,
) -> Result<(), String> {
    let doc = Document::parse(xml).map_err(|e| format!("the shapes aren't valid XML: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("LightBurnShapes") {
        return Err("the shapes aren't LightBurn shapes".into());
    }
    let mirror = |name| root.attribute(name) == Some("True");
    let flip = [
        if mirror("MirrorX") { -1.0 } else { 1.0 },
        0.0,
        0.0,
        if mirror("MirrorY") { -1.0 } else { 1.0 },
        0.0,
        0.0,
    ];
    let mut out = Out { paths, skipped };
    for shape in root.children().filter(|c| c.has_tag_name("Shape")) {
        out.shape(shape, &flip)?;
    }
    Ok(())
}

struct Out<'a> {
    paths: &'a mut Vec<ImportedPath>,
    skipped: &'a mut Vec<Skip>,
}

impl Out<'_> {
    fn skip(&mut self, why: Skip) {
        if !self.skipped.contains(&why) {
            self.skipped.push(why);
        }
    }

    fn push(&mut self, node: Node, subpaths: Vec<ImportedSubpath>) {
        if !subpaths.is_empty() {
            self.paths.push(ImportedPath {
                name: String::new(),
                color: color(node.attribute("CutIndex")).to_string(),
                subpaths,
            });
        }
    }

    /// One shape under `parent`, the transform of the groups around it.
    fn shape(&mut self, node: Node, parent: &Xform) -> Result<(), String> {
        let kind = node.attribute("Type").unwrap_or_default();
        match kind {
            "Group" => {
                let t = then(parent, &xform(node)?);
                if let Some(children) = child(node, "Children") {
                    for shape in children.children().filter(|c| c.has_tag_name("Shape")) {
                        self.shape(shape, &t)?;
                    }
                }
            }
            "Path" => {
                let subpaths = path(node, &then(parent, &xform(node)?))?;
                self.push(node, subpaths);
            }
            // Text keeps its outline, when LightBurn saved one, as a path
            // with its own transform in the group's space.
            "Text" => match child(node, "BackupPath") {
                Some(backup) => {
                    let subpaths = path(backup, &then(parent, &xform(backup)?))?;
                    self.push(node, subpaths);
                }
                None => self.skip(Skip::TextWithoutOutline),
            },
            "Rect" => {
                let t = then(parent, &xform(node)?);
                let (w, h) = (attr(node, "W")? / 2.0, attr(node, "H")? / 2.0);
                let r = node
                    .attribute("Cr")
                    .and_then(|r| r.parse::<f64>().ok())
                    .unwrap_or(0.0)
                    .clamp(0.0, w.min(h));
                self.push(node, vec![rect(&t, w, h, r)]);
            }
            "Ellipse" => {
                let t = then(parent, &xform(node)?);
                let subpath = ellipse(&t, attr(node, "Rx")?, attr(node, "Ry")?);
                self.push(node, vec![subpath]);
            }
            "Bitmap" => self.skip(Skip::Image),
            other => self.skip(Skip::Other(other.to_string())),
        }
        Ok(())
    }
}

/// A `VertList` vertex: its position and optional control points (`c0`
/// leaves the vertex, `c1` arrives at it).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vertex {
    at: (f64, f64),
    c0: Option<(f64, f64)>,
    c1: Option<(f64, f64)>,
}

/// Parses `V<x> <y>c0x<x>c0y<y>c1x1…`. A control point is present when both
/// its x and y are; a bare `c0x1` marks it absent.
fn vertices(text: &str) -> Result<Vec<Vertex>, String> {
    let number = |s: &str| {
        s.trim()
            .parse::<f64>()
            .map_err(|_| format!("a vertex isn't numbers: {s}"))
    };
    let mut out = Vec::new();
    for chunk in text.split('V').map(str::trim).filter(|c| !c.is_empty()) {
        let mut parts = chunk.split('c');
        let mut xy = parts.next().unwrap_or_default().split_whitespace();
        let (Some(x), Some(y), None) = (xy.next(), xy.next(), xy.next()) else {
            return Err(format!("a vertex isn't two numbers: {chunk}"));
        };
        let mut controls = [[None; 2]; 2];
        for part in parts {
            let mut chars = part.chars();
            let (Some(which), Some(axis)) = (chars.next(), chars.next()) else {
                return Err(format!("a control point is malformed: c{part}"));
            };
            let which = match which {
                '0' => 0,
                '1' => 1,
                _ => return Err(format!("a control point is malformed: c{part}")),
            };
            let axis = match axis {
                'x' => 0,
                'y' => 1,
                _ => return Err(format!("a control point is malformed: c{part}")),
            };
            controls[which][axis] = Some(number(chars.as_str())?);
        }
        let point = |[x, y]: [Option<f64>; 2]| x.zip(y);
        out.push(Vertex {
            at: (number(x)?, number(y)?),
            c0: point(controls[0]),
            c1: point(controls[1]),
        });
    }
    Ok(out)
}

/// One `PrimList` entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prim {
    Line(usize, usize),
    Bezier(usize, usize),
}

/// Parses `L0 1B1 2…`, or `LineClosed` / `LineOpen` (every vertex in order).
fn prims(text: &str, vertices: usize) -> Result<Vec<Prim>, String> {
    let text = text.trim();
    if text == "LineClosed" || text == "LineOpen" {
        let mut out: Vec<Prim> = (1..vertices).map(|j| Prim::Line(j - 1, j)).collect();
        if text == "LineClosed" && vertices > 1 {
            out.push(Prim::Line(vertices - 1, 0));
        }
        return Ok(out);
    }
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(kind) = rest.chars().next() {
        let body = &rest[1..];
        let end = body.find(['L', 'B']).unwrap_or(body.len());
        let mut indices = body[..end].split_whitespace().map(str::parse::<usize>);
        let (Some(Ok(i)), Some(Ok(j)), None) = (indices.next(), indices.next(), indices.next())
        else {
            return Err(format!(
                "a path primitive is malformed: {}",
                &rest[..end + 1]
            ));
        };
        if i >= vertices || j >= vertices {
            return Err("a path primitive points past its vertices".into());
        }
        out.push(match kind {
            'L' => Prim::Line(i, j),
            'B' => Prim::Bezier(i, j),
            _ => return Err(format!("unknown path primitive {kind}")),
        });
        rest = &body[end..];
    }
    Ok(out)
}

/// A `Path` shape (or a text's backup path) as subpaths. Consecutive
/// primitives that join up form one subpath, closed when it returns to the
/// vertex it started at.
fn path(node: Node, t: &Xform) -> Result<Vec<ImportedSubpath>, String> {
    let text = |name| child(node, name).and_then(|n| n.text()).unwrap_or_default();
    let vertices = vertices(text("VertList"))?;
    let prims = prims(text("PrimList"), vertices.len())?;
    let at = |i: usize| apply(t, vertices[i].at);
    let mut out = Vec::new();
    let mut current: Option<(usize, usize, ImportedSubpath)> = None; // (first, last, subpath)
    for prim in prims {
        let (Prim::Line(i, j) | Prim::Bezier(i, j)) = prim;
        let continues = current.as_ref().is_some_and(|(_, last, _)| *last == i);
        if !continues {
            out.extend(current.take().map(|(_, _, subpath)| subpath));
            current = Some((
                i,
                i,
                ImportedSubpath {
                    start: at(i),
                    segments: Vec::new(),
                    closed: false,
                },
            ));
        }
        let (first, last, subpath) = current.as_mut().expect("started above");
        let closes = j == *first;
        match prim {
            // A closed subpath's closing line is implied.
            Prim::Line(..) if closes => {}
            Prim::Line(..) => subpath.segments.push(ImportedSegment::Line { to: at(j) }),
            Prim::Bezier(..) => {
                let (from, to) = (vertices[i], vertices[j]);
                subpath.segments.push(ImportedSegment::Cubic {
                    control1: apply(t, from.c0.unwrap_or(from.at)),
                    control2: apply(t, to.c1.unwrap_or(to.at)),
                    to: at(j),
                });
            }
        }
        *last = j;
        if closes {
            subpath.closed = true;
            out.extend(current.take().map(|(_, _, subpath)| subpath));
        }
    }
    out.extend(current.map(|(_, _, subpath)| subpath));
    out.retain(|subpath| !subpath.segments.is_empty());
    Ok(out)
}

/// Bézier handle length for a quarter circle of radius 1.
const KAPPA: f64 = 0.552_284_749_830_793_6;

/// A rectangle centred on the origin, half-size `w` × `h`, corners rounded
/// by `r`.
fn rect(t: &Xform, w: f64, h: f64, r: f64) -> ImportedSubpath {
    let p = |x: f64, y: f64| apply(t, (x, y));
    let line = |x, y| ImportedSegment::Line { to: p(x, y) };
    if r <= 0.0 {
        return ImportedSubpath {
            start: p(-w, -h),
            segments: vec![line(w, -h), line(w, h), line(-w, h)],
            closed: true,
        };
    }
    let k = r * KAPPA;
    let arc = |c1: (f64, f64), c2: (f64, f64), to: (f64, f64)| ImportedSegment::Cubic {
        control1: p(c1.0, c1.1),
        control2: p(c2.0, c2.1),
        to: p(to.0, to.1),
    };
    ImportedSubpath {
        start: p(-w + r, -h),
        segments: vec![
            line(w - r, -h),
            arc((w - r + k, -h), (w, -h + r - k), (w, -h + r)),
            line(w, h - r),
            arc((w, h - r + k), (w - r + k, h), (w - r, h)),
            line(-w + r, h),
            arc((-w + r - k, h), (-w, h - r + k), (-w, h - r)),
            line(-w, -h + r),
            arc((-w, -h + r - k), (-w + r - k, -h), (-w + r, -h)),
        ],
        closed: true,
    }
}

/// An ellipse centred on the origin.
fn ellipse(t: &Xform, rx: f64, ry: f64) -> ImportedSubpath {
    let p = |x: f64, y: f64| apply(t, (x, y));
    let (kx, ky) = (rx * KAPPA, ry * KAPPA);
    let arc = |c1: (f64, f64), c2: (f64, f64), to: (f64, f64)| ImportedSegment::Cubic {
        control1: p(c1.0, c1.1),
        control2: p(c2.0, c2.1),
        to: p(to.0, to.1),
    };
    ImportedSubpath {
        start: p(rx, 0.0),
        segments: vec![
            arc((rx, ky), (kx, ry), (0.0, ry)),
            arc((-kx, ry), (-rx, ky), (-rx, 0.0)),
            arc((-rx, -ky), (-kx, -ry), (0.0, -ry)),
            arc((kx, -ry), (rx, -ky), (rx, 0.0)),
        ],
        closed: true,
    }
}

const NO_SHAPES: &str = "no shapes";

/// What was left out of a library, one line per reason, worded for the user:
/// items with nothing left to place, then items that lost only some shapes.
pub fn notes(items: &[LbartItem]) -> Vec<String> {
    let mut dropped: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut trimmed: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for item in items {
        if !item.paths.is_empty() && item.skipped.is_empty() {
            continue; // converted in full
        }
        let target = if item.paths.is_empty() {
            &mut dropped
        } else {
            &mut trimmed
        };
        let reasons = if item.skipped.is_empty() {
            vec![NO_SHAPES.to_string()]
        } else {
            item.skipped.iter().map(Skip::to_string).collect()
        };
        for reason in reasons {
            target.entry(reason).or_default().push(&item.name);
        }
    }
    let list = |names: &[&str]| {
        const SHOWN: usize = 5;
        let shown = names[..names.len().min(SHOWN)].join(", ");
        match names.len().saturating_sub(SHOWN) {
            0 => shown,
            more => format!("{shown} and {more} more"),
        }
    };
    let plural = |n: usize| if n == 1 { "item" } else { "items" };
    let mut out = Vec::new();
    for (reason, names) in &dropped {
        let what = if reason == NO_SHAPES {
            reason.clone()
        } else {
            format!("only {reason}")
        };
        out.push(format!(
            "Left out {} {} with {what}: {}.",
            names.len(),
            plural(names.len()),
            list(names)
        ));
    }
    for (reason, names) in &trimmed {
        out.push(format!(
            "Left the {reason} out of {} {}: {}.",
            names.len(),
            plural(names.len()),
            list(names)
        ));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::*;

    /// Builds a `.lbart` from (name, width, height, shapes XML) items, with
    /// a stand-in thumbnail. Small and redistributable: no real library.
    pub(crate) fn lbart(items: &[(&str, f64, f64, &str)]) -> Vec<u8> {
        let mut body = Vec::new();
        let mut records = Vec::new();
        for (name, width, height, xml) in items {
            let png_at = 8 + body.len();
            let png = b"\x89PNG\r\n\x1a\nstand-in";
            body.extend_from_slice(png);
            let block_at = 8 + body.len();
            let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
            zlib.write_all(xml.as_bytes()).unwrap();
            let compressed = zlib.finish().unwrap();
            body.extend_from_slice(&(xml.len() as u32).to_be_bytes());
            body.extend_from_slice(&compressed);
            let mut record = Vec::new();
            for unit in name.encode_utf16() {
                record.extend_from_slice(&unit.to_be_bytes());
            }
            record.resize(NAME, 0);
            for value in [png_at, png.len(), block_at, 4 + compressed.len()] {
                record.extend_from_slice(&(value as u32).to_be_bytes());
            }
            record.extend_from_slice(&width.to_be_bytes());
            record.extend_from_slice(&height.to_be_bytes());
            records.push(record);
        }
        let mut file = Vec::new();
        file.extend_from_slice(&((8 + body.len()) as u32).to_be_bytes());
        file.extend_from_slice(&(items.len() as u32).to_be_bytes());
        file.extend_from_slice(&body);
        for record in records {
            file.extend_from_slice(&record);
        }
        file
    }

    pub(crate) fn shapes(mirror_y: bool, body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<LightBurnShapes FormatVersion="1" MirrorX="False" MirrorY="{}">{body}</LightBurnShapes>"#,
            if mirror_y { "True" } else { "False" }
        )
    }

    /// A closed 10 × 10 mm square from (0, 0), as LightBurn writes one.
    pub(crate) const SQUARE: &str = r#"<Shape Type="Path" CutIndex="1"><XForm>1 0 0 1 0 0</XForm>
        <VertList>V0 0c0x1c1x1V10 0c0x1c1x1V10 10c0x1c1x1V0 10c0x1c1x1</VertList>
        <PrimList>LineClosed</PrimList></Shape>"#;

    fn pt(x: f64, y: f64) -> ImportedPoint {
        ImportedPoint { x, y }
    }

    fn close(a: ImportedPoint, b: ImportedPoint) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn reads_names_sizes_and_a_square() {
        let file = lbart(&[
            ("Square", 10.0, 10.0, &shapes(false, SQUARE)),
            ("Zoë ★", 1.0, 2.0, &shapes(false, SQUARE)),
        ]);
        assert!(looks_like(&file));
        let items = read_lbart(&file).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Square");
        assert_eq!(items[1].name, "Zoë ★");
        assert_eq!((items[1].width, items[1].height), (1.0, 2.0));
        let square = &items[0].paths[0];
        assert_eq!(square.color, "#0000ff");
        let subpath = &square.subpaths[0];
        assert!(subpath.closed);
        assert_eq!(subpath.start, pt(0.0, 0.0));
        let ends: Vec<_> = subpath.segments.iter().map(ImportedSegment::to).collect();
        assert_eq!(ends, [pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]);
        assert!(items[0].skipped.is_empty());
    }

    #[test]
    fn beziers_use_the_outgoing_and_incoming_control_points() {
        // A quarter-round from (10, 0) to (0, 10), then a line back: the
        // first vertex's c0 leaves it and the second's c1 arrives.
        let xml = shapes(
            false,
            r#"<Shape Type="Path" CutIndex="2"><XForm>2 0 0 2 100 0</XForm>
            <VertList>V10 0c0x10c0y5.5c1x1V0 10c0x1c1x5.5c1y10V0 0c0x1c1x1</VertList>
            <PrimList>B0 1L1 2L2 0</PrimList></Shape>"#,
        );
        let items = read_lbart(&lbart(&[("Arc", 0.0, 0.0, &xml)])).unwrap();
        let path = &items[0].paths[0];
        assert_eq!(path.color, "#ff0000");
        let subpath = &path.subpaths[0];
        assert_eq!(subpath.start, pt(120.0, 0.0));
        assert_eq!(
            subpath.segments,
            [
                ImportedSegment::Cubic {
                    control1: pt(120.0, 11.0),
                    control2: pt(111.0, 20.0),
                    to: pt(100.0, 20.0),
                },
                ImportedSegment::Line { to: pt(100.0, 0.0) },
            ],
            "the closing line back to the start is implied"
        );
        assert!(subpath.closed);
    }

    #[test]
    fn separate_runs_of_primitives_are_separate_subpaths() {
        let xml = shapes(
            false,
            r#"<Shape Type="Path" CutIndex="0">
            <VertList>V0 0c0x1c1x1V1 0c0x1c1x1V5 5c0x1c1x1V6 5c0x1c1x1V6 6c0x1c1x1</VertList>
            <PrimList>L0 1L2 3L3 4L4 2</PrimList></Shape>"#,
        );
        let items = read_lbart(&lbart(&[("Two", 0.0, 0.0, &xml)])).unwrap();
        let subpaths = &items[0].paths[0].subpaths;
        assert_eq!(subpaths.len(), 2);
        assert!(!subpaths[0].closed && subpaths[1].closed);
        assert_eq!(subpaths[1].start, pt(5.0, 5.0));
        assert_eq!(items[0].paths[0].color, "#000000");
    }

    #[test]
    fn groups_rects_ellipses_and_text_outlines_are_placed_by_their_transforms() {
        let xml = shapes(
            false,
            r#"<Shape Type="Group" CutIndex="0"><XForm>1 0 0 1 100 50</XForm><Children>
                <Shape Type="Rect" CutIndex="3" W="20" H="10" Cr="0"><XForm>1 0 0 1 10 0</XForm></Shape>
                <Shape Type="Rect" CutIndex="3" W="20" H="10" Cr="2"><XForm>1 0 0 1 0 0</XForm></Shape>
                <Shape Type="Ellipse" CutIndex="4" Rx="5" Ry="3"><XForm>1 0 0 1 0 0</XForm></Shape>
                <Shape Type="Text" CutIndex="5" Str="Hi" H="5">
                    <XForm>1 0 0 1 999 999</XForm>
                    <BackupPath Type="Path" CutIndex="5"><XForm>1 0 0 1 1 1</XForm>
                        <VertList>V0 0c0x1c1x1V1 0c0x1c1x1</VertList><PrimList>L0 1</PrimList>
                    </BackupPath>
                </Shape>
                <Shape Type="Text" CutIndex="5" Str="Gone" H="5"><XForm>1 0 0 1 0 0</XForm></Shape>
                <Shape Type="Bitmap" CutIndex="6" W="5" H="5" Data=""><XForm>1 0 0 1 0 0</XForm></Shape>
            </Children></Shape>"#,
        );
        let items = read_lbart(&lbart(&[("Mixed", 0.0, 0.0, &xml)])).unwrap();
        let item = &items[0];
        assert_eq!(item.paths.len(), 4);
        // The plain rect: centred on its transform inside the group.
        let rect = &item.paths[0].subpaths[0];
        assert_eq!(rect.start, pt(100.0, 45.0));
        assert_eq!(rect.segments[1].to(), pt(120.0, 55.0));
        assert_eq!(item.paths[0].color, "#00e000");
        // The rounded rect starts after its corner radius and has 4 arcs.
        let rounded = &item.paths[1].subpaths[0];
        assert!(close(rounded.start, pt(92.0, 45.0)));
        assert_eq!(rounded.segments.len(), 8);
        // The ellipse runs through its extremes.
        let ellipse = &item.paths[2].subpaths[0];
        assert!(close(ellipse.start, pt(105.0, 50.0)));
        assert!(close(ellipse.segments[0].to(), pt(100.0, 53.0)));
        // Text: its backup path's transform, not the text's own.
        let text = &item.paths[3].subpaths[0];
        assert_eq!(text.start, pt(101.0, 51.0));
        assert_eq!(
            item.skipped,
            [Skip::TextWithoutOutline, Skip::Image],
            "left out once each"
        );
    }

    #[test]
    fn mirror_y_flips_the_item() {
        let items = read_lbart(&lbart(&[("Flipped", 10.0, 10.0, &shapes(true, SQUARE))])).unwrap();
        let ends: Vec<_> = items[0].paths[0].subpaths[0]
            .segments
            .iter()
            .map(ImportedSegment::to)
            .collect();
        assert_eq!(ends, [pt(10.0, 0.0), pt(10.0, -10.0), pt(0.0, -10.0)]);
    }

    #[test]
    fn broken_items_are_reported_and_other_files_refused() {
        let file = lbart(&[
            ("Fine", 0.0, 0.0, &shapes(false, SQUARE)),
            ("Bad XML", 0.0, 0.0, "<nope"),
            (
                "Bad path",
                0.0,
                0.0,
                &shapes(
                    false,
                    r#"<Shape Type="Path"><VertList>V0 0</VertList><PrimList>L0 9</PrimList></Shape>"#,
                ),
            ),
        ]);
        let items = read_lbart(&file).unwrap();
        assert!(!items[0].paths.is_empty());
        for item in &items[1..] {
            assert!(item.paths.is_empty());
            assert!(matches!(item.skipped[..], [Skip::Broken(_)]), "{item:?}");
        }
        assert!(read_lbart(b"").is_err());
        assert!(read_lbart(b"<svg/>").is_err());
        let mut truncated = file.clone();
        truncated.pop();
        assert!(read_lbart(&truncated).unwrap_err().contains("index"));
    }

    #[test]
    fn notes_group_what_was_left_out() {
        let item = |name: &str, paths: bool, skipped: Vec<Skip>| LbartItem {
            name: name.into(),
            width: 0.0,
            height: 0.0,
            paths: if paths {
                vec![ImportedPath {
                    name: String::new(),
                    color: "#000000".into(),
                    subpaths: Vec::new(),
                }]
            } else {
                Vec::new()
            },
            skipped,
        };
        let items: Vec<_> = (1..=7)
            .map(|n| item(&format!("Photo {n}"), false, vec![Skip::Image]))
            .chain([
                item("Card", true, vec![Skip::TextWithoutOutline]),
                item("Badge", true, vec![Skip::Image]),
                item("Empty", false, Vec::new()),
            ])
            .collect();
        assert_eq!(
            notes(&items),
            [
                "Left out 7 items with only images: Photo 1, Photo 2, Photo 3, Photo 4, Photo 5 and 2 more.",
                "Left out 1 item with no shapes: Empty.",
                "Left the images out of 1 item: Badge.",
                "Left the text saved without an outline out of 1 item: Card.",
            ]
        );
    }

    /// Exact bounds of some paths: Bézier extremes, not control points.
    fn exact_bounds(paths: &[ImportedPath]) -> Option<(f64, f64, f64, f64)> {
        let mut b: Option<(f64, f64, f64, f64)> = None;
        let mut add = |p: ImportedPoint| {
            let (x0, y0, x1, y1) = b.unwrap_or((p.x, p.y, p.x, p.y));
            b = Some((x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y)));
        };
        // Where a cubic's derivative is zero along one axis, in (0, 1).
        let extremes = |p0: f64, p1: f64, p2: f64, p3: f64| {
            let a = -p0 + 3.0 * p1 - 3.0 * p2 + p3;
            let b = 2.0 * (p0 - 2.0 * p1 + p2);
            let c = p1 - p0;
            let mut ts = Vec::new();
            if a.abs() < 1e-12 {
                if b.abs() > 1e-12 {
                    ts.push(-c / b);
                }
            } else {
                let d = b * b - 4.0 * a * c;
                if d >= 0.0 {
                    ts.push((-b + d.sqrt()) / (2.0 * a));
                    ts.push((-b - d.sqrt()) / (2.0 * a));
                }
            }
            ts.into_iter()
                .filter(|t| *t > 0.0 && *t < 1.0)
                .collect::<Vec<_>>()
        };
        for subpath in paths.iter().flat_map(|path| &path.subpaths) {
            let mut from = subpath.start;
            add(from);
            for segment in &subpath.segments {
                if let ImportedSegment::Cubic {
                    control1: c1,
                    control2: c2,
                    to,
                } = *segment
                {
                    let at = |t: f64| {
                        let u = 1.0 - t;
                        let f = |a: f64, b: f64, c: f64, d: f64| {
                            u * u * u * a
                                + 3.0 * u * u * t * b
                                + 3.0 * u * t * t * c
                                + t * t * t * d
                        };
                        pt(f(from.x, c1.x, c2.x, to.x), f(from.y, c1.y, c2.y, to.y))
                    };
                    for t in extremes(from.x, c1.x, c2.x, to.x)
                        .into_iter()
                        .chain(extremes(from.y, c1.y, c2.y, to.y))
                    {
                        add(at(t));
                    }
                }
                from = segment.to();
                add(from);
            }
        }
        b
    }

    /// Every fully converted item in Andrew's libraries is the size
    /// LightBurn recorded for it. Not committed: run with
    /// `BF_LBART_DIR=<folder of .lbart files> cargo test -p bf-core -- --ignored lbart`.
    #[test]
    #[ignore = "needs BF_LBART_DIR"]
    fn real_lbart_items_match_lightburns_sizes() {
        let dir = std::env::var("BF_LBART_DIR").expect("set BF_LBART_DIR");
        let (mut checked, mut partial, mut failures) = (0, 0, Vec::new());
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "lbart") {
                continue;
            }
            let items = read_lbart(&std::fs::read(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            for item in items {
                if item.paths.is_empty() || !item.skipped.is_empty() {
                    partial += 1;
                    continue;
                }
                let (x0, y0, x1, y1) = exact_bounds(&item.paths).unwrap();
                let (dw, dh) = ((x1 - x0 - item.width).abs(), (y1 - y0 - item.height).abs());
                checked += 1;
                if dw > 0.05 || dh > 0.05 {
                    failures.push(format!(
                        "{} / {}: {:.3} × {:.3}, LightBurn {:.3} × {:.3}",
                        path.file_name().unwrap().to_string_lossy(),
                        item.name,
                        x1 - x0,
                        y1 - y0,
                        item.width,
                        item.height
                    ));
                }
            }
        }
        println!("checked {checked}, skipped {partial} with left-out shapes");
        assert!(checked > 0);
        assert!(
            failures.is_empty(),
            "{} off:
{}",
            failures.len(),
            failures.join(
                "
"
            )
        );
    }
}
