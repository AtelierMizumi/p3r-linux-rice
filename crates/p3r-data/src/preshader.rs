#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    Verified,
    Inferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Max,
}

impl BinOp {
    /// Mul and Max were confirmed independently; Add and Sub are placed by opcode ordering only.
    pub fn confidence(self) -> Confidence {
        match self {
            BinOp::Mul | BinOp::Max => Confidence::Verified,
            BinOp::Add | BinOp::Sub => Confidence::Inferred,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Constant([f32; 4]),
    ScalarParam(u16),
    VectorParam(u16),
    Swizzle { count: u8, comps: [u8; 4] },
    Binary(BinOp),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("truncated preshader at offset {offset}")]
    Truncated { offset: usize },
    #[error("unknown preshader opcode 0x{byte:02X} at offset {offset}")]
    UnknownOpcode { offset: usize, byte: u8 },
}

/// Decode preshader bytes into postfix ops.
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    let mut ops = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let need = |n: usize| -> Result<&[u8], DecodeError> {
            bytes.get(start + 1..start + 1 + n).ok_or(DecodeError::Truncated { offset: start })
        };
        let (op, len) = match bytes[i] {
            0x02 => {
                let b = need(16)?;
                let mut f = [0f32; 4];
                for (k, c) in b.chunks_exact(4).enumerate() {
                    f[k] = f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                }
                (Op::Constant(f), 17)
            }
            0x03 => {
                let b = need(2)?;
                (Op::ScalarParam(u16::from_le_bytes([b[0], b[1]])), 3)
            }
            0x04 => {
                let b = need(2)?;
                (Op::VectorParam(u16::from_le_bytes([b[0], b[1]])), 3)
            }
            0x23 => {
                let b = need(5)?;
                (Op::Swizzle { count: b[0], comps: [b[1], b[2], b[3], b[4]] }, 6)
            }
            0x05 => (Op::Binary(BinOp::Add), 1),
            0x06 => (Op::Binary(BinOp::Sub), 1),
            0x07 => (Op::Binary(BinOp::Mul), 1),
            0x0B => (Op::Binary(BinOp::Max), 1),
            byte => return Err(DecodeError::UnknownOpcode { offset: start, byte }),
        };
        ops.push(op);
        i += len;
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_param() {
        assert_eq!(decode(&[0x04, 0x05, 0x00]).unwrap(), vec![Op::VectorParam(5)]);
    }
    #[test]
    fn swizzle_rgb() {
        assert_eq!(
            decode(&[0x04, 0x02, 0x00, 0x23, 0x03, 0x00, 0x01, 0x02, 0xFF]).unwrap(),
            vec![Op::VectorParam(2), Op::Swizzle { count: 3, comps: [0, 1, 2, 0xFF] }]
        );
    }
    #[test]
    fn scalar_times_constant() {
        let mut b = vec![0x03, 0x05, 0x00, 0x02];
        for f in [0.5f32, 0.0, 0.0, 0.0] {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b.push(0x07);
        assert_eq!(
            decode(&b).unwrap(),
            vec![Op::ScalarParam(5), Op::Constant([0.5, 0.0, 0.0, 0.0]), Op::Binary(BinOp::Mul)]
        );
    }
    #[test]
    fn confidence_grades() {
        assert_eq!(decode(&[0x0B]).unwrap(), vec![Op::Binary(BinOp::Max)]);
        assert_eq!(BinOp::Max.confidence(), Confidence::Verified);
        assert_eq!(BinOp::Mul.confidence(), Confidence::Verified);
        assert_eq!(decode(&[0x05]).unwrap(), vec![Op::Binary(BinOp::Add)]);
        assert_eq!(BinOp::Add.confidence(), Confidence::Inferred);
        assert_eq!(BinOp::Sub.confidence(), Confidence::Inferred);
    }
    #[test]
    fn truncated_is_error() {
        assert_eq!(decode(&[0x03, 0x05]).unwrap_err(), DecodeError::Truncated { offset: 0 });
        assert_eq!(decode(&[0x04, 0x00, 0x00, 0x02, 0x00]).unwrap_err(), DecodeError::Truncated { offset: 3 });
    }
    #[test]
    fn unknown_opcode_is_error() {
        assert_eq!(decode(&[0xEE]).unwrap_err(), DecodeError::UnknownOpcode { offset: 0, byte: 0xEE });
    }

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn golden_every_dumped_preshader_decodes() {
        let base = std::env::var("XDG_STATE_HOME")
            .unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_default()));
        let p = std::path::PathBuf::from(base).join("agent-artifacts/p3r-desktop-fresh/extract/uniform/ues.json");
        let Ok(text) = std::fs::read_to_string(&p) else {
            eprintln!("SKIPPED: {} not present", p.display());
            return;
        };
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut n = 0;
        for asset in v.as_array().unwrap() {
            for map in asset["maps"].as_array().unwrap() {
                for key in ["vectorPreshaders", "scalarPreshaders"] {
                    for h in map[key].as_array().into_iter().flatten() {
                        let Some(b) = h["bytes"].as_str() else { continue };
                        decode(&hex(b)).unwrap_or_else(|e| panic!("{} {b}: {e}", asset["asset"]));
                        n += 1;
                    }
                }
            }
        }
        assert!(n > 0);
        // MM_CH_Camp_OpMk_Astrea: the 3-byte scalar programs are the 12 plain parameters, indices 0..=11 in order.
        let mm = &v.as_array().unwrap()[0]["maps"][0]["scalarPreshaders"];
        let idx: Vec<u16> = mm
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|h| h["bytes"].as_str())
            .map(hex)
            .filter(|b| b.len() == 3)
            .map(|b| match decode(&b).unwrap()[0] {
                Op::ScalarParam(i) => i,
                ref o => panic!("{o:?}"),
            })
            .collect();
        assert_eq!(idx, (0..12).collect::<Vec<u16>>());
    }
}
