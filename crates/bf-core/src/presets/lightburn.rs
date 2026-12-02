//! Reads LightBurn material libraries (`.clb`) into presets.
//!
//! A `.clb` is XML: `<LightBurnLibrary DisplayName>` holds `<Material name>`s,
//! each with `<Entry Thickness Desc>`s holding one `<CutSetting type>` of
//! `<field Value="..."/>` children. LightBurn writes only the fields that
//! differ from its defaults, so missing ones take LightBurn's defaults here.
//! Speeds are stored in mm/s whatever units LightBurn displays.
//!
//! Mapping:
//! - `Scan` and `Offset Fill` become engrave-fill presets.
//! - `Cut` becomes a cut, or a score when the entry describes engraving,
//!   scoring or marking (LightBurn libraries often engrave with line layers).
//! - A fill's `SubLayer`s (LightBurn's "fill and outline") become presets of
//!   their own; a line sub-layer under a fill is a score.
//! - `Image` settings have no Beam Forge equivalent yet and are skipped.
//!
//! Ids are made from the material, thickness and description, so importing
//! the same file again replaces its presets instead of duplicating them.

use roxmltree::{Document, Node};

use super::{MaterialPreset, Operation, PresetError, PresetLibrary, PresetSettings};

/// LightBurn's scan interval when the setting leaves it out, mm.
const DEFAULT_INTERVAL: f64 = 0.1;

/// The presets a LightBurn library converts to, and the entries it couldn't
/// convert, each with the reason.
#[derive(Debug, Clone, PartialEq)]
pub struct Converted {
    pub library: PresetLibrary,
    pub skipped: Vec<String>,
}

/// True if `text` looks like a LightBurn library rather than JSON.
pub fn looks_like(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with('<')
}

/// Converts a `.clb` file's text.
pub fn from_clb(text: &str) -> Result<Converted, PresetError> {
    let text = text.trim_start_matches('\u{feff}');
    let document = Document::parse(text).map_err(|error| {
        PresetError(format!(
            "This isn't a LightBurn material library: the XML is malformed ({error})."
        ))
    })?;
    let root = document.root_element();
    if !root.has_tag_name("LightBurnLibrary") {
        return Err(PresetError(
            "This isn't a LightBurn material library.".to_string(),
        ));
    }
    let source = root
        .attribute("DisplayName")
        .map(tidy)
        .filter(|name| !name.is_empty());
    let mut converted = Converted {
        library: PresetLibrary::new(Vec::new()),
        skipped: Vec::new(),
    };
    for material in children(root, "Material") {
        let name = tidy(material.attribute("name").unwrap_or_default());
        for entry in children(material, "Entry") {
            convert_entry(&mut converted, source.as_deref(), &name, entry);
        }
    }
    if converted.library.presets.is_empty() && converted.skipped.is_empty() {
        return Err(PresetError(
            "This LightBurn library has no materials.".to_string(),
        ));
    }
    Ok(converted)
}

/// One `<Entry>`: its setting and any sub-layers.
fn convert_entry(out: &mut Converted, source: Option<&str>, material: &str, entry: Node) {
    let thickness = entry
        .attribute("Thickness")
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0);
    let desc = tidy(entry.attribute("Desc").unwrap_or_default());
    let title = tidy(entry.attribute("NoThickTitle").unwrap_or_default());
    let label = {
        let mut label = material.to_string();
        if let Some(thickness) = thickness {
            label = format!("{label} {} mm", trim_number(thickness));
        }
        if !desc.is_empty() {
            label = format!("{label} ({desc})");
        }
        label
    };
    let Some(setting) = children(entry, "CutSetting").next() else {
        out.skipped
            .push(format!("{label}: the entry has no settings."));
        return;
    };
    let kind = setting.attribute("type").unwrap_or("Cut");
    let base_id = slug(&format!(
        "lightburn {material} {} {desc} {title}",
        thickness.map(trim_number).unwrap_or_default()
    ));

    let mut notes = Vec::new();
    if !desc.is_empty() {
        notes.push(desc.clone());
    }
    if !title.is_empty() {
        notes.push(title.clone());
    }
    let imported = match source {
        Some(source) => format!("Imported from the LightBurn library \"{source}\"."),
        None => "Imported from a LightBurn library.".to_string(),
    };

    let fill = is_fill(kind);
    let push = |out: &mut Converted, id: String, node: Node, kind: &str, part: Option<&str>| {
        let what = match part {
            Some(part) => format!("{label}, {part}"),
            None => label.clone(),
        };
        let operation = match kind {
            _ if is_fill(kind) => Operation::EngraveFill,
            "Cut" if part.is_some() && fill => Operation::Score,
            "Cut" if marks(&desc) => Operation::Score,
            "Cut" => Operation::Cut,
            other => {
                out.skipped.push(format!(
                    "{what}: LightBurn \"{other}\" settings aren't supported yet."
                ));
                return;
            }
        };
        let mut lines = notes.clone();
        if let Some(part) = part {
            lines.push(format!("The {part} of a LightBurn fill-and-outline layer."));
        }
        lines.push(imported.clone());
        let preset = MaterialPreset {
            id: unique_id(&out.library, id),
            material: material.to_string(),
            thickness,
            settings: settings(node, operation),
            starter: false,
            notes: lines.join("\n"),
        };
        match preset.validate() {
            Ok(()) => out.library.presets.push(preset),
            Err(error) => out.skipped.push(format!("{what}: {error}")),
        }
    };

    push(out, base_id.clone(), setting, kind, None);
    for (number, sub) in children(setting, "SubLayer").enumerate() {
        let sub_kind = sub.attribute("type").unwrap_or("Cut");
        let part = if fill && sub_kind == "Cut" {
            "outline".to_string()
        } else {
            format!("sub-layer {}", number + 1)
        };
        push(
            out,
            format!("{base_id}-sub{}", number + 1),
            sub,
            sub_kind,
            Some(&part),
        );
    }
}

/// The settings in a `<CutSetting>` or `<SubLayer>`.
fn settings(node: Node, operation: Operation) -> PresetSettings {
    let max_power = value(node, "maxPower").unwrap_or(20.0);
    PresetSettings {
        operation,
        // mm/s to mm/min, rounded off the float noise of values like 26.6667.
        speed: round(value(node, "speed").unwrap_or(100.0) * 60.0, 10.0),
        max_power: round(max_power, 100.0),
        min_power: round(value(node, "minPower").unwrap_or(0.0).min(max_power), 100.0),
        passes: value(node, "numPasses")
            .filter(|passes| *passes >= 1.0)
            .map_or(1, |passes| passes.round() as u32),
        line_interval: (operation == Operation::EngraveFill)
            .then(|| value(node, "interval").unwrap_or(DEFAULT_INTERVAL)),
        // LightBurn turns air assist on unless the setting says otherwise.
        air_assist: value(node, "runBlower").is_none_or(|on| on != 0.0),
    }
}

fn is_fill(kind: &str) -> bool {
    matches!(kind, "Scan" | "Offset Fill")
}

/// Whether an entry's description says it marks the surface rather than
/// cutting through.
fn marks(desc: &str) -> bool {
    let desc = desc.to_lowercase();
    ["engrav", "score", "mark", "etch"]
        .iter()
        .any(|word| desc.contains(word))
}

/// The child elements named `name`.
fn children<'a, 'input>(
    node: Node<'a, 'input>,
    name: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children()
        .filter(move |child| child.is_element() && child.has_tag_name(name))
}

/// The number in `<name Value="..."/>`, if present and numeric.
fn value(node: Node, name: &'static str) -> Option<f64> {
    children(node, name)
        .next()?
        .attribute("Value")?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn round(value: f64, per_unit: f64) -> f64 {
    (value * per_unit).round() / per_unit
}

/// `3`, `3.175`: a thickness without trailing zeros.
fn trim_number(value: f64) -> String {
    let text = format!("{:.4}", round(value, 10_000.0));
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Collapses runs of whitespace and the spaces LightBurn users put inside
/// brackets: `Cutting through ( black felt )` → `Cutting through (black felt)`.
fn tidy(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(" )", ")")
}

/// Lowercase letters and digits joined by single hyphens.
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if character == '.' && slug.ends_with(|c: char| c.is_ascii_digit()) {
            slug.push('_');
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches(['-', '_']).to_string()
}

/// `id`, or `id-2`, `id-3`... if the library already has it.
fn unique_id(library: &PresetLibrary, id: String) -> String {
    let taken = |candidate: &str| library.presets.iter().any(|preset| preset.id == candidate);
    if !taken(&id) {
        return id;
    }
    (2..)
        .map(|number| format!("{id}-{number}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shaped like a real LightBurn export, including its quirks.
    const LIBRARY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<LightBurnLibrary DisplayName="Elegoo PHECDA 20W">
    <Material name="A4 Paper">
        <Entry Thickness="0.1000" Desc="Cutting">
            <CutSetting type="Cut">
                <index Value="0"/>
                <name Value=""/>
                <LinkPath Value="A4 Paper/0.1000/Cutting"/>
                <maxPower Value="25"/>
                <maxPower2 Value="20"/>
                <speed Value="20"/>
                <fgPathAlgorithm Value="CutGantry"/>
            </CutSetting>
        </Entry>
        <Entry Thickness="-1.0000" Desc="Engraving">
            <CutSetting type="Cut">
                <minPower Value="7"/>
                <maxPower Value="30"/>
                <speed Value="26.6667"/>
            </CutSetting>
        </Entry>
    </Material>
    <Material name="Basswood Board">
        <Entry Thickness="10.0000" Desc="Cutting">
            <CutSetting type="Cut">
                <maxPower Value="100"/>
                <speed Value="2"/>
                <numPasses Value="2"/>
            </CutSetting>
        </Entry>
    </Material>
    <Material name="Felt">
        <Entry Thickness="-1.0000" Desc="Cutting through ( black felt )" NoThickTitle="Kraft/Crayola Felt">
            <CutSetting type="Cut">
                <maxPower Value="35"/>
                <speed Value="26.6667"/>
            </CutSetting>
        </Entry>
    </Material>
    <Material name="OOCHCOOCH - Baltic Ply">
        <Entry Thickness="3.1750" Desc="Cut">
            <CutSetting type="Cut">
                <maxPower Value="90"/>
                <speed Value="5"/>
                <interval Value="1"/>
            </CutSetting>
        </Entry>
        <Entry Thickness="-1.0000" Desc="Fill &amp; Outline">
            <CutSetting type="Scan">
                <minPower Value="18"/>
                <maxPower Value="75"/>
                <speed Value="133.333"/>
                <runBlower Value="0"/>
                <SubLayer type="Cut" index="1">
                    <maxPower Value="80"/>
                    <speed Value="133.333"/>
                </SubLayer>
            </CutSetting>
        </Entry>
        <Entry Thickness="-1.0000" Desc="Photo">
            <CutSetting type="Image">
                <maxPower Value="40"/>
                <speed Value="100"/>
            </CutSetting>
        </Entry>
        <Entry Thickness="2.0000" Desc="Broken">
            <CutSetting type="Cut">
                <maxPower Value="40"/>
                <speed Value="0"/>
            </CutSetting>
        </Entry>
    </Material>
</LightBurnLibrary>
"#;

    fn find<'a>(converted: &'a Converted, id: &str) -> &'a MaterialPreset {
        converted
            .library
            .presets
            .iter()
            .find(|preset| preset.id == id)
            .unwrap_or_else(|| {
                let ids: Vec<_> = converted.library.presets.iter().map(|p| &p.id).collect();
                panic!("no preset {id} in {ids:?}")
            })
    }

    #[test]
    fn converts_entries_to_presets() {
        let converted = from_clb(LIBRARY).unwrap();
        converted.library.validate().unwrap();
        assert_eq!(converted.library.presets.len(), 7);

        let paper = find(&converted, "lightburn-a4-paper-0_1-cutting");
        assert_eq!(paper.material, "A4 Paper");
        assert_eq!(paper.thickness, Some(0.1));
        assert_eq!(
            paper.settings,
            PresetSettings {
                operation: Operation::Cut,
                speed: 1200.0,
                max_power: 25.0,
                min_power: 0.0,
                passes: 1,
                line_interval: None,
                air_assist: true,
            }
        );
        assert!(!paper.starter);
        assert_eq!(
            paper.notes,
            "Cutting\nImported from the LightBurn library \"Elegoo PHECDA 20W\"."
        );

        // Line engraving is a score; mm/s noise is rounded away.
        let engrave = find(&converted, "lightburn-a4-paper-engraving");
        assert_eq!(engrave.thickness, None);
        assert_eq!(engrave.settings.operation, Operation::Score);
        assert_eq!(engrave.settings.speed, 1600.0);
        assert_eq!(engrave.settings.min_power, 7.0);

        let basswood = find(&converted, "lightburn-basswood-board-10-cutting");
        assert_eq!(basswood.settings.passes, 2);
        assert_eq!(basswood.settings.speed, 120.0);

        // Cutting without a thickness is still a cut.
        let felt = find(
            &converted,
            "lightburn-felt-cutting-through-black-felt-kraft-crayola-felt",
        );
        assert_eq!(felt.settings.operation, Operation::Cut);
        assert!(
            felt.notes
                .starts_with("Cutting through (black felt)\nKraft/Crayola Felt\n")
        );

        // A cut ignores the scan interval LightBurn keeps on every setting.
        let ply = find(&converted, "lightburn-oochcooch-baltic-ply-3_175-cut");
        assert_eq!(ply.thickness, Some(3.175));
        assert_eq!(ply.settings.line_interval, None);
    }

    #[test]
    fn fill_and_outline_becomes_two_presets() {
        let converted = from_clb(LIBRARY).unwrap();
        let fill = find(&converted, "lightburn-oochcooch-baltic-ply-fill-outline");
        assert_eq!(
            fill.settings,
            PresetSettings {
                operation: Operation::EngraveFill,
                speed: 8000.0,
                max_power: 75.0,
                min_power: 18.0,
                passes: 1,
                line_interval: Some(0.1),
                air_assist: false,
            }
        );
        let outline = find(
            &converted,
            "lightburn-oochcooch-baltic-ply-fill-outline-sub1",
        );
        assert_eq!(outline.settings.operation, Operation::Score);
        assert_eq!(outline.settings.max_power, 80.0);
        assert!(outline.settings.air_assist, "sub-layers have their own air");
        assert!(
            outline
                .notes
                .contains("outline of a LightBurn fill-and-outline")
        );
    }

    #[test]
    fn unsupported_and_invalid_entries_are_skipped_with_a_reason() {
        let converted = from_clb(LIBRARY).unwrap();
        assert_eq!(
            converted.skipped,
            [
                "OOCHCOOCH - Baltic Ply (Photo): LightBurn \"Image\" settings aren't supported yet.",
                "OOCHCOOCH - Baltic Ply 2 mm (Broken): The preset for OOCHCOOCH - Baltic Ply \
                 has a speed that isn't positive.",
            ]
        );
    }

    #[test]
    fn importing_twice_replaces_instead_of_duplicating() {
        let mut library = PresetLibrary::starters();
        let first = library.merge(from_clb(LIBRARY).unwrap().library);
        assert_eq!((first.added, first.replaced), (7, 0));
        let again = library.merge(from_clb(LIBRARY).unwrap().library);
        assert_eq!((again.added, again.replaced), (0, 7));
    }

    #[test]
    fn duplicate_entries_get_distinct_ids() {
        let text = r#"<LightBurnLibrary><Material name="Oak">
            <Entry Thickness="3" Desc="Cut"><CutSetting type="Cut"><speed Value="5"/></CutSetting></Entry>
            <Entry Thickness="3" Desc="Cut"><CutSetting type="Cut"><speed Value="4"/></CutSetting></Entry>
        </Material></LightBurnLibrary>"#;
        let converted = from_clb(text).unwrap();
        let ids: Vec<_> = converted
            .library
            .presets
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(ids, ["lightburn-oak-3-cut", "lightburn-oak-3-cut-2"]);
        assert!(
            converted.library.presets[0]
                .notes
                .ends_with("a LightBurn library.")
        );
        // LightBurn's defaults for fields it leaves out.
        assert_eq!(converted.library.presets[0].settings.max_power, 20.0);
    }

    #[test]
    fn other_files_fail_clearly() {
        for (text, expected) in [
            ("<nope", "XML is malformed"),
            ("<svg/>", "isn't a LightBurn material library"),
            ("<LightBurnLibrary/>", "no materials"),
        ] {
            let error = from_clb(text).unwrap_err().to_string();
            assert!(error.contains(expected), "{expected}: {error}");
        }
        assert!(looks_like("\u{feff}  <?xml"));
        assert!(!looks_like("{ \"kind\": 1 }"));
    }
}
