use bytemuck::{Pod, Zeroable};
use std::io::{Read, Write};
use thiserror::Error;

pub const P3RBIN_MAGIC: [u8; 4] = *b"P3RB";
pub const P3RBIN_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum P3rBinError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid p3rbin magic header")]
    BadMagic,
    #[error("unsupported p3rbin version {0}")]
    UnsupportedVersion(u32),
    #[error("invalid UTF-8 string in p3rbin: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialKind {
    CaRtOp = 0,
    CaBaOp = 1,
    CaFiOp = 2,
    CaEyOp = 3,
    OlOpCamp = 4,
}

impl MaterialKind {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::CaRtOp,
            1 => Self::CaBaOp,
            2 => Self::CaFiOp,
            3 => Self::CaEyOp,
            4 => Self::OlOpCamp,
            _ => Self::CaBaOp,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackProperty {
    Translation = 0,
    Rotation = 1,
    Scale = 2,
}

impl TrackProperty {
    pub fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::Translation,
            1 => Self::Rotation,
            2 => Self::Scale,
            _ => Self::Translation,
        }
    }

    pub fn stride(self) -> usize {
        match self {
            Self::Translation | Self::Scale => 3,
            Self::Rotation => 4,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SkinnedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoneData {
    pub name: String,
    pub parent_index: i32,
    pub rest_translation: [f32; 3],
    pub rest_rotation: [f32; 4],
    pub rest_scale: [f32; 3],
    pub inverse_bind_matrix: [f32; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmeshData {
    pub material_index: u32,
    pub first_index: u32,
    pub index_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialData {
    pub name: String,
    pub kind: MaterialKind,
    pub color_tex_name: String,
    pub light_color: [f32; 3],
    pub shadow_color: [f32; 3],
    pub fill_color: [f32; 3],
    pub line_color: [f32; 3],
    pub toon_threshold: f32,
    pub shadow_desaturation: f32,
    pub paint_intensity: f32,
    pub line_width_near: f32,
    pub line_width_far: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnimTrack {
    pub bone_index: u32,
    pub property: TrackProperty,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnimClip {
    pub name: String,
    pub duration_sec: f32,
    pub tracks: Vec<AnimTrack>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CharacterBundle {
    pub bones: Vec<BoneData>,
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u32>,
    pub submeshes: Vec<SubmeshData>,
    pub materials: Vec<MaterialData>,
    pub clips: Vec<AnimClip>,
}

fn write_u8<W: Write>(w: &mut W, v: u8) -> Result<(), P3rBinError> {
    w.write_all(&[v])?;
    Ok(())
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> Result<(), P3rBinError> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_i32<W: Write>(w: &mut W, v: i32) -> Result<(), P3rBinError> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_f32<W: Write>(w: &mut W, v: f32) -> Result<(), P3rBinError> {
    w.write_all(&v.to_le_bytes())?;
    Ok(())
}

fn write_f32s<W: Write>(w: &mut W, vals: &[f32]) -> Result<(), P3rBinError> {
    for &v in vals {
        write_f32(w, v)?;
    }
    Ok(())
}

fn write_str<W: Write>(w: &mut W, s: &str) -> Result<(), P3rBinError> {
    let bytes = s.as_bytes();
    write_u32(w, bytes.len() as u32)?;
    w.write_all(bytes)?;
    Ok(())
}

fn read_u8<R: Read>(r: &mut R) -> Result<u8, P3rBinError> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_u32<R: Read>(r: &mut R) -> Result<u32, P3rBinError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_i32<R: Read>(r: &mut R) -> Result<i32, P3rBinError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(i32::from_le_bytes(b))
}

fn read_f32<R: Read>(r: &mut R) -> Result<f32, P3rBinError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_le_bytes(b))
}

fn read_f32_array<R: Read, const N: usize>(r: &mut R) -> Result<[f32; N], P3rBinError> {
    let mut out = [0.0f32; N];
    for item in &mut out {
        *item = read_f32(r)?;
    }
    Ok(out)
}

fn read_f32_vec<R: Read>(r: &mut R, count: usize) -> Result<Vec<f32>, P3rBinError> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(read_f32(r)?);
    }
    Ok(out)
}

fn read_str<R: Read>(r: &mut R) -> Result<String, P3rBinError> {
    let len = read_u32(r)? as usize;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    Ok(String::from_utf8(buf)?)
}

struct SliceReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], P3rBinError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))?;
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, P3rBinError> {
        Ok(self.take(1)?[0])
    }

    fn read_u32(&mut self) -> Result<u32, P3rBinError> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(u32::from_le_bytes(b))
    }

    fn read_i32(&mut self) -> Result<i32, P3rBinError> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(i32::from_le_bytes(b))
    }

    fn read_f32(&mut self) -> Result<f32, P3rBinError> {
        let b: [u8; 4] = self.take(4)?.try_into().unwrap();
        Ok(f32::from_le_bytes(b))
    }

    fn read_f32_array<const N: usize>(&mut self) -> Result<[f32; N], P3rBinError> {
        let raw = self.take(N * 4)?;
        let mut out = [0.0f32; N];
        for (i, chunk) in raw.chunks_exact(4).enumerate() {
            out[i] = f32::from_le_bytes(chunk.try_into().unwrap());
        }
        Ok(out)
    }

    fn read_f32_vec(&mut self, count: usize) -> Result<Vec<f32>, P3rBinError> {
        let raw = self.take(count * 4)?;
        let mut out = vec![0.0f32; count];
        bytemuck::cast_slice_mut::<f32, u8>(&mut out).copy_from_slice(raw);
        Ok(out)
    }

    fn read_str(&mut self) -> Result<String, P3rBinError> {
        let len = self.read_u32()? as usize;
        let bytes = self.take(len)?;
        Ok(String::from_utf8(bytes.to_vec())?)
    }
}

pub fn read_p3rbin_slice(bytes: &[u8]) -> Result<CharacterBundle, P3rBinError> {
    let mut r = SliceReader::new(bytes);
    let magic = r.take(4)?;
    if magic != P3RBIN_MAGIC {
        return Err(P3rBinError::BadMagic);
    }
    let version = r.read_u32()?;
    if version != P3RBIN_VERSION {
        return Err(P3rBinError::UnsupportedVersion(version));
    }

    let bone_count = r.read_u32()? as usize;
    let vertex_count = r.read_u32()? as usize;
    let index_count = r.read_u32()? as usize;
    let submesh_count = r.read_u32()? as usize;
    let material_count = r.read_u32()? as usize;
    let clip_count = r.read_u32()? as usize;

    let mut bones = Vec::with_capacity(bone_count);
    for _ in 0..bone_count {
        bones.push(BoneData {
            name: r.read_str()?,
            parent_index: r.read_i32()?,
            rest_translation: r.read_f32_array()?,
            rest_rotation: r.read_f32_array()?,
            rest_scale: r.read_f32_array()?,
            inverse_bind_matrix: r.read_f32_array()?,
        });
    }

    let v_bytes = r.take(vertex_count * std::mem::size_of::<SkinnedVertex>())?;
    let mut vertices = vec![SkinnedVertex::zeroed(); vertex_count];
    bytemuck::cast_slice_mut::<SkinnedVertex, u8>(&mut vertices).copy_from_slice(v_bytes);

    let i_bytes = r.take(index_count * std::mem::size_of::<u32>())?;
    let mut indices = vec![0u32; index_count];
    bytemuck::cast_slice_mut::<u32, u8>(&mut indices).copy_from_slice(i_bytes);

    let mut submeshes = Vec::with_capacity(submesh_count);
    for _ in 0..submesh_count {
        submeshes.push(SubmeshData {
            material_index: r.read_u32()?,
            first_index: r.read_u32()?,
            index_count: r.read_u32()?,
        });
    }

    let mut materials = Vec::with_capacity(material_count);
    for _ in 0..material_count {
        materials.push(MaterialData {
            name: r.read_str()?,
            kind: MaterialKind::from_u8(r.read_u8()?),
            color_tex_name: r.read_str()?,
            light_color: r.read_f32_array()?,
            shadow_color: r.read_f32_array()?,
            fill_color: r.read_f32_array()?,
            line_color: r.read_f32_array()?,
            toon_threshold: r.read_f32()?,
            shadow_desaturation: r.read_f32()?,
            paint_intensity: r.read_f32()?,
            line_width_near: r.read_f32()?,
            line_width_far: r.read_f32()?,
        });
    }

    let mut clips = Vec::with_capacity(clip_count);
    for _ in 0..clip_count {
        let name = r.read_str()?;
        let duration_sec = r.read_f32()?;
        let track_count = r.read_u32()? as usize;
        let mut tracks = Vec::with_capacity(track_count);
        for _ in 0..track_count {
            let bone_index = r.read_u32()?;
            let property = TrackProperty::from_u8(r.read_u8()?);
            let key_count = r.read_u32()? as usize;
            let times = r.read_f32_vec(key_count)?;
            let values = r.read_f32_vec(key_count * property.stride())?;
            tracks.push(AnimTrack {
                bone_index,
                property,
                times,
                values,
            });
        }
        clips.push(AnimClip {
            name,
            duration_sec,
            tracks,
        });
    }

    Ok(CharacterBundle {
        bones,
        vertices,
        indices,
        submeshes,
        materials,
        clips,
    })
}

pub fn write_p3rbin<W: Write>(w: &mut W, bundle: &CharacterBundle) -> Result<(), P3rBinError> {
    w.write_all(&P3RBIN_MAGIC)?;
    write_u32(w, P3RBIN_VERSION)?;
    write_u32(w, bundle.bones.len() as u32)?;
    write_u32(w, bundle.vertices.len() as u32)?;
    write_u32(w, bundle.indices.len() as u32)?;
    write_u32(w, bundle.submeshes.len() as u32)?;
    write_u32(w, bundle.materials.len() as u32)?;
    write_u32(w, bundle.clips.len() as u32)?;

    for bone in &bundle.bones {
        write_str(w, &bone.name)?;
        write_i32(w, bone.parent_index)?;
        write_f32s(w, &bone.rest_translation)?;
        write_f32s(w, &bone.rest_rotation)?;
        write_f32s(w, &bone.rest_scale)?;
        write_f32s(w, &bone.inverse_bind_matrix)?;
    }

    w.write_all(bytemuck::cast_slice(&bundle.vertices))?;
    w.write_all(bytemuck::cast_slice(&bundle.indices))?;

    for sm in &bundle.submeshes {
        write_u32(w, sm.material_index)?;
        write_u32(w, sm.first_index)?;
        write_u32(w, sm.index_count)?;
    }

    for mat in &bundle.materials {
        write_str(w, &mat.name)?;
        write_u8(w, mat.kind as u8)?;
        write_str(w, &mat.color_tex_name)?;
        write_f32s(w, &mat.light_color)?;
        write_f32s(w, &mat.shadow_color)?;
        write_f32s(w, &mat.fill_color)?;
        write_f32s(w, &mat.line_color)?;
        write_f32(w, mat.toon_threshold)?;
        write_f32(w, mat.shadow_desaturation)?;
        write_f32(w, mat.paint_intensity)?;
        write_f32(w, mat.line_width_near)?;
        write_f32(w, mat.line_width_far)?;
    }

    for clip in &bundle.clips {
        write_str(w, &clip.name)?;
        write_f32(w, clip.duration_sec)?;
        write_u32(w, clip.tracks.len() as u32)?;
        for track in &clip.tracks {
            write_u32(w, track.bone_index)?;
            write_u8(w, track.property as u8)?;
            write_u32(w, track.times.len() as u32)?;
            write_f32s(w, &track.times)?;
            write_f32s(w, &track.values)?;
        }
    }

    Ok(())
}

pub fn read_p3rbin<R: Read>(r: &mut R) -> Result<CharacterBundle, P3rBinError> {
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic)?;
    if magic != P3RBIN_MAGIC {
        return Err(P3rBinError::BadMagic);
    }
    let version = read_u32(r)?;
    if version != P3RBIN_VERSION {
        return Err(P3rBinError::UnsupportedVersion(version));
    }

    let bone_count = read_u32(r)? as usize;
    let vertex_count = read_u32(r)? as usize;
    let index_count = read_u32(r)? as usize;
    let submesh_count = read_u32(r)? as usize;
    let material_count = read_u32(r)? as usize;
    let clip_count = read_u32(r)? as usize;

    let mut bones = Vec::with_capacity(bone_count);
    for _ in 0..bone_count {
        bones.push(BoneData {
            name: read_str(r)?,
            parent_index: read_i32(r)?,
            rest_translation: read_f32_array(r)?,
            rest_rotation: read_f32_array(r)?,
            rest_scale: read_f32_array(r)?,
            inverse_bind_matrix: read_f32_array(r)?,
        });
    }

    let mut vertices = vec![SkinnedVertex::zeroed(); vertex_count];
    r.read_exact(bytemuck::cast_slice_mut(&mut vertices))?;

    let mut indices = vec![0u32; index_count];
    r.read_exact(bytemuck::cast_slice_mut(&mut indices))?;

    let mut submeshes = Vec::with_capacity(submesh_count);
    for _ in 0..submesh_count {
        submeshes.push(SubmeshData {
            material_index: read_u32(r)?,
            first_index: read_u32(r)?,
            index_count: read_u32(r)?,
        });
    }

    let mut materials = Vec::with_capacity(material_count);
    for _ in 0..material_count {
        materials.push(MaterialData {
            name: read_str(r)?,
            kind: MaterialKind::from_u8(read_u8(r)?),
            color_tex_name: read_str(r)?,
            light_color: read_f32_array(r)?,
            shadow_color: read_f32_array(r)?,
            fill_color: read_f32_array(r)?,
            line_color: read_f32_array(r)?,
            toon_threshold: read_f32(r)?,
            shadow_desaturation: read_f32(r)?,
            paint_intensity: read_f32(r)?,
            line_width_near: read_f32(r)?,
            line_width_far: read_f32(r)?,
        });
    }

    let mut clips = Vec::with_capacity(clip_count);
    for _ in 0..clip_count {
        let name = read_str(r)?;
        let duration_sec = read_f32(r)?;
        let track_count = read_u32(r)? as usize;
        let mut tracks = Vec::with_capacity(track_count);
        for _ in 0..track_count {
            let bone_index = read_u32(r)?;
            let property = TrackProperty::from_u8(read_u8(r)?);
            let key_count = read_u32(r)? as usize;
            let times = read_f32_vec(r, key_count)?;
            let values = read_f32_vec(r, key_count * property.stride())?;
            tracks.push(AnimTrack {
                bone_index,
                property,
                times,
                values,
            });
        }
        clips.push(AnimClip {
            name,
            duration_sec,
            tracks,
        });
    }

    Ok(CharacterBundle {
        bones,
        vertices,
        indices,
        submeshes,
        materials,
        clips,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_p3rbin_bundle() {
        let bundle = CharacterBundle {
            bones: vec![
                BoneData {
                    name: "Root".to_string(),
                    parent_index: -1,
                    rest_translation: [0.0, 0.0, 0.0],
                    rest_rotation: [0.0, 0.0, 0.0, 1.0],
                    rest_scale: [1.0, 1.0, 1.0],
                    inverse_bind_matrix: glam::Mat4::IDENTITY.to_cols_array(),
                },
                BoneData {
                    name: "Jnt_C_Head_00".to_string(),
                    parent_index: 0,
                    rest_translation: [0.0, 1.45, 0.0],
                    rest_rotation: [0.0, 0.1, 0.0, 0.995],
                    rest_scale: [1.0, 1.0, 1.0],
                    inverse_bind_matrix: glam::Mat4::from_translation(glam::vec3(0.0, -1.45, 0.0))
                        .to_cols_array(),
                },
            ],
            vertices: vec![SkinnedVertex {
                position: [0.1, 1.2, -0.3],
                normal: [0.0, 0.0, 1.0],
                uv: [0.5, 0.25],
                joints: [1, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
            }],
            indices: vec![0, 0, 0],
            submeshes: vec![SubmeshData {
                material_index: 0,
                first_index: 0,
                index_count: 3,
            }],
            materials: vec![MaterialData {
                name: "MI_PC0051_C002_00_CaRtOp".to_string(),
                kind: MaterialKind::CaRtOp,
                color_tex_name: "T_PC0051_C002_00_Col.ktx2".to_string(),
                light_color: [1.0, 1.0, 1.0],
                shadow_color: [0.5, 0.6, 0.9],
                fill_color: [0.0, 0.0, 0.0],
                line_color: [0.004, 0.01, 0.036],
                toon_threshold: -0.2,
                shadow_desaturation: 0.5,
                paint_intensity: 0.25,
                line_width_near: 0.05,
                line_width_far: 0.65,
            }],
            clips: vec![AnimClip {
                name: "CampTopLoop".to_string(),
                duration_sec: 6.6666665,
                tracks: vec![AnimTrack {
                    bone_index: 0,
                    property: TrackProperty::Translation,
                    times: vec![0.0, 1.0],
                    values: vec![0.2, -0.8, -1.0, 0.21, -0.8, -1.0],
                }],
            }],
        };

        let mut buf = Vec::new();
        write_p3rbin(&mut buf, &bundle).expect("write_p3rbin failed");
        let mut cursor = std::io::Cursor::new(&buf);
        let decoded = read_p3rbin(&mut cursor).expect("read_p3rbin failed");
        assert_eq!(decoded, bundle);

        let decoded_slice = read_p3rbin_slice(&buf).expect("read_p3rbin_slice failed");
        assert_eq!(decoded_slice, bundle);
    }
}
