//! Designspace files: the axes, masters and instances of a family of UFOs.

use std::path::Path;

use crate::i18n::t;
use crate::model::{CustomAxis, Font, Instance, Layer, Master};
use crate::tr;

use super::xml::{self, escape, number, Element};

pub fn write(font: &Font, packages: &[String]) -> Result<String, String> {
    let space = font.design_space()?;
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<designspace format=\"4.1\">\n  <axes>\n",
    );
    for axis in &space.axes {
        out.push_str(&format!(
            "    <axis tag=\"{}\" name=\"{}\" minimum=\"{}\" maximum=\"{}\" default=\"{}\"/>\n",
            escape(axis.tag_text()),
            escape(&axis.name),
            number(axis.min),
            number(axis.max),
            number(axis.default)
        ));
    }
    let location = |position: &[f64]| -> String {
        let dimensions: String = space
            .axes
            .iter()
            .zip(position)
            .map(|(axis, value)| {
                format!(
                    "        <dimension name=\"{}\" xvalue=\"{}\"/>\n",
                    escape(&axis.name),
                    number(*value)
                )
            })
            .collect();
        format!("      <location>\n{dimensions}      </location>\n")
    };
    let family = escape(font.export_settings.family(font));
    out.push_str("  </axes>\n  <sources>\n");
    for ((master, position), package) in font.masters.iter().zip(&space.masters).zip(packages) {
        let style = escape(&master.name);
        out.push_str(&format!(
            "    <source filename=\"{}\" name=\"{family} {style}\" familyname=\"{family}\" stylename=\"{style}\">\n{}    </source>\n",
            escape(package),
            location(position)
        ));
    }
    out.push_str("  </sources>\n  <instances>\n");
    for (index, instance) in font
        .instances
        .iter()
        .enumerate()
        .filter(|(_, instance)| instance.active)
    {
        let style = escape(&instance.name);
        out.push_str(&format!(
            "    <instance name=\"{family} {style}\" familyname=\"{family}\" stylename=\"{style}\">\n{}    </instance>\n",
            location(&font.instance_location(&space, index))
        ));
    }
    out.push_str("  </instances>\n</designspace>\n");
    Ok(out)
}

struct Axis {
    name: String,
    definition: CustomAxis,
    /// Pairs of user and design coordinates.
    map: Vec<(f64, f64)>,
}

impl Axis {
    fn read(element: &Element) -> Option<Self> {
        let tag = element.attribute("tag")?.trim().to_string();
        let mut map: Vec<(f64, f64)> = element
            .all("map")
            .filter_map(|map| Some((map.number("input")?, map.number("output")?)))
            .collect();
        map.sort_by(|a, b| a.1.total_cmp(&b.1));
        // Discrete axes list their values instead of a range.
        let values: Vec<f64> = element
            .attribute("values")
            .unwrap_or_default()
            .split_whitespace()
            .filter_map(|value| value.parse().ok())
            .collect();
        let limit = |name: &str, fold: fn(f64, f64) -> f64| {
            element
                .number(name)
                .or_else(|| values.iter().copied().reduce(fold))
        };
        let min = limit("minimum", f64::min)?;
        let max = limit("maximum", f64::max)?;
        Some(Self {
            name: element.attribute("name").unwrap_or(&tag).to_string(),
            definition: CustomAxis {
                name: element.attribute("name").unwrap_or(&tag).to_string(),
                tag,
                min,
                default: element.number("default").unwrap_or(min).clamp(min, max),
                max,
            },
            map,
        })
    }

    /// Runes only knows user coordinates; sources are placed in design ones.
    fn to_user(&self, value: f64) -> f64 {
        let Some(next) = self.map.iter().position(|(_, design)| *design >= value) else {
            return self
                .map
                .last()
                .map_or(value, |(user, design)| user + value - design);
        };
        if next == 0 {
            let (user, design) = self.map[0];
            return user + value - design;
        }
        let ((user_a, design_a), (user_b, design_b)) = (self.map[next - 1], self.map[next]);
        if design_b == design_a {
            return user_a;
        }
        user_a + (value - design_a) / (design_b - design_a) * (user_b - user_a)
    }

    fn position(&self, element: &Element) -> f64 {
        let dimension = element.child("location").and_then(|location| {
            location
                .all("dimension")
                .find(|dimension| dimension.attribute("name") == Some(self.name.as_str()))
        });
        let user = dimension.and_then(|dimension| dimension.number("uservalue"));
        user.or_else(|| Some(self.to_user(dimension?.number("xvalue")?)))
            .unwrap_or(self.definition.default)
    }
}

pub fn import(path: &Path, warnings: &mut Vec<String>) -> Result<Font, String> {
    let read = |error: String| super::could_not_read(path, error);
    let text = std::fs::read_to_string(path).map_err(|error| super::could_not_read(path, error))?;
    let root = xml::parse(&text).map_err(read)?;
    let section = |name: &str, entry: &str| -> Vec<Element> {
        root.child(name)
            .map(|section| section.all(entry).cloned().collect())
            .unwrap_or_default()
    };
    let axes: Vec<Axis> = section("axes", "axis")
        .iter()
        .filter_map(Axis::read)
        .collect();
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut masters: Vec<(Font, Vec<f64>)> = Vec::new();
    for source in section("sources", "source") {
        // Sources in other layers only complete single glyphs.
        if source
            .attribute("layer")
            .is_some_and(|layer| layer != "public.default")
        {
            continue;
        }
        let Some(file) = source.attribute("filename") else {
            continue;
        };
        let mut font = super::import_package(&folder.join(file), warnings)?;
        if let Some(style) = source
            .attribute("stylename")
            .filter(|style| !style.trim().is_empty())
        {
            font.masters[0].name = style.trim().to_string();
        }
        let position = axes.iter().map(|axis| axis.position(&source)).collect();
        masters.push((font, position));
    }
    if masters.is_empty() {
        return Err(t("The designspace does not contain any masters.").to_string());
    }
    let default: Vec<f64> = axes.iter().map(|axis| axis.definition.default).collect();
    let first = masters
        .iter()
        .position(|(_, position)| *position == default)
        .unwrap_or(0);
    let (mut font, position) = masters.remove(first);
    font.axes.weight = axes.iter().any(|axis| axis.definition.tag == "wght");
    font.axes.width = axes.iter().any(|axis| axis.definition.tag == "wdth");
    font.axes.custom = axes
        .iter()
        .map(|axis| axis.definition.clone())
        .filter(|axis| !matches!(axis.tag.as_str(), "wght" | "wdth"))
        .collect();
    place(&mut font.masters[0], &axes, &position);
    for (source, position) in masters {
        if source.units_per_em != font.units_per_em {
            return Err(tr!(
                "{} has a different number of units per em than the other masters.",
                source.masters[0].name
            ));
        }
        add_master(&mut font, source, &axes, &position);
    }
    for element in section("instances", "instance") {
        let index = font.add_instance();
        let instance = &mut font.instances[index];
        instance.name = element
            .attribute("stylename")
            .or(element.attribute("name"))
            .unwrap_or("Regular")
            .to_string();
        let position: Vec<f64> = axes.iter().map(|axis| axis.position(&element)).collect();
        place_instance(instance, &axes, &position);
    }
    font.repair();
    Ok(font)
}

fn custom_values(axes: &[Axis], position: &[f64]) -> Vec<f64> {
    axes.iter()
        .zip(position)
        .filter(|(axis, _)| !matches!(axis.definition.tag.as_str(), "wght" | "wdth"))
        .map(|(_, value)| *value)
        .collect()
}

fn value(axes: &[Axis], position: &[f64], tag: &str) -> Option<f64> {
    let index = axes.iter().position(|axis| axis.definition.tag == tag)?;
    position.get(index).copied()
}

fn place(master: &mut Master, axes: &[Axis], position: &[f64]) {
    master.weight = value(axes, position, "wght").unwrap_or(master.weight);
    master.width = value(axes, position, "wdth").unwrap_or(master.width);
    master.custom_axis_values = custom_values(axes, position);
}

fn place_instance(instance: &mut Instance, axes: &[Axis], position: &[f64]) {
    instance.weight = value(axes, position, "wght").unwrap_or(400.0);
    instance.width = value(axes, position, "wdth").unwrap_or(100.0);
    instance.axes = custom_values(axes, position);
}

/// Adds the drawings of another package. Glyphs that only exist there are added
/// with an empty layer in the masters that lack them.
fn add_master(font: &mut Font, source: Font, axes: &[Axis], position: &[f64]) {
    let index = font.masters.len();
    let mut master = source.masters[0].clone();
    master.id = font.take_id();
    place(&mut master, axes, position);
    font.master_order.push(master.id);
    let names: Vec<String> = font
        .masters
        .iter()
        .map(|master| master.name.clone())
        .collect();
    font.masters.push(master.clone());
    let default_width = font.default_width();
    for rune in source.runes.iter() {
        let Some(mut layer) = rune.master_layer(0).cloned() else {
            continue;
        };
        layer.id = font.take_id();
        layer.master = index;
        layer.name = master.name.clone();
        let existing = font.runes.iter().position(|known| known.name == rune.name);
        match existing {
            Some(known) => font.runes[known].layers.push(layer),
            None => {
                let mut rune = rune.clone();
                rune.id = font.take_id();
                rune.layers = names
                    .iter()
                    .enumerate()
                    .map(|(master, name)| {
                        Layer::new_master(font.take_id(), name.as_str(), master, default_width)
                    })
                    .collect();
                rune.layers.push(layer);
                font.runes.push(rune);
            }
        }
    }
}
