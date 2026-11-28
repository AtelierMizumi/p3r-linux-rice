//! Evaluates a master material's uniform-expression set into the `Material` constant buffer
//! (vector preshaders first, one vec4 each; scalar preshaders packed four per vec4 after them).
use crate::material::MaterialInstance;
use crate::preshader::{decode, BinOp, DecodeError, Op};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MaterialBufferError {
    #[error("spec json: {0}")]
    Json(String),
    #[error("bad hex preshader: {0}")]
    Hex(String),
    #[error(transparent)]
    Decode(#[from] DecodeError),
    #[error("preshader references {kind} parameter {index} but the set declares {declared}")]
    ParamIndex { kind: &'static str, index: u16, declared: usize },
    #[error("preshader leaves {0} values on the stack, expected 1")]
    StackShape(usize),
    #[error("swizzle component {0} out of range")]
    Swizzle(u8),
    #[error("declared buffer size {0} bytes is smaller than the {1} vec4 the preshaders need")]
    TooSmall(u64, usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialBufferSpec {
    pub vector_params: Vec<String>,
    pub scalar_params: Vec<String>,
    pub vector_preshaders: Vec<Vec<u8>>,
    pub scalar_preshaders: Vec<Vec<u8>>,
    /// The master material's own parameter defaults, used when a material instance chain does not override a parameter.
    pub vector_defaults: Vec<[f32; 4]>,
    pub scalar_defaults: Vec<f32>,
    pub vec4_count: usize,
}

/// The evaluated buffer. `inferred` lists (vec4, component) slots whose value passes through an
/// Add or Sub opcode, whose names are placed by ordering only.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialBuffer {
    pub words: Vec<[f32; 4]>,
    pub inferred: BTreeSet<(usize, usize)>,
}

/// Each entry as a list of numbers (a bare number becomes a one-element list).
fn nums(v: &serde_json::Value, k: &str) -> Result<Vec<Vec<f32>>, MaterialBufferError> {
    let err = || MaterialBufferError::Json(format!("{k} must be numbers"));
    v.get(k).and_then(|a| a.as_array()).ok_or_else(err)?.iter().map(|e| match e {
        serde_json::Value::Array(xs) => xs.iter().map(|x| x.as_f64().map(|f| f as f32).ok_or_else(err)).collect(),
        x => x.as_f64().map(|f| vec![f as f32]).ok_or_else(err),
    }).collect()
}

fn unhex(s: &str) -> Result<Vec<u8>, MaterialBufferError> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 || !b.iter().all(u8::is_ascii_hexdigit) {
        return Err(MaterialBufferError::Hex(s.to_string()));
    }
    b.chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).map_err(|_| MaterialBufferError::Hex(s.to_string()))).collect()
}

impl MaterialBufferSpec {
    pub fn from_json(text: &str) -> Result<Self, MaterialBufferError> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| MaterialBufferError::Json(e.to_string()))?;
        let strs = |k: &str| -> Result<Vec<String>, MaterialBufferError> {
            v.get(k).and_then(|a| a.as_array()).ok_or_else(|| MaterialBufferError::Json(format!("missing {k}")))?.iter().map(|s| s.as_str().map(str::to_string).ok_or_else(|| MaterialBufferError::Json(format!("{k} entry not a string")))).collect()
        };
        let hexes = |k: &str| -> Result<Vec<Vec<u8>>, MaterialBufferError> { strs(k)?.iter().map(|s| unhex(s)).collect() };
        let size = v.get("constantBufferSize").and_then(|s| s.as_u64()).ok_or_else(|| MaterialBufferError::Json("missing constantBufferSize".into()))?;
        let spec = MaterialBufferSpec {
            vector_params: strs("vectorParameters")?,
            scalar_params: strs("scalarParameters")?,
            vector_preshaders: hexes("vectorPreshaders")?,
            scalar_preshaders: hexes("scalarPreshaders")?,
            vector_defaults: nums(&v, "vectorDefaults")?
                .iter()
                .map(|r| <[f32; 4]>::try_from(r.as_slice()).map_err(|_| MaterialBufferError::Json("vectorDefaults entry is not 4 numbers".into())))
                .collect::<Result<_, _>>()?,
            scalar_defaults: nums(&v, "scalarDefaults")?.into_iter().map(|r| r.first().copied().unwrap_or(f32::NAN)).collect(),
            vec4_count: (size / 16) as usize,
        };
        if spec.vector_defaults.len() != spec.vector_params.len() || spec.scalar_defaults.len() != spec.scalar_params.len() {
            return Err(MaterialBufferError::Json("defaults do not match the parameter lists".into()));
        }
        let need = spec.vector_preshaders.len() + spec.scalar_preshaders.len().div_ceil(4);
        if need > spec.vec4_count {
            return Err(MaterialBufferError::TooSmall(size, need));
        }
        Ok(spec)
    }

    pub fn evaluate(&self, mi: &MaterialInstance) -> Result<MaterialBuffer, MaterialBufferError> {
        let mut words = vec![[0f32; 4]; self.vec4_count];
        let mut inferred = BTreeSet::new();
        for (i, code) in self.vector_preshaders.iter().enumerate() {
            let (val, inf) = self.run(code, mi)?;
            words[i] = val;
            if inf {
                inferred.extend((0..4).map(|c| (i, c)));
            }
        }
        let base = self.vector_preshaders.len();
        for (i, code) in self.scalar_preshaders.iter().enumerate() {
            let (val, inf) = self.run(code, mi)?;
            words[base + i / 4][i % 4] = val[0];
            if inf {
                inferred.insert((base + i / 4, i % 4));
            }
        }
        Ok(MaterialBuffer { words, inferred })
    }

    fn run(&self, code: &[u8], mi: &MaterialInstance) -> Result<([f32; 4], bool), MaterialBufferError> {
        let mut st: Vec<[f32; 4]> = Vec::new();
        let mut inferred = false;
        for op in decode(code)? {
            match op {
                Op::Constant(c) => st.push(c),
                Op::ScalarParam(i) => {
                    let name = self.scalar_params.get(i as usize).ok_or(MaterialBufferError::ParamIndex { kind: "scalar", index: i, declared: self.scalar_params.len() })?;
                    let s = *mi.scalars.get(name).unwrap_or(&self.scalar_defaults[i as usize]);
                    st.push([s; 4]);
                }
                Op::VectorParam(i) => {
                    let name = self.vector_params.get(i as usize).ok_or(MaterialBufferError::ParamIndex { kind: "vector", index: i, declared: self.vector_params.len() })?;
                    st.push(*mi.colors.get(name).unwrap_or(&self.vector_defaults[i as usize]));
                }
                Op::Swizzle { count, comps } => {
                    let top = st.last_mut().ok_or(MaterialBufferError::StackShape(0))?;
                    let src = *top;
                    let mut out = [0f32; 4];
                    for k in 0..count.min(4) as usize {
                        let c = comps[k];
                        if c > 3 {
                            return Err(MaterialBufferError::Swizzle(c));
                        }
                        out[k] = src[c as usize];
                    }
                    *top = out;
                }
                Op::Binary(b) => {
                    let (y, x) = (st.pop().ok_or(MaterialBufferError::StackShape(0))?, st.pop().ok_or(MaterialBufferError::StackShape(1))?);
                    let f = |a: f32, b2: f32| match b {
                        BinOp::Add => a + b2,
                        BinOp::Sub => a - b2,
                        BinOp::Mul => a * b2,
                        BinOp::Max => a.max(b2),
                    };
                    if matches!(b, BinOp::Add | BinOp::Sub) {
                        inferred = true;
                    }
                    st.push([f(x[0], y[0]), f(x[1], y[1]), f(x[2], y[2]), f(x[3], y[3])]);
                }
            }
        }
        if st.len() != 1 {
            return Err(MaterialBufferError::StackShape(st.len()));
        }
        Ok((st[0], inferred))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn mi() -> MaterialInstance {
        MaterialInstance {
            name: "X".into(),
            parent: "P".into(),
            scalars: BTreeMap::from([("A".to_string(), 0.5), ("B".to_string(), 0.25)]),
            colors: BTreeMap::from([("C".to_string(), [0.1, 0.2, 0.3, 0.4])]),
            textures: BTreeMap::new(),
            shading_model: None,
        }
    }
    // vec: [C], [C.rgb,0]; scalars: A, A*-1, B, A-B  (packed in vec4 #2)
    fn spec_json(size: u32) -> String {
        let neg1: String = [-1.0f32; 4].iter().flat_map(|f| f.to_le_bytes()).map(|b| format!("{b:02x}")).collect();
        format!(
            r#"{{"constantBufferSize":{size},"vectorParameters":["C"],"scalarParameters":["A","B"],"vectorDefaults":[[9,9,9,9]],"scalarDefaults":[7,8],
            "vectorPreshaders":["040000","04000023030001 02ff"],
            "scalarPreshaders":["030000","03000002{neg1}07","030100","030000030100 06"]}}"#
        )
        .replace(' ', "")
    }

    #[test]
    fn vectors_then_packed_scalars_with_swizzle_and_arithmetic() {
        let spec = MaterialBufferSpec::from_json(&spec_json(48)).unwrap();
        let b = spec.evaluate(&mi()).unwrap();
        assert_eq!(b.words[0], [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(b.words[1], [0.1, 0.2, 0.3, 0.0]);
        assert_eq!(b.words[2], [0.5, -0.5, 0.25, 0.25]);
        assert_eq!(b.inferred.iter().copied().collect::<Vec<_>>(), vec![(2, 3)]);
    }

    #[test]
    fn parameter_missing_from_the_instance_falls_back_to_the_master_default() {
        let spec = MaterialBufferSpec::from_json(&spec_json(48)).unwrap();
        let mut m = mi();
        m.scalars.remove("B");
        m.colors.clear();
        let b = spec.evaluate(&m).unwrap();
        assert_eq!(b.words[0], [9.0; 4]);
        assert_eq!(b.words[2][2], 8.0); // B default
    }

    #[test]
    fn non_ascii_or_odd_hex_is_an_error_not_a_panic() {
        let bad = spec_json(48).replace("\"030000\"", "\"é3000\"");
        assert!(matches!(MaterialBufferSpec::from_json(&bad), Err(MaterialBufferError::Hex(_))));
    }

    #[test]
    fn defaults_must_match_parameter_lists() {
        let bad = spec_json(48).replace("\"scalarDefaults\":[7,8]", "\"scalarDefaults\":[7]");
        assert!(matches!(MaterialBufferSpec::from_json(&bad), Err(MaterialBufferError::Json(_))));
    }

    #[test]
    fn rejects_buffer_too_small_and_bad_parameter_index() {
        assert!(matches!(MaterialBufferSpec::from_json(&spec_json(32)), Err(MaterialBufferError::TooSmall(32, 3))));
        let bad = spec_json(48).replace("\"030100\"", "\"030900\"");
        let spec = MaterialBufferSpec::from_json(&bad).unwrap();
        assert!(matches!(spec.evaluate(&mi()), Err(MaterialBufferError::ParamIndex { kind: "scalar", index: 9, declared: 2 })));
    }

    #[test]
    fn real_makoto_body_material_buffer_follows_the_slot_rule() {
        let Some(pack) = crate::testutil::real_pack() else { return };
        let spec = MaterialBufferSpec::from_json(include_str!("../../../data/uniform-layouts/MM_CH_Camp_OpMk_Xrd777.material.json")).unwrap();
        assert_eq!((spec.vec4_count, spec.vector_preshaders.len(), spec.scalar_preshaders.len()), (16, 10, 16));
        let base = "Xrd777/Characters/Player/PC0051/Models/MI_PC0051_C002_00_CaBaOp";
        let m = MaterialInstance::from_json(&pack.read(&format!("{base}/shadermap.json")).unwrap(), &pack.read(&format!("{base}.json")).unwrap()).unwrap();
        let b = spec.evaluate(&m).unwrap();
        let s = |n: &str| m.scalars[n];
        // vector slots 0..4 are the parameters, 5..9 their rgb copies
        assert_eq!(b.words[2], m.colors["ShadowColor"]);
        assert_eq!(b.words[7][..3], m.colors["ShadowColor"][..3]);
        assert_eq!(b.words[7][3], 0.0);
        // scalar slots: 10 = ToonDarkness, Height, Downward, Downward*0.5 ; 11 = Sphere, Threshold, -Darkness, Softness
        assert_eq!(b.words[10], [s("ToonDarkness_TS"), s("HeightOffset_SpN"), s("DownwardVectorOffset_SpN"), s("DownwardVectorOffset_SpN") * 0.5]);
        assert_eq!(b.words[11], [s("SphereNormal_Toon"), s("ToonThreshold_TS"), -s("ToonDarkness_TS"), s("ToonSoftness_TS")]);
        assert_eq!(b.words[13][2], s("Toon2Softness_TS").max(1e-4));
        // slots the pixel shader reads that pass through the inferred Add/Sub opcodes
        assert_eq!(b.inferred.iter().copied().collect::<Vec<_>>(), vec![(12, 2), (13, 1)]);
    }
}
