//! A skeleton with clips as a `.glb` without meshes: the bones as nodes, each clip as an animation. It is
//! meant to be played on a model exported separately, whose bones have the same names.

use std::fmt::Write;

use super::{Builder, Z_UP_TO_Y_UP, esc, finite, glb_container, matrix_json};
use crate::drawable::Skeleton;

/// The keys of one bone in a clip, one per time of [`ClipKeys::times`]. A list that is empty is not animated:
/// the bone keeps what its rest pose has there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoneKeys {
    /// Index into the skeleton's bones.
    pub bone: usize,
    pub translations: Vec<[f32; 3]>,
    /// Quaternions `x, y, z, w`.
    pub rotations: Vec<[f32; 4]>,
    pub scales: Vec<[f32; 3]>,
}

/// One clip: the times of its keys in seconds, and the bones it moves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipKeys {
    pub name: String,
    pub times: Vec<f32>,
    pub bones: Vec<BoneKeys>,
}

/// Animation data: floats without a use as vertex data, with their bounds if asked (times need them).
fn keys<const N: usize>(b: &mut Builder, data: &[[f32; N]], kind: &str, bounds: bool) -> usize {
    let bytes: Vec<u8> = data.iter().flatten().flat_map(|v| finite(*v).to_le_bytes()).collect();
    let view = b.view(&bytes, None);
    let range = |pick: fn(f32, f32) -> f32, start: f32| data.iter().flatten().map(|v| finite(*v)).fold(start, pick);
    let extra = if bounds && N == 1 && !data.is_empty() {
        format!(",\"min\":[{}],\"max\":[{}]", range(f32::min, f32::MAX), range(f32::max, f32::MIN))
    } else {
        String::new()
    };
    b.accessors.push(format!(
        "{{\"bufferView\":{view},\"componentType\":5126,\"count\":{},\"type\":\"{kind}\"{extra}}}",
        data.len()
    ));
    b.accessors.len() - 1
}

fn unit(q: [f32; 4]) -> [f32; 4] {
    let len = q.iter().map(|v| v * v).sum::<f32>().sqrt();
    if len.is_finite() && len > 1e-6 { q.map(|v| v / len) } else { [0.0, 0.0, 0.0, 1.0] }
}

/// The bones as nodes with a translation, rotation and scale each (a node with a matrix cannot be animated).
/// Node 0 is the root that turns the game's Z-up into glTF's Y-up; bone `i` is node `i + 1`.
fn bone_nodes(name: &str, skeleton: &Skeleton) -> Vec<String> {
    let mut children = vec![Vec::new(); skeleton.bones.len()];
    let mut roots = Vec::new();
    for (i, bone) in skeleton.bones.iter().enumerate() {
        match usize::try_from(bone.parent).ok().filter(|&parent| parent < i) {
            Some(parent) => children[parent].push((i + 1).to_string()),
            None => roots.push((i + 1).to_string()),
        }
    }
    let list = |nodes: &[String]| {
        if nodes.is_empty() { String::new() } else { format!(",\"children\":[{}]", nodes.join(",")) }
    };
    let root = format!("{{\"name\":\"{}\",\"matrix\":[{}]{}}}", esc(name), matrix_json(&Z_UP_TO_Y_UP), list(&roots));
    let numbers = |v: &[f32]| v.iter().map(|v| format!("{}", finite(*v))).collect::<Vec<_>>().join(",");
    let bones = skeleton.bones.iter().zip(&children).map(|(bone, children)| {
        format!(
            "{{\"name\":\"{}\",\"translation\":[{}],\"rotation\":[{}],\"scale\":[{}]{}}}",
            esc(&bone.name),
            numbers(&bone.translation),
            numbers(&unit(bone.rotation)),
            numbers(&bone.scale),
            list(children)
        )
    });
    std::iter::once(root).chain(bones).collect()
}

/// One clip as a glTF animation: a sampler and a channel per animated part of a bone. `None` if it has no
/// keys that fit its times and the skeleton.
fn animation(b: &mut Builder, clip: &ClipKeys, bones: usize) -> Option<String> {
    let frames = clip.times.len();
    let times: Vec<[f32; 1]> = clip.times.iter().map(|t| [*t]).collect();
    let mut input = None;
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    for keys_of in clip.bones.iter().filter(|k| k.bone < bones) {
        let rotations: Vec<[f32; 4]> = keys_of.rotations.iter().map(|q| unit(*q)).collect();
        let outputs = [
            (
                "translation",
                (keys_of.translations.len() == frames).then(|| keys(b, &keys_of.translations, "VEC3", false)),
            ),
            ("rotation", (rotations.len() == frames).then(|| keys(b, &rotations, "VEC4", false))),
            ("scale", (keys_of.scales.len() == frames).then(|| keys(b, &keys_of.scales, "VEC3", false))),
        ];
        for (path, output) in outputs {
            let Some(output) = output.filter(|_| frames > 0) else { continue };
            let input = *input.get_or_insert_with(|| keys(b, &times, "SCALAR", true));
            channels.push(format!(
                "{{\"sampler\":{},\"target\":{{\"node\":{},\"path\":\"{path}\"}}}}",
                samplers.len(),
                keys_of.bone + 1
            ));
            samplers.push(format!("{{\"input\":{input},\"output\":{output},\"interpolation\":\"LINEAR\"}}"));
        }
    }
    (!channels.is_empty()).then(|| {
        format!(
            "{{\"name\":\"{}\",\"samplers\":[{}],\"channels\":[{}]}}",
            esc(&clip.name),
            samplers.join(","),
            channels.join(",")
        )
    })
}

/// Writes `skeleton` and `clips` as a `.glb`: no meshes, the bones as a skin's joints (so that a program
/// reading it builds an armature), and one animation per clip that moves a bone.
pub fn write_glb_clips(name: &str, skeleton: &Skeleton, clips: &[ClipKeys]) -> Vec<u8> {
    let mut b = Builder::default();
    let nodes = bone_nodes(name, skeleton);
    let animations: Vec<String> = clips.iter().filter_map(|c| animation(&mut b, c, skeleton.bones.len())).collect();
    let mut json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"OpenRAGE\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\
         \"nodes\":[{}]",
        nodes.join(",")
    );
    if !skeleton.bones.is_empty() {
        let joints: Vec<String> = (1..=skeleton.bones.len()).map(|n| n.to_string()).collect();
        let inverse = b.inverse_bind_matrices(skeleton);
        let _ = write!(json, ",\"skins\":[{{\"joints\":[{}],\"inverseBindMatrices\":{inverse}}}]", joints.join(","));
    }
    if !animations.is_empty() {
        let _ = write!(json, ",\"animations\":[{}]", animations.join(","));
    }
    while !b.bin.len().is_multiple_of(4) {
        b.bin.push(0);
    }
    if !b.bin.is_empty() {
        let _ = write!(
            json,
            ",\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]",
            b.accessors.join(","),
            b.views.join(","),
            b.bin.len()
        );
    }
    json.push('}');
    let mut json = json.into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    glb_container(&json, &b.bin)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{bone, split};
    use super::*;

    #[test]
    fn a_skeleton_and_a_clip_become_nodes_and_an_animation() {
        let skeleton = Skeleton { bones: vec![bone("root", -1, [0.0; 3]), bone("arm", 0, [0.0, 0.0, 1.0])] };
        let moved = BoneKeys {
            bone: 1,
            rotations: vec![[0.0, 0.0, 0.0, 2.0], [0.0, 0.0, 1.0, 0.0]],
            translations: vec![[0.0; 3], [1.0, 2.0, 3.0]],
            scales: Vec::new(),
        };
        let outside = BoneKeys { bone: 9, rotations: vec![[0.0, 0.0, 0.0, 1.0]; 2], ..Default::default() };
        let clip = ClipKeys { name: "wave".into(), times: vec![0.0, 0.5], bones: vec![moved, outside] };
        let still = ClipKeys { name: "still".into(), times: vec![0.0], bones: Vec::new() };
        let (json, bin) = split(&write_glb_clips("man", &skeleton, &[clip, still]));
        // The root and the two bones; the arm hangs below the root bone and has no matrix.
        assert!(
            json.contains(r#"{"name":"man","matrix":[1,0,0,0,0,0,-1,0,0,1,0,0,0,0,0,1],"children":[1]}"#),
            "{json}"
        );
        assert!(
            json.contains(
                r#"{"name":"root","translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"children":[2]}"#
            )
        );
        assert!(json.contains(r#"{"name":"arm","translation":[0,0,1],"rotation":[0,0,0,1],"scale":[1,1,1]}"#));
        assert!(json.contains(r#""skins":[{"joints":[1,2],"inverseBindMatrices":"#));
        // Only the clip that moves a bone of the skeleton is an animation: the arm's translation and
        // rotation, which share the times.
        assert_eq!(json.matches(r#""name":"wave""#).count(), 1);
        assert!(!json.contains("still"));
        assert!(json.contains(
            r#""channels":[{"sampler":0,"target":{"node":2,"path":"translation"}},{"sampler":1,"target":{"node":2,"path":"rotation"}}]"#
        ));
        assert!(json.contains(r#""samplers":[{"input":2,"output":0,"interpolation":"LINEAR"},{"input":2,"output":1,"interpolation":"LINEAR"}]"#));
        // The times have their bounds, and no data is marked as vertex data.
        assert!(json.contains(r#""count":2,"type":"SCALAR","min":[0],"max":[0.5]}"#));
        assert!(!json.contains("\"target\":34962"));
        // Translations come first (24 bytes), then the rotations, the first one made a unit quaternion.
        assert_eq!(f32::from_le_bytes(bin[24 + 12..24 + 16].try_into().unwrap()), 1.0);
    }

    #[test]
    fn a_skeleton_alone_is_a_file_without_animations_or_data() {
        let (json, bin) = split(&write_glb_clips("empty", &Skeleton::default(), &[]));
        assert!(json.contains(r#""nodes":[{"name":"empty","matrix":"#));
        assert!(!json.contains("animations") && !json.contains("buffers") && !json.contains("skins"));
        assert!(bin.is_empty());
    }
}
