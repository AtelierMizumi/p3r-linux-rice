//! Minimal SPIR-V reflection and descriptor-set remapping for the game's translated shaders.
//! Only what the renderer needs is parsed: entry stage, user-visible inputs/outputs, descriptors.
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpirvError {
    #[error("not a SPIR-V module (bad magic)")]
    BadMagic,
    #[error("module length {0} is not a multiple of 4 or shorter than the header")]
    BadLength(usize),
    #[error("instruction at word {0} has zero or overlong word count")]
    BadInstruction(usize),
    #[error("unsupported storage class {0} for a global variable (push constants and storage buffers are not handled)")]
    UnsupportedStorage(u32),
    #[error("no entry point")]
    NoEntry,
    #[error("unsupported entry point execution model {0}")]
    UnsupportedStage(u32),
    #[error("id {0} refers to a type this reflector does not understand")]
    UnknownType(u32),
    #[error("vertex input id {0} has no ATTRIBUTE[_n] debug name, so its role cannot be determined")]
    UnnamedInput(u32),
    #[error("variable id {0} has set/binding decoration missing")]
    MissingBinding(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarKind {
    Float,
    Uint,
    Int,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DescKind {
    /// std140 block that is a single array of vec4 with `vec4s` elements.
    UniformBuffer { vec4s: u32 },
    UniformTexelBuffer,
    SampledImage2D,
    Sampler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    pub location: u32,
    /// Vertex-factory attribute slot parsed from the variable's debug name (`ATTRIBUTE` = 0, `ATTRIBUTE_14` = 14). Locations are
    /// assigned in declaration order and differ between permutations; the slot does not.
    pub semantic: u32,
    pub kind: ScalarKind,
    pub components: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    pub set: u32,
    pub binding: u32,
    pub kind: DescKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpirvInfo {
    pub stage: Stage,
    pub inputs: Vec<Input>,
    pub output_locations: Vec<u32>,
    pub descriptors: Vec<Descriptor>,
}

#[derive(Clone, Debug)]
enum Ty {
    Scalar(ScalarKind),
    Vector(ScalarKind, u32),
    Array { len_id: u32, elem: u32 },
    Struct { member0: Option<u32> },
    Image { dim: u32, sampled: u32 },
    Sampler,
    Pointer { sc: u32, to: u32 },
    Other,
}

struct Parsed {
    stage: Stage,
    types: HashMap<u32, Ty>,
    consts: HashMap<u32, u32>,
    /// (var id, type id, storage class)
    vars: Vec<(u32, u32, u32)>,
    loc: HashMap<u32, u32>,
    builtin: std::collections::HashSet<u32>,
    set: HashMap<u32, u32>,
    binding: HashMap<u32, u32>,
    /// word offset of each DescriptorSet operand, by target id
    set_operand_at: HashMap<u32, usize>,
    /// (base id, index ids) of every OpAccessChain/OpInBoundsAccessChain
    chains: Vec<(u32, Vec<u32>)>,
    names: HashMap<u32, String>,
}

fn words(bytes: &[u8]) -> Result<Vec<u32>, SpirvError> {
    if bytes.len() < 20 || bytes.len() % 4 != 0 {
        return Err(SpirvError::BadLength(bytes.len()));
    }
    let w: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    if w[0] != 0x0723_0203 {
        return Err(SpirvError::BadMagic);
    }
    Ok(w)
}

fn parse(w: &[u32]) -> Result<Parsed, SpirvError> {
    let mut p = Parsed {
        stage: Stage::Vertex,
        types: HashMap::new(),
        consts: HashMap::new(),
        vars: vec![],
        loc: HashMap::new(),
        builtin: Default::default(),
        set: HashMap::new(),
        binding: HashMap::new(),
        set_operand_at: HashMap::new(),
        chains: vec![],
        names: HashMap::new(),
    };
    let mut have_entry = false;
    let mut i = 5;
    while i < w.len() {
        let wc = (w[i] >> 16) as usize;
        let op = w[i] & 0xffff;
        if wc == 0 || i + wc > w.len() {
            return Err(SpirvError::BadInstruction(i));
        }
        let a = &w[i + 1..i + wc];
        // Minimum operand counts, so no arm below can index past the instruction.
        let min = match op {
            15 => 3,
            5 => 1,
            21 => 3,
            22 => 2,
            23 | 28 | 32 | 43 | 59 => 3,
            25 => 8,
            26 | 30 => 1,
            65 | 66 => 3,
            71 => 2,
            _ => 0,
        };
        if a.len() < min || (op == 71 && matches!(a[1], 30 | 33 | 34) && a.len() < 3) {
            return Err(SpirvError::BadInstruction(i));
        }
        let scalar = |p: &Parsed, id: u32| match p.types.get(&id) {
            Some(Ty::Scalar(k)) => Some(*k),
            _ => None,
        };
        match op {
            15 if !have_entry => {
                p.stage = match a[0] {
                    0 => Stage::Vertex,
                    4 => Stage::Fragment,
                    m => return Err(SpirvError::UnsupportedStage(m)),
                };
                have_entry = true;
            }
            21 => {
                p.types.insert(a[0], Ty::Scalar(if a[2] == 1 { ScalarKind::Int } else { ScalarKind::Uint }));
            }
            22 => {
                p.types.insert(a[0], Ty::Scalar(ScalarKind::Float));
            }
            23 => {
                let t = scalar(&p, a[1]).map(|k| Ty::Vector(k, a[2])).unwrap_or(Ty::Other);
                p.types.insert(a[0], t);
            }
            25 => {
                // depth, arrayed and multisampled images are not handled
                let plain = a[3] == 0 && a[4] == 0 && a[5] == 0;
                p.types.insert(a[0], if plain { Ty::Image { dim: a[2], sampled: a[6] } } else { Ty::Other });
            }
            26 => {
                p.types.insert(a[0], Ty::Sampler);
            }
            28 => {
                p.types.insert(a[0], Ty::Array { len_id: a[2], elem: a[1] });
            }
            30 => {
                p.types.insert(a[0], Ty::Struct { member0: a.get(1).copied() });
            }
            32 => {
                p.types.insert(a[0], Ty::Pointer { sc: a[1], to: a[2] });
            }
            43 => {
                if a.len() >= 3 {
                    p.consts.insert(a[1], a[2]);
                }
            }
            5 if !a.is_empty() => {
                let bytes: Vec<u8> = a[1..].iter().flat_map(|x| x.to_le_bytes()).take_while(|b| *b != 0).collect();
                p.names.insert(a[0], String::from_utf8_lossy(&bytes).into_owned());
            }
            59 => p.vars.push((a[1], a[0], a[2])),
            65 | 66 if a.len() >= 3 => p.chains.push((a[2], a[3..].to_vec())),
            71 => {
                let target = a[0];
                match a[1] {
                    30 => {
                        p.loc.insert(target, a[2]);
                    }
                    33 => {
                        p.binding.insert(target, a[2]);
                    }
                    34 => {
                        p.set.insert(target, a[2]);
                        p.set_operand_at.insert(target, i + 3);
                    }
                    11 => {
                        p.builtin.insert(target);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        i += wc;
    }
    if !have_entry {
        return Err(SpirvError::NoEntry);
    }
    Ok(p)
}

impl Parsed {
    fn stage_is_vertex(&self) -> bool {
        self.stage == Stage::Vertex
    }
}

/// `ATTRIBUTE` -> 0, `ATTRIBUTE_14` -> 14, anything else -> None.
fn semantic_of(name: &str) -> Option<u32> {
    match name.strip_prefix("ATTRIBUTE")? {
        "" => Some(0),
        rest => rest.strip_prefix('_')?.parse().ok(),
    }
}

fn pointee(p: &Parsed, ptr_ty: u32) -> Result<(u32, u32), SpirvError> {
    // returns (storage class, pointee type id)
    match p.types.get(&ptr_ty) {
        Some(Ty::Pointer { sc, to }) => Ok((*sc, *to)),
        _ => Err(SpirvError::UnknownType(ptr_ty)),
    }
}

fn desc_kind(p: &Parsed, ty: u32) -> Result<DescKind, SpirvError> {
    match p.types.get(&ty) {
        Some(Ty::Image { dim: 5, sampled: 1 }) => Ok(DescKind::UniformTexelBuffer),
        Some(Ty::Image { dim: 1, sampled: 1 }) => Ok(DescKind::SampledImage2D),
        Some(Ty::Sampler) => Ok(DescKind::Sampler),
        Some(Ty::Struct { member0: Some(m) }) => match p.types.get(m) {
            Some(Ty::Array { len_id, elem }) if matches!(p.types.get(elem), Some(Ty::Vector(ScalarKind::Float, 4))) => Ok(DescKind::UniformBuffer { vec4s: *p.consts.get(len_id).ok_or(SpirvError::UnknownType(*len_id))? }),
            _ => Err(SpirvError::UnknownType(ty)),
        },
        _ => Err(SpirvError::UnknownType(ty)),
    }
}

/// Which vec4 slots of each uniform block the shader reads through an access chain with a constant
/// slot index, keyed by (set, binding). `dynamic` blocks are also indexed by a non-constant value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UniformReads {
    pub slots: std::collections::BTreeSet<u32>,
    pub dynamic: bool,
}

pub fn uniform_reads(bytes: &[u8]) -> Result<std::collections::BTreeMap<(u32, u32), UniformReads>, SpirvError> {
    let w = words(bytes)?;
    let p = parse(&w)?;
    let mut out: std::collections::BTreeMap<(u32, u32), UniformReads> = Default::default();
    let ubos: HashMap<u32, (u32, u32)> = p
        .vars
        .iter()
        .filter(|(id, ..)| p.set.contains_key(id) && p.binding.contains_key(id))
        .filter(|&&(_, ptr, sc)| sc == 2 && pointee(&p, ptr).ok().and_then(|(_, t)| desc_kind(&p, t).ok()).map_or(false, |k| matches!(k, DescKind::UniformBuffer { .. })))
        .map(|&(id, ..)| (id, (p.set[&id], p.binding[&id])))
        .collect();
    for (base, idx) in &p.chains {
        let Some(key) = ubos.get(base) else { continue };
        let entry = out.entry(*key).or_default();
        match idx.get(1) {
            Some(slot_id) => match p.consts.get(slot_id) {
                Some(&slot) => {
                    entry.slots.insert(slot);
                }
                None => entry.dynamic = true,
            },
            None => entry.dynamic = true,
        }
    }
    Ok(out)
}

pub fn reflect(bytes: &[u8]) -> Result<SpirvInfo, SpirvError> {
    let w = words(bytes)?;
    let p = parse(&w)?;
    let (mut inputs, mut outs, mut descriptors) = (vec![], vec![], vec![]);
    for &(id, ptr_ty, sc) in &p.vars {
        let (_, pointee_ty) = pointee(&p, ptr_ty)?;
        match sc {
            1 if !p.builtin.contains(&id) => {
                if let Some(&location) = p.loc.get(&id) {
                    let (kind, components) = match p.types.get(&pointee_ty) {
                        Some(Ty::Vector(k, n)) => (*k, *n),
                        Some(Ty::Scalar(k)) => (*k, 1),
                        _ => return Err(SpirvError::UnknownType(pointee_ty)),
                    };
                    let semantic = if p.stage_is_vertex() { p.names.get(&id).and_then(|n| semantic_of(n)).ok_or(SpirvError::UnnamedInput(id))? } else { 0 };
                    inputs.push(Input { location, semantic, kind, components });
                }
            }
            3 if !p.builtin.contains(&id) => {
                if let Some(&l) = p.loc.get(&id) {
                    outs.push(l);
                }
            }
            0 | 2 => {
                let kind = desc_kind(&p, pointee_ty)?;
                let (Some(&set), Some(&binding)) = (p.set.get(&id), p.binding.get(&id)) else {
                    return Err(SpirvError::MissingBinding(id));
                };
                descriptors.push(Descriptor { set, binding, kind });
            }
            9 | 12 | 5 => return Err(SpirvError::UnsupportedStorage(sc)),
            _ => {}
        }
    }
    inputs.sort_by_key(|i| i.location);
    outs.sort_unstable();
    descriptors.sort_by_key(|d| (d.set, d.binding));
    Ok(SpirvInfo { stage: p.stage, inputs, output_locations: outs, descriptors })
}

/// Rewrites every `DescriptorSet` decoration to `set_for(kind)`. dxil-spirv emits the whole
/// module in set 0 with per-class binding numbers that collide; this separates the classes
/// without touching anything else in the module.
pub fn remap_sets(bytes: &[u8], set_for: impl Fn(Stage, DescKind) -> u32) -> Result<Vec<u8>, SpirvError> {
    let mut w = words(bytes)?;
    let p = parse(&w)?;
    let stage = p.stage;
    let mut patches = vec![];
    for &(id, ptr_ty, sc) in &p.vars {
        if sc == 0 || sc == 2 {
            let (_, t) = pointee(&p, ptr_ty)?;
            let kind = desc_kind(&p, t)?;
            let at = *p.set_operand_at.get(&id).ok_or(SpirvError::MissingBinding(id))?;
            patches.push((at, set_for(stage, kind)));
        }
    }
    for (at, v) in patches {
        w[at] = v;
    }
    Ok(w.iter().flat_map(|x| x.to_le_bytes()).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn ins(op: u32, args: &[u32]) -> Vec<u32> {
        let mut v = vec![((args.len() as u32 + 1) << 16) | op];
        v.extend_from_slice(args);
        v
    }
    fn bytes(w: &[u32]) -> Vec<u8> {
        w.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Vertex module: in vec4 @0, in uvec4 @3, UBO block of vec4[4] at set0/binding1,
    /// texel buffer at set0/binding1 (colliding binding, like dxil-spirv output), out vec4 @0.
    pub fn module() -> Vec<u8> {
        let mut w = vec![0x0723_0203, 0x0001_0600, 0, 40, 0];
        // %1 float, %2 vec4, %3 uint, %4 uvec4, %5 const 4, %6 array vec4[4], %7 struct{arr}
        w.extend(ins(22, &[1, 32]));
        w.extend(ins(23, &[2, 1, 4]));
        w.extend(ins(21, &[3, 32, 0]));
        w.extend(ins(23, &[4, 3, 4]));
        w.extend(ins(43, &[3, 5, 4]));
        w.extend(ins(28, &[6, 2, 5]));
        w.extend(ins(30, &[7, 6]));
        w.extend(ins(25, &[8, 1, 5, 0, 0, 0, 1, 0])); // image buffer, sampled
        w.extend(ins(32, &[10, 1, 2])); // ptr Input vec4
        w.extend(ins(32, &[11, 1, 4])); // ptr Input uvec4
        w.extend(ins(32, &[12, 2, 7])); // ptr Uniform struct
        w.extend(ins(32, &[13, 0, 8])); // ptr UniformConstant image
        w.extend(ins(32, &[14, 3, 2])); // ptr Output vec4
        w.extend(ins(59, &[10, 20, 1]));
        w.extend(ins(59, &[11, 21, 1]));
        w.extend(ins(59, &[12, 22, 2]));
        w.extend(ins(59, &[13, 23, 0]));
        w.extend(ins(59, &[14, 24, 3]));
        w.extend(ins(59, &[10, 25, 1])); // builtin position-like input, skipped
        w.extend(ins(5, &[20, 0x5254_5441, 0x5455_4249, 0x45])); // %20 = "ATTRIBUTE"
        w.extend(ins(5, &[21, 0x5254_5441, 0x5455_4249, 0x3431_5f45, 0])); // %21 = "ATTRIBUTE_14"
        w.extend(ins(71, &[20, 30, 0]));
        w.extend(ins(71, &[21, 30, 3]));
        w.extend(ins(71, &[24, 30, 0]));
        w.extend(ins(71, &[25, 11, 0]));
        w.extend(ins(71, &[22, 34, 0]));
        w.extend(ins(71, &[22, 33, 1]));
        w.extend(ins(71, &[23, 34, 0]));
        w.extend(ins(71, &[23, 33, 1]));
        // entry point last in the stream is fine for this reflector; put it first in sections
        let mut out = vec![w[0], w[1], w[2], w[3], w[4]];
        out.extend(ins(15, &[0, 99, 0x6e69_616d, 0]));
        out.extend_from_slice(&w[5..]);
        bytes(&out)
    }

    #[test]
    fn reflect_reads_locations_and_bindings() {
        let i = reflect(&module()).unwrap();
        assert_eq!(i.stage, Stage::Vertex);
        assert_eq!(i.inputs, vec![Input { location: 0, semantic: 0, kind: ScalarKind::Float, components: 4 }, Input { location: 3, semantic: 14, kind: ScalarKind::Uint, components: 4 }]);
        assert_eq!(i.output_locations, vec![0]);
        assert_eq!(
            i.descriptors,
            vec![Descriptor { set: 0, binding: 1, kind: DescKind::UniformBuffer { vec4s: 4 } }, Descriptor { set: 0, binding: 1, kind: DescKind::UniformTexelBuffer }]
        );
    }

    #[test]
    fn remap_separates_classes() {
        let m = remap_sets(&module(), |_, k| match k {
            DescKind::UniformBuffer { .. } => 0,
            DescKind::UniformTexelBuffer => 1,
            _ => 2,
        })
        .unwrap();
        let sets: Vec<_> = reflect(&m).unwrap().descriptors.iter().map(|d| (d.set, d.binding)).collect();
        assert_eq!(sets, vec![(0, 1), (1, 1)]);
        // only set operands changed
        let diff = module().iter().zip(&m).filter(|(a, b)| a != b).count();
        assert_eq!(diff, 1);
    }

    #[test]
    fn rejects_bad_magic() {
        let mut m = module();
        m[0] = 0;
        assert_eq!(reflect(&m), Err(SpirvError::BadMagic));
    }

    #[test]
    fn rejects_truncated_and_unaligned() {
        assert!(matches!(reflect(&module()[..10]), Err(SpirvError::BadLength(10))));
        let m = module();
        assert!(matches!(reflect(&m[..m.len() - 2]), Err(SpirvError::BadLength(_))));
        assert!(matches!(reflect(&m[..m.len() - 4]), Err(SpirvError::BadInstruction(_))));
    }

    #[test]
    fn rejects_zero_word_count() {
        let mut m = module();
        m.extend_from_slice(&[0, 0, 0, 0]);
        assert!(matches!(reflect(&m), Err(SpirvError::BadInstruction(_))));
    }

    #[test]
    fn rejects_no_entry() {
        let m = bytes(&[0x0723_0203, 0x0001_0600, 0, 1, 0]);
        assert_eq!(reflect(&m), Err(SpirvError::NoEntry));
    }
}

#[cfg(test)]
mod real_assets {
    use super::*;
    use crate::testutil::real_pack;

    #[test]
    fn real_skinned_vertex_shader_inputs_and_descriptors() {
        let Some(pack) = real_pack() else { return };
        let i = reflect(&pack.read("shaders/MB_CH_CaBaOp/Vertex_fd0df1de34f7.spv").unwrap()).unwrap();
        assert_eq!(i.stage, Stage::Vertex);
        let kinds: Vec<_> = i.inputs.iter().map(|x| (x.location, x.semantic, x.kind, x.components)).collect();
        use ScalarKind::*;
        assert_eq!(
            kinds,
            vec![(0, 0, Float, 4), (1, 1, Float, 3), (2, 2, Float, 4), (3, 3, Uint, 4), (4, 14, Uint, 4), (5, 4, Float, 4), (6, 15, Float, 4), (7, 5, Float, 2), (8, 11, Float, 3), (9, 12, Float, 3), (10, 13, Float, 4)]
        );
        let d: Vec<_> = i.descriptors.iter().map(|x| (x.binding, x.kind)).collect();
        assert_eq!(d, vec![(0, DescKind::UniformTexelBuffer), (0, DescKind::UniformBuffer { vec4s: 2 }), (1, DescKind::UniformBuffer { vec4s: 327 }), (2, DescKind::UniformBuffer { vec4s: 37 })]);
    }

    #[test]
    fn real_pixel_shader_has_six_targets_and_a_sampler() {
        let Some(pack) = real_pack() else { return };
        let i = reflect(&pack.read("shaders/MB_CH_CaBaOp/Pixel_6636ae1f0148.spv").unwrap()).unwrap();
        assert_eq!(i.stage, Stage::Fragment);
        assert_eq!(i.output_locations, vec![0, 1, 2, 3, 4, 5]);
        assert!(i.descriptors.iter().any(|d| d.kind == DescKind::Sampler));
        assert!(i.descriptors.iter().any(|d| d.kind == DescKind::SampledImage2D));
    }
}

#[cfg(test)]
mod reads_tests {
    use super::tests::*;
    use super::*;

    #[test]
    fn uniform_reads_collects_constant_slots_and_flags_dynamic() {
        // reuse the helper module then append access chains: ubo %22 slot 2 (const %5 is 4, need other consts)
        let mut w: Vec<u32> = module().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        // constants: %30 = uint 0, %31 = uint 2, %32 = loaded index (non-constant id %33 has no OpConstant)
        w.extend(ins(43, &[3, 30, 0]));
        w.extend(ins(43, &[3, 31, 2]));
        w.extend(ins(65, &[10, 40, 22, 30, 31])); // chain into %22 (UBO): member 0, slot 2
        w.extend(ins(65, &[10, 41, 22, 30, 33])); // dynamic slot
        let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
        let r = uniform_reads(&bytes).unwrap();
        let ubo = &r[&(0, 1)];
        assert_eq!(ubo.slots.iter().copied().collect::<Vec<_>>(), vec![2]);
        assert!(ubo.dynamic);
    }

    #[test]
    fn real_pixel_shader_reads_expected_view_slots() {
        let Some(pack) = crate::testutil::real_pack() else { return };
        let r = uniform_reads(&pack.read("shaders/MB_CH_CaBaOp/Pixel_6636ae1f0148.spv").unwrap()).unwrap();
        let all: Vec<_> = r.values().map(|u| u.slots.iter().copied().collect::<Vec<_>>()).collect();
        assert!(all.contains(&vec![24, 25, 26, 44, 45, 46, 47, 70, 135, 140, 143]), "{all:?}");
        assert!(all.contains(&vec![5, 6, 7, 8, 9, 10, 11, 12, 13]), "{all:?}");
    }
}

#[cfg(test)]
mod semantic_tests {
    use super::*;

    #[test]
    fn semantic_names_parse() {
        assert_eq!(semantic_of("ATTRIBUTE"), Some(0));
        assert_eq!(semantic_of("ATTRIBUTE_14"), Some(14));
        assert_eq!(semantic_of("ATTRIBUTE_x"), None);
        assert_eq!(semantic_of("TEXCOORD"), None);
    }

    #[test]
    fn locations_differ_but_semantics_do_not_between_permutations() {
        let Some(pack) = crate::testutil::real_pack() else { return };
        let a = reflect(&pack.read("shaders/MB_CH_CaBaOp/Vertex_fd0df1de34f7.spv").unwrap()).unwrap();
        let b = reflect(&pack.read("shaders/MI_PC0051_C002_00_CaRtOp/res0_shader4_e4_Vertex.spv").unwrap()).unwrap();
        let sem = |i: &SpirvInfo| i.inputs.iter().map(|x| x.semantic).collect::<Vec<_>>();
        assert_eq!(sem(&a), vec![0, 1, 2, 3, 14, 4, 15, 5, 11, 12, 13]);
        assert_eq!(sem(&b), vec![0, 1, 2, 3, 14, 4, 15, 11, 12, 13]); // no uv0
        assert_eq!(b.inputs.iter().find(|x| x.semantic == 11).unwrap().location, 7);
    }
}

#[cfg(test)]
mod robustness_tests {
    use super::tests::module;
    use super::*;

    fn run_all(bytes: &[u8]) {
        let _ = reflect(bytes);
        let _ = uniform_reads(bytes);
        let _ = remap_sets(bytes, |_, _| 0);
    }

    #[test]
    fn corrupting_any_instruction_header_never_panics() {
        let base = module();
        let words: Vec<u32> = base.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let mut starts = vec![];
        let mut i = 5;
        while i < words.len() {
            starts.push(i);
            i += (words[i] >> 16) as usize;
        }
        for &s in &starts {
            for wc in [0u32, 1, 2, 3, 0xffff] {
                let mut w = words.clone();
                w[s] = (wc << 16) | (w[s] & 0xffff);
                let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
                let r = std::panic::catch_unwind(|| run_all(&bytes));
                assert!(r.is_ok(), "panic with instruction at word {s} resized to {wc}");
            }
            // and every opcode value
            for op in [5u32, 15, 21, 22, 23, 25, 28, 30, 32, 43, 59, 65, 71] {
                let mut w = words.clone();
                w[s] = (1 << 16) | op;
                w.truncate(s + 1);
                let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
                assert!(std::panic::catch_unwind(|| run_all(&bytes)).is_ok(), "panic: opcode {op} with no operands");
            }
        }
    }

    #[test]
    fn push_constant_and_storage_buffer_variables_are_rejected() {
        use super::tests::ins;
        for sc in [9u32, 12] {
            let mut w = vec![0x0723_0203, 0x0001_0600, 0, 20, 0];
            w.extend(ins(15, &[0, 99, 0x6e69_616d, 0]));
            w.extend(ins(22, &[1, 32]));
            w.extend(ins(32, &[2, sc, 1]));
            w.extend(ins(59, &[2, 3, sc]));
            let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
            assert_eq!(reflect(&bytes), Err(SpirvError::UnsupportedStorage(sc)));
        }
    }

    #[test]
    fn uniform_block_of_non_vec4_elements_is_rejected() {
        use super::tests::ins;
        let mut w = vec![0x0723_0203, 0x0001_0600, 0, 20, 0];
        w.extend(ins(15, &[0, 99, 0x6e69_616d, 0]));
        w.extend(ins(22, &[1, 32])); // float
        w.extend(ins(21, &[3, 32, 0])); // uint
        w.extend(ins(43, &[3, 5, 4]));
        w.extend(ins(28, &[6, 1, 5])); // float[4], elements are not vec4
        w.extend(ins(30, &[7, 6]));
        w.extend(ins(32, &[12, 2, 7]));
        w.extend(ins(59, &[12, 22, 2]));
        w.extend(ins(71, &[22, 34, 0]));
        w.extend(ins(71, &[22, 33, 0]));
        let bytes: Vec<u8> = w.iter().flat_map(|x| x.to_le_bytes()).collect();
        assert!(matches!(reflect(&bytes), Err(SpirvError::UnknownType(_))));
    }
}
