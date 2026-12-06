//! GTA VI data files that are no metadata, written as XML: particle, rig, filter, motion matcher and motion
//! dictionaries. The XML holds what the readers of `rage_formats` know of a file; it is OpenRAGE's own
//! form, not one the game has, and cannot be turned back into the file.

use std::fmt::Write;

use anyhow::Result;
use rage_formats::meta::xml::escape;
use rage_resource::Resource;

/// The extensions of the files written as XML here.
pub const EXTENSIONS: [&str; 5] = ["#pt", "#rd", "#fd", "#mmd", "#pm"];

/// Whether the file called `name` is one of them.
pub fn is_data(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.rsplit_once('.').is_some_and(|(_, extension)| EXTENSIONS.contains(&extension))
}

/// The XML of the resource of the file called `name`, and the name of its root element; `None` if the
/// name is of no file written here.
pub fn of(name: &str, res: &Resource) -> Option<Result<(String, &'static str)>> {
    let lower = name.to_ascii_lowercase();
    let write: fn(&Resource) -> Result<(String, &'static str)> = match lower.rsplit_once('.')?.1 {
        "#pt" => particles,
        "#rd" => rigs,
        "#fd" => filters,
        "#mmd" => matchers,
        "#pm" => motions,
        _ => return None,
    };
    Some(write(res))
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// A hash as the other XML of OpenRAGE writes it.
fn hex(hash: u32) -> String {
    format!("0x{hash:08X}")
}

/// A list of items, each on a line of its own.
fn list(out: &mut String, element: &str, items: impl Iterator<Item = String>) {
    let _ = writeln!(out, "  <{element}>");
    for item in items {
        let _ = writeln!(out, "    <Item>{}</Item>", escape(&item));
    }
    let _ = writeln!(out, "  </{element}>");
}

fn particles(res: &Resource) -> Result<(String, &'static str)> {
    let p = rage_formats::pt6::parse(res)?;
    let mut out = format!("{HEAD}<ParticleDictionary name=\"{}\">\n", escape(&p.name));
    list(&mut out, "Effects", p.effects.iter().cloned());
    list(&mut out, "Emitters", p.emitters.iter().cloned());
    list(&mut out, "ParticleRules", p.particles.iter().cloned());
    list(&mut out, "Models", p.models.iter().map(|h| hex(*h)));
    list(&mut out, "Samplers", p.samplers.iter().map(|h| hex(*h)));
    for error in &p.errors {
        let _ = writeln!(out, "  <error>{}</error>", escape(error));
    }
    out.push_str("</ParticleDictionary>\n");
    Ok((out, "ParticleDictionary"))
}

fn rigs(res: &Resource) -> Result<(String, &'static str)> {
    let d = rage_formats::anim::rig6::parse(res)?;
    let mut out = format!("{HEAD}<RigDictionary name=\"{}\">\n", escape(&d.name));
    for rig in &d.rigs {
        let _ = writeln!(
            out,
            "  <Rig name=\"{}\" hash=\"{}\" group=\"{}\" size=\"{}\">",
            escape(&rig.name),
            hex(rig.hash),
            hex(rig.group),
            rig.size
        );
        for section in &rig.sections {
            let _ = writeln!(out, "    <Section tag=\"{}\" size=\"{}\"/>", hex(section.tag), section.size);
        }
        for (element, channels) in [("First", &rig.first), ("Second", &rig.second)] {
            let _ = writeln!(out, "    <{element}>");
            for c in channels {
                let _ = writeln!(
                    out,
                    "      <Channel name=\"{}\" tag=\"{:02X}{:02X}\" value=\"{}\"/>",
                    hex(c.name),
                    c.tag[0],
                    c.tag[1],
                    c.value
                );
            }
            let _ = writeln!(out, "    </{element}>");
        }
        out.push_str("  </Rig>\n");
    }
    out.push_str("</RigDictionary>\n");
    Ok((out, "RigDictionary"))
}

fn filters(res: &Resource) -> Result<(String, &'static str)> {
    let d = rage_formats::anim::filter6::parse(res)?;
    let mut out = format!("{HEAD}<FilterDictionary>\n");
    for filter in &d.filters {
        let _ = writeln!(out, "  <Filter name=\"{}\" hash=\"{}\">", escape(&filter.name), hex(filter.hash));
        for e in &filter.entries {
            // What is animated by its name where the hash is a known one.
            let kind = rage_formats::clip6::kind_name(e.kind).map_or_else(|| hex(e.kind), str::to_owned);
            let pattern = e.pattern.as_ref().map(|p| format!(" pattern=\"{}\"", escape(p))).unwrap_or_default();
            let _ = writeln!(
                out,
                "    <Entry name=\"{}\" kind=\"{}\" weight=\"{}\" mode=\"{}\"{pattern}/>",
                hex(e.name),
                escape(&kind),
                e.weight,
                e.mode
            );
        }
        out.push_str("  </Filter>\n");
    }
    out.push_str("</FilterDictionary>\n");
    Ok((out, "FilterDictionary"))
}

fn matchers(res: &Resource) -> Result<(String, &'static str)> {
    let d = rage_formats::anim::matcher6::parse(res)?;
    let mut out = format!("{HEAD}<MatcherDictionary name=\"{}\">\n", escape(&d.name));
    for m in &d.matchers {
        let _ = writeln!(
            out,
            "  <Matcher name=\"{}\" hash=\"{}\" rows=\"{}\" rowWidth=\"{}\">",
            escape(&m.name),
            hex(m.hash),
            m.rows,
            m.row_width
        );
        for b in &m.bones {
            let parent = b.parent.map(|p| format!(" parent=\"{p}\"")).unwrap_or_default();
            let _ = writeln!(out, "    <Bone name=\"{}\" hash=\"{}\"{parent}/>", escape(&b.name), hex(b.hash));
        }
        for f in &m.features {
            let index = f.bone_index.map(|i| format!(" boneIndex=\"{i}\"")).unwrap_or_default();
            let _ = writeln!(
                out,
                "    <Feature class=\"{}\" bone=\"{}\"{index} offset=\"{}\" width=\"{}\" kind=\"{}\"/>",
                f.class,
                hex(f.bone),
                f.offset,
                f.width,
                f.kind
            );
        }
        out.push_str("  </Matcher>\n");
    }
    out.push_str("</MatcherDictionary>\n");
    Ok((out, "MatcherDictionary"))
}

fn motions(res: &Resource) -> Result<(String, &'static str)> {
    let d = rage_formats::motion6::parse(res)?;
    let mut out = format!("{HEAD}<MotionDictionary name=\"{}\">\n", escape(&d.name));
    for m in &d.motions {
        let _ = writeln!(
            out,
            "  <Motion name=\"{}\" hash=\"{}\" duration=\"{}\" parts=\"{}\"/>",
            escape(&m.name),
            hex(m.hash),
            m.duration,
            m.parts
        );
    }
    out.push_str("</MotionDictionary>\n");
    Ok((out, "MotionDictionary"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_kinds_are_known_by_their_extension() {
        for name in ["fx.#pt", "RIGS.#RD", "masks.#fd", "male.#mmd", "walk.#pm"] {
            assert!(is_data(name), "{name}");
        }
        for name in ["a.#mt", "a.#cd", "a.pt", "#pt", ""] {
            assert!(!is_data(name), "{name}");
        }
        let empty = Resource { version: 0, system: Vec::new(), graphics: Vec::new() };
        assert!(of("a.#mt", &empty).is_none());
        assert!(of("a.#fd", &empty).expect("a filter dictionary by name").is_err(), "but an empty file is none");
    }
}
