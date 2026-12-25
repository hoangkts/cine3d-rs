use cine3d_schema::{
    AnimationClipSpec, ClipInterpolation, JointKeyframeSpec, MorphKeyframeSpec, RigJointSpec,
    RigSpecV2, RigidPoseKeyframe,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const GLB_VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_BIN: u32 = 0x004E_4942; // "BIN\0"

const COMP_BYTE: u32 = 5120;
const COMP_UNSIGNED_BYTE: u32 = 5121;
const COMP_SHORT: u32 = 5122;
const COMP_UNSIGNED_SHORT: u32 = 5123;
const COMP_UNSIGNED_INT: u32 = 5125;
const COMP_FLOAT: u32 = 5126;

const TARGET_ARRAY_BUFFER: u32 = 34962;
const TARGET_ELEMENT_ARRAY_BUFFER: u32 = 34963;

/// Structured error returned by GLB I/O and [`PoseSampler`] without silently dropping skinning or morphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PoseError {
    InvalidGlb(String),
    UnsupportedRigFeature {
        feature: String,
        detail: String,
        remediation: String,
    },
    InvalidPoseInput(String),
    Io(String),
}

impl fmt::Display for PoseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PoseError::InvalidGlb(msg) => write!(f, "Invalid GLB 2.0 document: {msg}"),
            PoseError::UnsupportedRigFeature {
                feature,
                detail,
                remediation,
            } => write!(
                f,
                "Unsupported rig feature '{feature}': {detail} (remediation: {remediation})"
            ),
            PoseError::InvalidPoseInput(msg) => write!(f, "Invalid pose/clip input: {msg}"),
            PoseError::Io(msg) => write!(f, "GLB I/O error: {msg}"),
        }
    }
}

impl std::error::Error for PoseError {}

#[derive(Debug, Clone)]
pub struct GlbMorphTarget {
    pub name: Option<String>,
    pub position_deltas: Vec<[f32; 3]>,
    pub normal_deltas: Option<Vec<[f32; 3]>>,
    pub tangent_deltas: Option<Vec<[f32; 3]>>,
}

#[derive(Debug, Clone)]
pub struct GlbMaterial {
    pub name: Option<String>,
    pub base_color_factor: [f32; 4],
    pub metallic_factor: f32,
    pub roughness_factor: f32,
}

impl Default for GlbMaterial {
    fn default() -> Self {
        Self {
            name: None,
            base_color_factor: [1.0, 1.0, 1.0, 1.0],
            metallic_factor: 0.0,
            roughness_factor: 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlbMeshPrimitive {
    pub name: Option<String>,
    pub node_name: Option<String>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub texcoords0: Vec<[f32; 2]>,
    pub tangents: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub joints0: Option<Vec<[u16; 4]>>,
    pub weights0: Option<Vec<[f32; 4]>>,
    pub morph_targets: Vec<GlbMorphTarget>,
    pub material_index: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct GlbMeshData {
    pub primitives: Vec<GlbMeshPrimitive>,
    pub materials: Vec<GlbMaterial>,
    pub rig: Option<RigSpecV2>,
    pub morph_target_names: Vec<String>,
    pub unsupported_features: Vec<String>,
}

/// Pure-Rust GLB 2.0 document holding parsed geometry, materials, optional skin/morphs, and serializer.
#[derive(Debug, Clone, Default)]
pub struct GlbDocument {
    pub mesh_data: GlbMeshData,
}

impl GlbDocument {
    pub fn from_glb_file(path: &Path) -> Result<Self, PoseError> {
        let bytes = fs::read(path)
            .map_err(|e| PoseError::Io(format!("Failed to read '{}': {e}", path.display())))?;
        Self::from_glb_bytes(&bytes)
    }

    pub fn from_glb_bytes(bytes: &[u8]) -> Result<Self, PoseError> {
        if bytes.len() < 12 {
            return Err(PoseError::InvalidGlb("File shorter than 12-byte GLB header".into()));
        }
        let magic = read_u32_le(bytes, 0)?;
        let version = read_u32_le(bytes, 4)?;
        let total_len = read_u32_le(bytes, 8)? as usize;
        if magic != GLB_MAGIC {
            return Err(PoseError::InvalidGlb(format!("Bad GLB magic 0x{magic:08x}")));
        }
        if version != GLB_VERSION {
            return Err(PoseError::InvalidGlb(format!(
                "Unsupported GLB version {version}; expected 2"
            )));
        }
        if total_len > bytes.len() || total_len < 12 {
            return Err(PoseError::InvalidGlb(format!(
                "Declared GLB length {total_len} exceeds buffer length {}",
                bytes.len()
            )));
        }

        let mut offset = 12usize;
        let mut json_slice: Option<&[u8]> = None;
        let mut bin_slice: Option<&[u8]> = None;
        while offset + 8 <= total_len {
            let chunk_len = read_u32_le(bytes, offset)? as usize;
            let chunk_type = read_u32_le(bytes, offset + 4)?;
            let data_start = offset + 8;
            let data_end = data_start
                .checked_add(chunk_len)
                .ok_or_else(|| PoseError::InvalidGlb("Chunk length overflow".into()))?;
            if data_end > total_len {
                return Err(PoseError::InvalidGlb("Chunk extends past GLB end".into()));
            }
            let payload = &bytes[data_start..data_end];
            if chunk_type == CHUNK_JSON && json_slice.is_none() {
                json_slice = Some(payload);
            } else if chunk_type == CHUNK_BIN && bin_slice.is_none() {
                bin_slice = Some(payload);
            }
            offset = data_end;
        }

        let json_raw = json_slice
            .ok_or_else(|| PoseError::InvalidGlb("Missing JSON chunk in GLB".into()))?;
        let root: Value = serde_json::from_slice(json_raw)
            .map_err(|e| PoseError::InvalidGlb(format!("Malformed glTF JSON chunk: {e}")))?;
        let bin = bin_slice.unwrap_or(&[]);

        let mut unsupported_features = Vec::new();
        if let Some(exts) = root.get("extensionsRequired").and_then(|v| v.as_array()) {
            for ext in exts {
                if let Some(name) = ext.as_str() {
                    unsupported_features.push(format!("extension:{name}"));
                }
            }
        }

        let materials = parse_materials(&root);
        let rig = parse_rig_from_gltf(&root, bin, &mut unsupported_features)?;

        let mut node_to_mesh: BTreeMap<usize, String> = BTreeMap::new();
        if let Some(nodes) = root.get("nodes").and_then(|v| v.as_array()) {
            for node in nodes {
                if let Some(mesh_idx) = node.get("mesh").and_then(|v| v.as_u64()) {
                    if let Some(name) = node.get("name").and_then(|v| v.as_str()) {
                        node_to_mesh.insert(mesh_idx as usize, name.to_string());
                    }
                }
            }
        }

        let meshes = root
            .get("meshes")
            .and_then(|v| v.as_array())
            .ok_or_else(|| PoseError::InvalidGlb("glTF JSON has no 'meshes' array".into()))?;

        let mut primitives = Vec::new();
        let mut morph_target_names = Vec::new();

        for (mesh_idx, mesh) in meshes.iter().enumerate() {
            let mesh_name = mesh
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let node_name = node_to_mesh.get(&mesh_idx).cloned();
            let mesh_target_names: Vec<String> = mesh
                .get("extras")
                .and_then(|e| e.get("targetNames"))
                .and_then(|t| t.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let prims = mesh
                .get("primitives")
                .and_then(|v| v.as_array())
                .ok_or_else(|| PoseError::InvalidGlb("Mesh missing 'primitives'".into()))?;

            for prim in prims {
                let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
                if mode != 4 {
                    return Err(PoseError::UnsupportedRigFeature {
                        feature: format!("primitive_mode_{mode}"),
                        detail: format!("Jolteon requires TRIANGLES (mode 4), got mode {mode}"),
                        remediation: "Triangulate mesh primitives to glTF mode 4 (TRIANGLES)."
                            .to_string(),
                    });
                }

                let attrs = prim
                    .get("attributes")
                    .and_then(|v| v.as_object())
                    .ok_or_else(|| PoseError::InvalidGlb("Primitive missing 'attributes'".into()))?;

                if attrs.contains_key("JOINTS_1") || attrs.contains_key("WEIGHTS_1") {
                    unsupported_features.push("skin_over_4_influences".to_string());
                }

                let pos_acc = attrs
                    .get("POSITION")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| PoseError::InvalidGlb("Primitive missing POSITION".into()))?
                    as usize;
                let positions = read_vec3_f32(&root, bin, pos_acc)?;
                let vcount = positions.len();

                let indices = match prim.get("indices").and_then(|v| v.as_u64()) {
                    Some(idx_acc) => read_indices_u32(&root, bin, idx_acc as usize)?,
                    None => (0..vcount as u32).collect(),
                };

                let normals = match attrs.get("NORMAL").and_then(|v| v.as_u64()) {
                    Some(acc) => read_vec3_f32(&root, bin, acc as usize)?,
                    None => compute_vertex_normals(&positions, &indices),
                };

                let texcoords0 = match attrs.get("TEXCOORD_0").and_then(|v| v.as_u64()) {
                    Some(acc) => read_vec2_f32(&root, bin, acc as usize)?,
                    None => vec![[0.0, 0.0]; vcount],
                };

                let tangents = match attrs.get("TANGENT").and_then(|v| v.as_u64()) {
                    Some(acc) => read_vec4_f32(&root, bin, acc as usize)?,
                    None => compute_vertex_tangents(&positions, &normals, &texcoords0, &indices),
                };

                let joints0 = match attrs.get("JOINTS_0").and_then(|v| v.as_u64()) {
                    Some(acc) => Some(read_joints_u16(&root, bin, acc as usize)?),
                    None => None,
                };

                let weights0 = match attrs.get("WEIGHTS_0").and_then(|v| v.as_u64()) {
                    Some(acc) => Some(read_weights_f32(&root, bin, acc as usize)?),
                    None => None,
                };

                let mut morph_targets = Vec::new();
                if let Some(targets) = prim.get("targets").and_then(|v| v.as_array()) {
                    for (t_idx, t_obj) in targets.iter().enumerate() {
                        let t_name = mesh_target_names.get(t_idx).cloned();
                        if let Some(ref name) = t_name {
                            if !morph_target_names.contains(name) {
                                morph_target_names.push(name.clone());
                            }
                        }
                        let pos_deltas = match t_obj.get("POSITION").and_then(|v| v.as_u64()) {
                            Some(acc) => read_vec3_f32(&root, bin, acc as usize)?,
                            None => vec![[0.0, 0.0, 0.0]; vcount],
                        };
                        let normal_deltas = match t_obj.get("NORMAL").and_then(|v| v.as_u64()) {
                            Some(acc) => Some(read_vec3_f32(&root, bin, acc as usize)?),
                            None => None,
                        };
                        let tangent_deltas = match t_obj.get("TANGENT").and_then(|v| v.as_u64()) {
                            Some(acc) => Some(read_vec3_f32(&root, bin, acc as usize)?),
                            None => None,
                        };
                        morph_targets.push(GlbMorphTarget {
                            name: t_name,
                            position_deltas: pos_deltas,
                            normal_deltas,
                            tangent_deltas,
                        });
                    }
                }

                let material_index = prim
                    .get("material")
                    .and_then(|v| v.as_u64())
                    .map(|m| m as usize);

                primitives.push(GlbMeshPrimitive {
                    name: mesh_name.clone(),
                    node_name: node_name.clone(),
                    positions,
                    normals,
                    texcoords0,
                    tangents,
                    indices,
                    joints0,
                    weights0,
                    morph_targets,
                    material_index,
                });
            }
        }

        if let Some(anims) = root.get("animations").and_then(|v| v.as_array()) {
            for anim in anims {
                if let Some(samplers) = anim.get("samplers").and_then(|v| v.as_array()) {
                    for s in samplers {
                        if let Some(interp) = s.get("interpolation").and_then(|v| v.as_str()) {
                            if interp == "CUBICSPLINE" {
                                unsupported_features.push("animation_cubicspline".to_string());
                            }
                        }
                    }
                }
            }
        }

        Ok(Self {
            mesh_data: GlbMeshData {
                primitives,
                materials,
                rig,
                morph_target_names,
                unsupported_features,
            },
        })
    }

    /// Serialize this document as a clean static GLB 2.0 binary (no skins/morphs, all float32 attrs).
    pub fn to_static_glb_bytes(&self) -> Result<Vec<u8>, PoseError> {
        self.to_glb_bytes_internal(false)
    }

    /// Serialize this document including optional `JOINTS_0`, `WEIGHTS_0`, `targets`, and `skins` (useful for fixtures/tests).
    pub fn to_rigged_glb_bytes(&self) -> Result<Vec<u8>, PoseError> {
        self.to_glb_bytes_internal(true)
    }

    pub fn write_static_glb(&self, path: &Path) -> Result<(), PoseError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                PoseError::Io(format!(
                    "Failed to create directory '{}': {e}",
                    parent.display()
                ))
            })?;
        }
        let bytes = self.to_static_glb_bytes()?;
        fs::write(path, bytes)
            .map_err(|e| PoseError::Io(format!("Failed to write '{}': {e}", path.display())))
    }

    fn to_glb_bytes_internal(&self, include_rig_and_morphs: bool) -> Result<Vec<u8>, PoseError> {
        if self.mesh_data.primitives.is_empty() {
            return Err(PoseError::InvalidGlb(
                "Cannot serialize GLB with zero mesh primitives".into(),
            ));
        }

        let mut bin = Vec::<u8>::new();
        let mut buffer_views = Vec::<Value>::new();
        let mut accessors = Vec::<Value>::new();
        let mut meshes_json = Vec::<Value>::new();
        let mut nodes_json = Vec::<Value>::new();
        let mut scene_nodes = Vec::<usize>::new();

        let materials_json: Vec<Value> = if self.mesh_data.materials.is_empty() {
            vec![json!({
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.5
                }
            })]
        } else {
            self.mesh_data
                .materials
                .iter()
                .map(|m| {
                    let mut obj = json!({
                        "pbrMetallicRoughness": {
                            "baseColorFactor": m.base_color_factor,
                            "metallicFactor": m.metallic_factor,
                            "roughnessFactor": m.roughness_factor
                        }
                    });
                    if let Some(name) = &m.name {
                        obj["name"] = json!(name);
                    }
                    obj
                })
                .collect()
        };

        let mut has_skin_binding = false;
        for (idx, prim) in self.mesh_data.primitives.iter().enumerate() {
            let n = prim.positions.len();
            if n == 0 {
                return Err(PoseError::InvalidGlb(format!(
                    "Primitive {idx} has zero vertices"
                )));
            }
            if prim.normals.len() != n || prim.texcoords0.len() != n || prim.tangents.len() != n {
                return Err(PoseError::InvalidGlb(format!(
                    "Primitive {idx} vertex attribute lengths do not match POSITION ({n})"
                )));
            }

            let (min_p, max_p) = compute_min_max(&prim.positions);
            let pos_acc = push_vec3_f32_accessor(
                &mut bin,
                &mut buffer_views,
                &mut accessors,
                &prim.positions,
                Some((min_p, max_p)),
            );
            let norm_acc = push_vec3_f32_accessor(
                &mut bin,
                &mut buffer_views,
                &mut accessors,
                &prim.normals,
                None,
            );
            let uv_acc =
                push_vec2_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &prim.texcoords0);
            let tan_acc =
                push_vec4_f32_accessor(&mut bin, &mut buffer_views, &mut accessors, &prim.tangents);
            let idx_acc =
                push_indices_u32_accessor(&mut bin, &mut buffer_views, &mut accessors, &prim.indices);

            let mut attrs = serde_json::Map::new();
            attrs.insert("POSITION".into(), json!(pos_acc));
            attrs.insert("NORMAL".into(), json!(norm_acc));
            attrs.insert("TEXCOORD_0".into(), json!(uv_acc));
            attrs.insert("TANGENT".into(), json!(tan_acc));

            let mut prim_targets = Vec::<Value>::new();
            let mut target_names = Vec::<String>::new();

            if include_rig_and_morphs {
                if let (Some(joints), Some(weights)) = (&prim.joints0, &prim.weights0) {
                    if joints.len() == n && weights.len() == n {
                        let j_acc = push_joints_u16_accessor(
                            &mut bin,
                            &mut buffer_views,
                            &mut accessors,
                            joints,
                        );
                        let w_acc = push_vec4_f32_accessor(
                            &mut bin,
                            &mut buffer_views,
                            &mut accessors,
                            weights,
                        );
                        attrs.insert("JOINTS_0".into(), json!(j_acc));
                        attrs.insert("WEIGHTS_0".into(), json!(w_acc));
                        has_skin_binding = true;
                    }
                }
                for (t_i, mt) in prim.morph_targets.iter().enumerate() {
                    let mut t_map = serde_json::Map::new();
                    let (tmin, tmax) = compute_min_max(&mt.position_deltas);
                    let pd_acc = push_vec3_f32_accessor(
                        &mut bin,
                        &mut buffer_views,
                        &mut accessors,
                        &mt.position_deltas,
                        Some((tmin, tmax)),
                    );
                    t_map.insert("POSITION".into(), json!(pd_acc));
                    if let Some(nd) = &mt.normal_deltas {
                        let nd_acc = push_vec3_f32_accessor(
                            &mut bin,
                            &mut buffer_views,
                            &mut accessors,
                            nd,
                            None,
                        );
                        t_map.insert("NORMAL".into(), json!(nd_acc));
                    }
                    if let Some(td) = &mt.tangent_deltas {
                        let td_acc = push_vec3_f32_accessor(
                            &mut bin,
                            &mut buffer_views,
                            &mut accessors,
                            td,
                            None,
                        );
                        t_map.insert("TANGENT".into(), json!(td_acc));
                    }
                    prim_targets.push(Value::Object(t_map));
                    target_names.push(
                        mt.name
                            .clone()
                            .unwrap_or_else(|| format!("morph_{t_i}")),
                    );
                }
            }

            let mat_idx = prim
                .material_index
                .filter(|&m| m < materials_json.len())
                .unwrap_or(0);

            let mut prim_json = json!({
                "attributes": Value::Object(attrs),
                "indices": idx_acc,
                "mode": 4,
                "material": mat_idx,
            });
            if !prim_targets.is_empty() {
                prim_json["targets"] = Value::Array(prim_targets);
            }

            let mut mesh_json = json!({
                "primitives": [prim_json]
            });
            if let Some(name) = &prim.name {
                mesh_json["name"] = json!(name);
            }
            if !target_names.is_empty() {
                mesh_json["extras"] = json!({ "targetNames": target_names });
            }
            meshes_json.push(mesh_json);

            let mut node_json = json!({
                "mesh": idx
            });
            if let Some(name) = prim.node_name.as_ref().or(prim.name.as_ref()) {
                node_json["name"] = json!(name);
            }
            if include_rig_and_morphs && has_skin_binding && self.mesh_data.rig.is_some() {
                node_json["skin"] = json!(0);
            }
            scene_nodes.push(nodes_json.len());
            nodes_json.push(node_json);
        }

        let mut skins_json = Vec::<Value>::new();
        if include_rig_and_morphs && has_skin_binding {
            if let Some(rig) = &self.mesh_data.rig {
                if !rig.joints.is_empty() {
                    let joint_base = nodes_json.len();
                    let mut children_by_parent: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                    for (j_idx, j) in rig.joints.iter().enumerate() {
                        if let Some(p) = j.parent {
                            children_by_parent
                                .entry(p)
                                .or_default()
                                .push(joint_base + j_idx);
                        }
                    }
                    let mut ibm_data = Vec::<[f32; 16]>::with_capacity(rig.joints.len());
                    let world_rest = compute_joint_world_matrices(&rig.joints, None)?;
                    for (j_idx, j) in rig.joints.iter().enumerate() {
                        let ibm = j.inverse_bind_matrix.unwrap_or_else(|| {
                            mat4_inverse(&world_rest[j_idx]).unwrap_or(MAT4_IDENTITY)
                        });
                        ibm_data.push(ibm);

                        let mut j_node = json!({
                            "name": j.name,
                            "translation": j.rest_translation,
                            "rotation": j.rest_rotation_quat,
                            "scale": j.rest_scale,
                        });
                        if let Some(ch) = children_by_parent.get(&j_idx) {
                            j_node["children"] = json!(ch);
                        }
                        if j.parent.is_none() {
                            scene_nodes.push(nodes_json.len());
                        }
                        nodes_json.push(j_node);
                    }
                    let ibm_acc = push_mat4_f32_accessor(
                        &mut bin,
                        &mut buffer_views,
                        &mut accessors,
                        &ibm_data,
                    );
                    let joint_node_indices: Vec<usize> =
                        (0..rig.joints.len()).map(|i| joint_base + i).collect();
                    skins_json.push(json!({
                        "inverseBindMatrices": ibm_acc,
                        "joints": joint_node_indices,
                    }));
                }
            }
        }

        while bin.len() % 4 != 0 {
            bin.push(0);
        }

        let mut gltf = json!({
            "asset": {
                "version": "2.0",
                "generator": "cine3d-engine/pose"
            },
            "scene": 0,
            "scenes": [{ "nodes": scene_nodes }],
            "nodes": nodes_json,
            "meshes": meshes_json,
            "materials": materials_json,
            "accessors": accessors,
            "bufferViews": buffer_views,
            "buffers": [{ "byteLength": bin.len() }]
        });
        if !skins_json.is_empty() {
            gltf["skins"] = Value::Array(skins_json);
        }

        let mut json_bytes = serde_json::to_vec(&gltf)
            .map_err(|e| PoseError::InvalidGlb(format!("JSON encode failed: {e}")))?;
        while json_bytes.len() % 4 != 0 {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&GLB_MAGIC.to_le_bytes());
        out.extend_from_slice(&GLB_VERSION.to_le_bytes());
        out.extend_from_slice(&(total_len as u32).to_le_bytes());

        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
        out.extend_from_slice(&json_bytes);

        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&bin);

        Ok(out)
    }
}

/// Deterministic fractional-second pose sampler (morphs -> LBS -> rigid pose -> recompute normals/tangents).
pub struct PoseSampler;

impl PoseSampler {
    /// Compute exact clip timestamp in seconds for a shot-local frame (`local_frame / fps`).
    pub fn clip_time_sec(local_frame: u32, fps: u32) -> f64 {
        if fps == 0 {
            0.0
        } else {
            (local_frame as f64) / (fps as f64)
        }
    }

    /// Validate that neither the GLB document, rig, nor clip rely on unsupported features.
    pub fn check_supported(
        doc: &GlbDocument,
        rig: Option<&RigSpecV2>,
        clip: Option<&AnimationClipSpec>,
    ) -> Result<(), PoseError> {
        if let Some(feat) = doc.mesh_data.unsupported_features.first() {
            return Err(PoseError::UnsupportedRigFeature {
                feature: feat.clone(),
                detail: "Source GLB contains a feature unsupported by PoseSampler".to_string(),
                remediation: "Export mesh with <= 4 joint influences, linear/step keyframes, and standard glTF 2.0 float32 buffers.".to_string(),
            });
        }
        if let Some(r) = rig {
            if r.max_influences > 4 {
                return Err(PoseError::UnsupportedRigFeature {
                    feature: format!("max_influences_{}", r.max_influences),
                    detail: format!("PoseSampler supports up to 4 skin influences per vertex, got {}", r.max_influences),
                    remediation: "Limit skin weights to 4 bone influences per vertex before export.".to_string(),
                });
            }
            if let Some(feat) = r.unsupported_features.first() {
                return Err(PoseError::UnsupportedRigFeature {
                    feature: feat.clone(),
                    detail: format!("Rig declares unsupported feature '{feat}'"),
                    remediation: "Bake unsupported constraints/dual-quaternion/cloth into linear-blend skinning + morph channels.".to_string(),
                });
            }
        }
        if let Some(c) = clip {
            if let Some(chan) = c.unsupported_channels.first() {
                return Err(PoseError::UnsupportedRigFeature {
                    feature: chan.clone(),
                    detail: format!("Animation clip '{}' uses unsupported channel '{chan}'", c.name),
                    remediation: "Convert animation channel to TRS joint tracks or scalar morph tracks.".to_string(),
                });
            }
        }
        Ok(())
    }

    /// Sample morph target weights at `time_sec` in the order of `morph_names`.
    pub fn sample_morph_weights(
        morph_names: &[String],
        clip: Option<&AnimationClipSpec>,
        time_sec: f64,
    ) -> Result<Vec<f32>, PoseError> {
        let mut weights = vec![0.0_f32; morph_names.len()];
        let Some(clip) = clip else {
            return Ok(weights);
        };
        let t = effective_clip_time(clip, time_sec);
        for track in &clip.morph_tracks {
            if let Some(idx) = morph_names.iter().position(|n| n == &track.target_name) {
                weights[idx] = eval_morph_keyframes(&track.keyframes, track.interpolation, t);
            }
        }
        Ok(weights)
    }

    /// Sample skinning matrices (`M_world * inverse_bind_matrix`) per joint at `time_sec`.
    pub fn sample_skin_matrices(
        rig: &RigSpecV2,
        clip: Option<&AnimationClipSpec>,
        time_sec: f64,
    ) -> Result<Vec<[f32; 16]>, PoseError> {
        if rig.joints.is_empty() {
            return Ok(Vec::new());
        }
        let world_rest = compute_joint_world_matrices(&rig.joints, None)?;
        let mut locals = Vec::with_capacity(rig.joints.len());
        let t = clip.map(|c| effective_clip_time(c, time_sec)).unwrap_or(0.0);

        for joint in &rig.joints {
            let mut tr = joint.rest_translation;
            let mut rot = normalize_quat(joint.rest_rotation_quat);
            let mut sc = joint.rest_scale;

            if let Some(c) = clip {
                if let Some(track) = c.joint_tracks.iter().find(|jt| jt.joint_name == joint.name) {
                    if !track.keyframes.is_empty() {
                        let (kt, kr, ks) = eval_joint_keyframes(
                            &track.keyframes,
                            track.interpolation,
                            t,
                            tr,
                            rot,
                            sc,
                        );
                        tr = kt;
                        rot = kr;
                        sc = ks;
                    }
                }
            }
            locals.push(mat4_from_trs(tr, rot, sc));
        }

        let world_posed = compute_joint_world_matrices(&rig.joints, Some(&locals))?;
        let mut skin = Vec::with_capacity(rig.joints.len());
        for (i, j) in rig.joints.iter().enumerate() {
            let ibm = j.inverse_bind_matrix.unwrap_or_else(|| {
                mat4_inverse(&world_rest[i]).unwrap_or(MAT4_IDENTITY)
            });
            skin.push(mat4_mul(&world_posed[i], &ibm));
        }
        Ok(skin)
    }

    /// Sample a rigid pose transform matrix at `time_sec` (interpolating keyframes linearly / SLERP).
    pub fn sample_rigid_pose(
        poses: &[RigidPoseKeyframe],
        node_name: Option<&str>,
        time_sec: f64,
        fps: u32,
    ) -> [f32; 16] {
        let matching: Vec<(f64, &RigidPoseKeyframe)> = poses
            .iter()
            .filter(|p| match (&p.node, node_name) {
                (None, _) => true,
                (Some(pn), Some(nn)) => pn == nn,
                (Some(_), None) => false,
            })
            .map(|p| {
                let t = p.time_sec.unwrap_or_else(|| {
                    let f = p.frame.unwrap_or(0);
                    Self::clip_time_sec(f, fps.max(1))
                });
                (t, p)
            })
            .collect();

        if matching.is_empty() {
            return MAT4_IDENTITY;
        }
        let mut sorted = matching;
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

        if time_sec <= sorted[0].0 || sorted.len() == 1 {
            let p = sorted[0].1;
            return mat4_from_trs(p.translation, pose_quat(p), p.scale);
        }
        let last = sorted.len() - 1;
        if time_sec >= sorted[last].0 {
            let p = sorted[last].1;
            return mat4_from_trs(p.translation, pose_quat(p), p.scale);
        }

        for w in sorted.windows(2) {
            let (t0, p0) = w[0];
            let (t1, p1) = w[1];
            if time_sec >= t0 && time_sec <= t1 {
                let alpha = if (t1 - t0).abs() > 1e-12 {
                    ((time_sec - t0) / (t1 - t0)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let tr = lerp_vec3(p0.translation, p1.translation, alpha);
                let rot = slerp_quat(pose_quat(p0), pose_quat(p1), alpha);
                let sc = lerp_vec3(p0.scale, p1.scale, alpha);
                return mat4_from_trs(tr, rot, sc);
            }
        }
        MAT4_IDENTITY
    }

    /// Produce a clean static posed [`GlbDocument`] at `time_sec`:
    /// 1. Applies morph targets first
    /// 2. Applies linear-blend skinning (LBS)
    /// 3. Applies external rigid pose keyframes
    /// 4. Recomputes unit float32 `NORMAL` and `TANGENT`
    /// 5. Strips rig/skin/morph data so Jolteon sees a clean static float32 GLB
    pub fn sample_posed_document(
        source: &GlbDocument,
        rig_override: Option<&RigSpecV2>,
        clip: Option<&AnimationClipSpec>,
        rigid_poses: &[RigidPoseKeyframe],
        time_sec: f64,
        fps: u32,
    ) -> Result<GlbDocument, PoseError> {
        let effective_rig = rig_override.or(source.mesh_data.rig.as_ref());
        Self::check_supported(source, effective_rig, clip)?;

        let has_skin_verts = source
            .mesh_data
            .primitives
            .iter()
            .any(|p| p.joints0.is_some() && p.weights0.is_some());
        if clip.is_some() && has_skin_verts && effective_rig.is_none() {
            return Err(PoseError::InvalidPoseInput(
                "Clip provided for skinned mesh, but neither GLB skin nor RigSpecV2 is present"
                    .to_string(),
            ));
        }

        let skin_matrices = match effective_rig {
            Some(rig) => Self::sample_skin_matrices(rig, clip, time_sec)?,
            None => Vec::new(),
        };

        let mut out_prims = Vec::with_capacity(source.mesh_data.primitives.len());
        for prim in &source.mesh_data.primitives {
            let n = prim.positions.len();

            // Resolve morph names for this primitive
            let prim_morph_names: Vec<String> = prim
                .morph_targets
                .iter()
                .enumerate()
                .map(|(i, mt)| {
                    mt.name
                        .clone()
                        .or_else(|| {
                            effective_rig
                                .and_then(|r| r.morph_targets.get(i).cloned())
                        })
                        .or_else(|| source.mesh_data.morph_target_names.get(i).cloned())
                        .unwrap_or_else(|| format!("morph_{i}"))
                })
                .collect();
            let morph_weights =
                Self::sample_morph_weights(&prim_morph_names, clip, time_sec)?;

            // Step 1: Morph targets FIRST
            let mut posed_positions = prim.positions.clone();
            for (m_idx, mt) in prim.morph_targets.iter().enumerate() {
                let w = morph_weights.get(m_idx).copied().unwrap_or(0.0);
                if w.abs() > 1e-8 {
                    for (v, p) in posed_positions.iter_mut().enumerate() {
                        if let Some(d) = mt.position_deltas.get(v) {
                            p[0] += d[0] * w;
                            p[1] += d[1] * w;
                            p[2] += d[2] * w;
                        }
                    }
                }
            }

            // Step 2: Linear-Blend Skinning (LBS) SECOND
            if let (Some(joints), Some(weights)) = (&prim.joints0, &prim.weights0) {
                if !skin_matrices.is_empty() {
                    for v in 0..n {
                        let js = joints[v];
                        let ws = weights[v];
                        let w_sum = ws[0] + ws[1] + ws[2] + ws[3];
                        if w_sum > 1e-8 {
                            let inv = 1.0 / w_sum;
                            let mut blended = [0.0_f32; 16];
                            for lane in 0..4 {
                                let w = ws[lane] * inv;
                                if w <= 0.0 {
                                    continue;
                                }
                                let j_idx = js[lane] as usize;
                                let m = skin_matrices.get(j_idx).ok_or_else(|| {
                                    PoseError::InvalidPoseInput(format!(
                                        "Vertex {v} references joint index {j_idx} out of range {}",
                                        skin_matrices.len()
                                    ))
                                })?;
                                for k in 0..16 {
                                    blended[k] += m[k] * w;
                                }
                            }
                            posed_positions[v] = mat4_transform_point(&blended, posed_positions[v]);
                        }
                    }
                }
            }

            // Step 3: External rigid pose transform
            if !rigid_poses.is_empty() {
                let node_key = prim.node_name.as_deref().or(prim.name.as_deref());
                let rigid_m = Self::sample_rigid_pose(rigid_poses, node_key, time_sec, fps);
                for p in &mut posed_positions {
                    *p = mat4_transform_point(&rigid_m, *p);
                }
            }

            // Step 4: Recompute unit float32 NORMAL & TANGENT from posed geometry
            let posed_normals = compute_vertex_normals(&posed_positions, &prim.indices);
            let posed_tangents = compute_vertex_tangents(
                &posed_positions,
                &posed_normals,
                &prim.texcoords0,
                &prim.indices,
            );

            out_prims.push(GlbMeshPrimitive {
                name: prim.name.clone(),
                node_name: prim.node_name.clone(),
                positions: posed_positions,
                normals: posed_normals,
                texcoords0: prim.texcoords0.clone(),
                tangents: posed_tangents,
                indices: prim.indices.clone(),
                joints0: None,
                weights0: None,
                morph_targets: Vec::new(),
                material_index: prim.material_index,
            });
        }

        Ok(GlbDocument {
            mesh_data: GlbMeshData {
                primitives: out_prims,
                materials: source.mesh_data.materials.clone(),
                rig: None,
                morph_target_names: Vec::new(),
                unsupported_features: Vec::new(),
            },
        })
    }

    /// Sample posed static GLB bytes at `(local_frame / fps)`.
    pub fn sample_posed_glb_bytes(
        source_glb: &[u8],
        rig_override: Option<&RigSpecV2>,
        clip: Option<&AnimationClipSpec>,
        rigid_poses: &[RigidPoseKeyframe],
        local_frame: u32,
        fps: u32,
    ) -> Result<Vec<u8>, PoseError> {
        let doc = GlbDocument::from_glb_bytes(source_glb)?;
        let time_sec = Self::clip_time_sec(local_frame, fps);
        let posed = Self::sample_posed_document(
            &doc,
            rig_override,
            clip,
            rigid_poses,
            time_sec,
            fps,
        )?;
        posed.to_static_glb_bytes()
    }
}

// ---------- glTF 2.0 binary parsing & encoding helpers ----------

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, PoseError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| PoseError::InvalidGlb("Unexpected EOF reading u32".into()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, PoseError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| PoseError::InvalidGlb("Unexpected EOF reading u16".into()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_f32_le(bytes: &[u8], offset: usize) -> Result<f32, PoseError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| PoseError::InvalidGlb("Unexpected EOF reading f32".into()))?;
    Ok(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct AccessorSlice<'a> {
    data: &'a [u8],
    count: usize,
    stride: usize,
    component_type: u32,
    acc_type: &'a str,
}

fn resolve_accessor<'a>(
    root: &'a Value,
    bin: &'a [u8],
    accessor_idx: usize,
) -> Result<AccessorSlice<'a>, PoseError> {
    let acc = root
        .get("accessors")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.get(accessor_idx))
        .ok_or_else(|| {
            PoseError::InvalidGlb(format!("Missing accessor index {accessor_idx}"))
        })?;
    if acc.get("sparse").is_some() {
        return Err(PoseError::UnsupportedRigFeature {
            feature: "sparse_accessor".to_string(),
            detail: format!("Accessor {accessor_idx} uses sparse storage"),
            remediation: "Bake sparse glTF accessors into dense bufferViews.".to_string(),
        });
    }
    let bv_idx = acc
        .get("bufferView")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| {
            PoseError::InvalidGlb(format!("Accessor {accessor_idx} missing bufferView"))
        })? as usize;
    let bv = root
        .get("bufferViews")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.get(bv_idx))
        .ok_or_else(|| PoseError::InvalidGlb(format!("Missing bufferView {bv_idx}")))?;

    let comp_type = acc
        .get("componentType")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| PoseError::InvalidGlb("Accessor missing componentType".into()))?
        as u32;
    let count = acc
        .get("count")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| PoseError::InvalidGlb("Accessor missing count".into()))?
        as usize;
    let acc_type = acc
        .get("type")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PoseError::InvalidGlb("Accessor missing type".into()))?;

    let elem_size = component_size(comp_type)? * num_components(acc_type)?;
    let bv_offset = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let acc_offset = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let stride = bv
        .get("byteStride")
        .and_then(|v| v.as_u64())
        .map(|s| s as usize)
        .unwrap_or(elem_size);

    let start = bv_offset
        .checked_add(acc_offset)
        .ok_or_else(|| PoseError::InvalidGlb("Accessor byteOffset overflow".into()))?;
    let required_end = if count == 0 {
        start
    } else {
        start + (count - 1) * stride + elem_size
    };
    if required_end > bin.len() {
        return Err(PoseError::InvalidGlb(format!(
            "Accessor {accessor_idx} out of BIN bounds ({required_end} > {})",
            bin.len()
        )));
    }

    Ok(AccessorSlice {
        data: &bin[start..],
        count,
        stride,
        component_type: comp_type,
        acc_type,
    })
}

fn component_size(comp_type: u32) -> Result<usize, PoseError> {
    match comp_type {
        COMP_BYTE | COMP_UNSIGNED_BYTE => Ok(1),
        COMP_SHORT | COMP_UNSIGNED_SHORT => Ok(2),
        COMP_UNSIGNED_INT | COMP_FLOAT => Ok(4),
        other => Err(PoseError::InvalidGlb(format!(
            "Unsupported glTF componentType {other}"
        ))),
    }
}

fn num_components(acc_type: &str) -> Result<usize, PoseError> {
    match acc_type {
        "SCALAR" => Ok(1),
        "VEC2" => Ok(2),
        "VEC3" => Ok(3),
        "VEC4" => Ok(4),
        "MAT4" => Ok(16),
        other => Err(PoseError::InvalidGlb(format!(
            "Unsupported glTF accessor type '{other}'"
        ))),
    }
}

fn read_vec2_f32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 2]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "VEC2" || s.component_type != COMP_FLOAT {
        return Err(PoseError::InvalidGlb(format!(
            "Expected float32 VEC2 accessor at {acc_idx}, got {} ({})",
            s.acc_type, s.component_type
        )));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        out.push([
            read_f32_le(s.data, base)?,
            read_f32_le(s.data, base + 4)?,
        ]);
    }
    Ok(out)
}

fn read_vec3_f32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 3]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "VEC3" || s.component_type != COMP_FLOAT {
        return Err(PoseError::InvalidGlb(format!(
            "Expected float32 VEC3 accessor at {acc_idx}, got {} ({})",
            s.acc_type, s.component_type
        )));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        out.push([
            read_f32_le(s.data, base)?,
            read_f32_le(s.data, base + 4)?,
            read_f32_le(s.data, base + 8)?,
        ]);
    }
    Ok(out)
}

fn read_vec4_f32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 4]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "VEC4" || s.component_type != COMP_FLOAT {
        return Err(PoseError::InvalidGlb(format!(
            "Expected float32 VEC4 accessor at {acc_idx}, got {} ({})",
            s.acc_type, s.component_type
        )));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        out.push([
            read_f32_le(s.data, base)?,
            read_f32_le(s.data, base + 4)?,
            read_f32_le(s.data, base + 8)?,
            read_f32_le(s.data, base + 12)?,
        ]);
    }
    Ok(out)
}

fn read_mat4_f32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 16]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "MAT4" || s.component_type != COMP_FLOAT {
        return Err(PoseError::InvalidGlb(format!(
            "Expected float32 MAT4 accessor at {acc_idx}"
        )));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        let mut m = [0.0_f32; 16];
        for (k, slot) in m.iter_mut().enumerate() {
            *slot = read_f32_le(s.data, base + k * 4)?;
        }
        out.push(m);
    }
    Ok(out)
}

fn read_indices_u32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<u32>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "SCALAR" {
        return Err(PoseError::InvalidGlb(
            "Index accessor must be SCALAR".into(),
        ));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        let idx = match s.component_type {
            COMP_UNSIGNED_BYTE => s.data[base] as u32,
            COMP_UNSIGNED_SHORT => read_u16_le(s.data, base)? as u32,
            COMP_UNSIGNED_INT => read_u32_le(s.data, base)?,
            other => {
                return Err(PoseError::InvalidGlb(format!(
                    "Unsupported index componentType {other}"
                )))
            }
        };
        out.push(idx);
    }
    Ok(out)
}

fn read_joints_u16(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[u16; 4]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "VEC4" {
        return Err(PoseError::InvalidGlb("JOINTS_0 must be VEC4".into()));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        let j = match s.component_type {
            COMP_UNSIGNED_BYTE => [
                s.data[base] as u16,
                s.data[base + 1] as u16,
                s.data[base + 2] as u16,
                s.data[base + 3] as u16,
            ],
            COMP_UNSIGNED_SHORT => [
                read_u16_le(s.data, base)?,
                read_u16_le(s.data, base + 2)?,
                read_u16_le(s.data, base + 4)?,
                read_u16_le(s.data, base + 6)?,
            ],
            other => {
                return Err(PoseError::InvalidGlb(format!(
                    "Unsupported JOINTS_0 componentType {other}"
                )))
            }
        };
        out.push(j);
    }
    Ok(out)
}

fn read_weights_f32(root: &Value, bin: &[u8], acc_idx: usize) -> Result<Vec<[f32; 4]>, PoseError> {
    let s = resolve_accessor(root, bin, acc_idx)?;
    if s.acc_type != "VEC4" {
        return Err(PoseError::InvalidGlb("WEIGHTS_0 must be VEC4".into()));
    }
    let mut out = Vec::with_capacity(s.count);
    for i in 0..s.count {
        let base = i * s.stride;
        let w = match s.component_type {
            COMP_FLOAT => [
                read_f32_le(s.data, base)?,
                read_f32_le(s.data, base + 4)?,
                read_f32_le(s.data, base + 8)?,
                read_f32_le(s.data, base + 12)?,
            ],
            COMP_UNSIGNED_BYTE => [
                s.data[base] as f32 / 255.0,
                s.data[base + 1] as f32 / 255.0,
                s.data[base + 2] as f32 / 255.0,
                s.data[base + 3] as f32 / 255.0,
            ],
            COMP_UNSIGNED_SHORT => [
                read_u16_le(s.data, base)? as f32 / 65535.0,
                read_u16_le(s.data, base + 2)? as f32 / 65535.0,
                read_u16_le(s.data, base + 4)? as f32 / 65535.0,
                read_u16_le(s.data, base + 6)? as f32 / 65535.0,
            ],
            other => {
                return Err(PoseError::InvalidGlb(format!(
                    "Unsupported WEIGHTS_0 componentType {other}"
                )))
            }
        };
        out.push(w);
    }
    Ok(out)
}

fn parse_materials(root: &Value) -> Vec<GlbMaterial> {
    let Some(arr) = root.get("materials").and_then(|v| v.as_array()) else {
        return vec![GlbMaterial::default()];
    };
    if arr.is_empty() {
        return vec![GlbMaterial::default()];
    }
    arr.iter()
        .map(|m| {
            let pbr = m.get("pbrMetallicRoughness");
            let base_color_factor = pbr
                .and_then(|p| p.get("baseColorFactor"))
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 4)
                .map(|a| {
                    [
                        a[0].as_f64().unwrap_or(1.0) as f32,
                        a[1].as_f64().unwrap_or(1.0) as f32,
                        a[2].as_f64().unwrap_or(1.0) as f32,
                        a[3].as_f64().unwrap_or(1.0) as f32,
                    ]
                })
                .unwrap_or([1.0, 1.0, 1.0, 1.0]);
            let metallic_factor = pbr
                .and_then(|p| p.get("metallicFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let roughness_factor = pbr
                .and_then(|p| p.get("roughnessFactor"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.5) as f32;
            GlbMaterial {
                name: m
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                base_color_factor,
                metallic_factor,
                roughness_factor,
            }
        })
        .collect()
}

fn parse_rig_from_gltf(
    root: &Value,
    bin: &[u8],
    unsupported: &mut Vec<String>,
) -> Result<Option<RigSpecV2>, PoseError> {
    let Some(skins) = root.get("skins").and_then(|v| v.as_array()) else {
        return Ok(None);
    };
    if skins.is_empty() {
        return Ok(None);
    }
    if skins.len() > 1 {
        unsupported.push("multiple_skins".to_string());
    }
    let skin = &skins[0];
    let joint_nodes: Vec<usize> = skin
        .get("joints")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_u64().map(|u| u as usize)).collect())
        .unwrap_or_default();
    if joint_nodes.is_empty() {
        return Ok(None);
    }

    let ibms = match skin.get("inverseBindMatrices").and_then(|v| v.as_u64()) {
        Some(acc) => Some(read_mat4_f32(root, bin, acc as usize)?),
        None => None,
    };

    let nodes = root
        .get("nodes")
        .and_then(|v| v.as_array())
        .ok_or_else(|| PoseError::InvalidGlb("Skin references missing nodes array".into()))?;

    let mut node_to_joint = BTreeMap::<usize, usize>::new();
    for (j_idx, &node_idx) in joint_nodes.iter().enumerate() {
        node_to_joint.insert(node_idx, j_idx);
    }
    let mut parent_joint_by_node = BTreeMap::<usize, usize>::new();
    for (node_idx, node) in nodes.iter().enumerate() {
        if let Some(&parent_j) = node_to_joint.get(&node_idx) {
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for ch in children {
                    if let Some(ch_node) = ch.as_u64().map(|u| u as usize) {
                        parent_joint_by_node.insert(ch_node, parent_j);
                    }
                }
            }
        }
    }

    let mut joints = Vec::with_capacity(joint_nodes.len());
    for (j_idx, &node_idx) in joint_nodes.iter().enumerate() {
        let node = nodes.get(node_idx).ok_or_else(|| {
            PoseError::InvalidGlb(format!("Skin joint node {node_idx} out of range"))
        })?;
        let name = node
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("joint_{j_idx}"));
        let rest_translation = parse_json_vec3(node.get("translation"), [0.0, 0.0, 0.0]);
        let rest_rotation_quat = parse_json_vec4(node.get("rotation"), [0.0, 0.0, 0.0, 1.0]);
        let rest_scale = parse_json_vec3(node.get("scale"), [1.0, 1.0, 1.0]);
        let inverse_bind_matrix = ibms.as_ref().and_then(|v| v.get(j_idx).copied());

        joints.push(RigJointSpec {
            name,
            parent: parent_joint_by_node.get(&node_idx).copied(),
            rest_translation,
            rest_rotation_quat,
            rest_scale,
            inverse_bind_matrix,
        });
    }

    Ok(Some(RigSpecV2 {
        joints,
        morph_targets: Vec::new(),
        max_influences: 4,
        unsupported_features: Vec::new(),
    }))
}

fn parse_json_vec3(v: Option<&Value>, default: [f32; 3]) -> [f32; 3] {
    v.and_then(|a| a.as_array())
        .filter(|a| a.len() == 3)
        .map(|a| {
            [
                a[0].as_f64().unwrap_or(default[0] as f64) as f32,
                a[1].as_f64().unwrap_or(default[1] as f64) as f32,
                a[2].as_f64().unwrap_or(default[2] as f64) as f32,
            ]
        })
        .unwrap_or(default)
}

fn parse_json_vec4(v: Option<&Value>, default: [f32; 4]) -> [f32; 4] {
    v.and_then(|a| a.as_array())
        .filter(|a| a.len() == 4)
        .map(|a| {
            [
                a[0].as_f64().unwrap_or(default[0] as f64) as f32,
                a[1].as_f64().unwrap_or(default[1] as f64) as f32,
                a[2].as_f64().unwrap_or(default[2] as f64) as f32,
                a[3].as_f64().unwrap_or(default[3] as f64) as f32,
            ]
        })
        .unwrap_or(default)
}

fn append_buffer_view(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    byte_len: usize,
    target: Option<u32>,
) -> usize {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let byte_offset = bin.len();
    let idx = buffer_views.len();
    let mut bv = json!({
        "buffer": 0,
        "byteOffset": byte_offset,
        "byteLength": byte_len
    });
    if let Some(t) = target {
        bv["target"] = json!(t);
    }
    buffer_views.push(bv);
    idx
}

fn push_vec2_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[[f32; 2]],
) -> usize {
    let bv = append_buffer_view(bin, buffer_views, data.len() * 8, Some(TARGET_ARRAY_BUFFER));
    for v in data {
        bin.extend_from_slice(&v[0].to_le_bytes());
        bin.extend_from_slice(&v[1].to_le_bytes());
    }
    let idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv,
        "componentType": COMP_FLOAT,
        "count": data.len(),
        "type": "VEC2"
    }));
    idx
}

fn push_vec3_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[[f32; 3]],
    min_max: Option<([f32; 3], [f32; 3])>,
) -> usize {
    let bv = append_buffer_view(bin, buffer_views, data.len() * 12, Some(TARGET_ARRAY_BUFFER));
    for v in data {
        bin.extend_from_slice(&v[0].to_le_bytes());
        bin.extend_from_slice(&v[1].to_le_bytes());
        bin.extend_from_slice(&v[2].to_le_bytes());
    }
    let idx = accessors.len();
    let mut acc = json!({
        "bufferView": bv,
        "componentType": COMP_FLOAT,
        "count": data.len(),
        "type": "VEC3"
    });
    if let Some((mn, mx)) = min_max {
        acc["min"] = json!(mn);
        acc["max"] = json!(mx);
    }
    accessors.push(acc);
    idx
}

fn push_vec4_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[[f32; 4]],
) -> usize {
    let bv = append_buffer_view(bin, buffer_views, data.len() * 16, Some(TARGET_ARRAY_BUFFER));
    for v in data {
        bin.extend_from_slice(&v[0].to_le_bytes());
        bin.extend_from_slice(&v[1].to_le_bytes());
        bin.extend_from_slice(&v[2].to_le_bytes());
        bin.extend_from_slice(&v[3].to_le_bytes());
    }
    let idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv,
        "componentType": COMP_FLOAT,
        "count": data.len(),
        "type": "VEC4"
    }));
    idx
}

fn push_joints_u16_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[[u16; 4]],
) -> usize {
    let bv = append_buffer_view(bin, buffer_views, data.len() * 8, Some(TARGET_ARRAY_BUFFER));
    for v in data {
        bin.extend_from_slice(&v[0].to_le_bytes());
        bin.extend_from_slice(&v[1].to_le_bytes());
        bin.extend_from_slice(&v[2].to_le_bytes());
        bin.extend_from_slice(&v[3].to_le_bytes());
    }
    let idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv,
        "componentType": COMP_UNSIGNED_SHORT,
        "count": data.len(),
        "type": "VEC4"
    }));
    idx
}

fn push_indices_u32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[u32],
) -> usize {
    let bv = append_buffer_view(
        bin,
        buffer_views,
        data.len() * 4,
        Some(TARGET_ELEMENT_ARRAY_BUFFER),
    );
    for &i in data {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv,
        "componentType": COMP_UNSIGNED_INT,
        "count": data.len(),
        "type": "SCALAR"
    }));
    idx
}

fn push_mat4_f32_accessor(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &[[f32; 16]],
) -> usize {
    let bv = append_buffer_view(bin, buffer_views, data.len() * 64, None);
    for m in data {
        for &c in m {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let idx = accessors.len();
    accessors.push(json!({
        "bufferView": bv,
        "componentType": COMP_FLOAT,
        "count": data.len(),
        "type": "MAT4"
    }));
    idx
}

fn compute_min_max(pts: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut mn = [f32::INFINITY; 3];
    let mut mx = [f32::NEG_INFINITY; 3];
    for p in pts {
        for k in 0..3 {
            mn[k] = mn[k].min(p[k]);
            mx[k] = mx[k].max(p[k]);
        }
    }
    if pts.is_empty() {
        ([0.0; 3], [0.0; 3])
    } else {
        (mn, mx)
    }
}

// ---------- Animation evaluation, skinning, and math helpers ----------

const MAT4_IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

fn effective_clip_time(clip: &AnimationClipSpec, time_sec: f64) -> f64 {
    let dur = clip.duration_sec;
    if dur <= 0.0 {
        return time_sec.max(0.0);
    }
    if clip.looping {
        time_sec.rem_euclid(dur)
    } else {
        time_sec.clamp(0.0, dur)
    }
}

fn eval_morph_keyframes(
    keyframes: &[MorphKeyframeSpec],
    interp: ClipInterpolation,
    time_sec: f64,
) -> f32 {
    if keyframes.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<&MorphKeyframeSpec> = keyframes.iter().collect();
    sorted.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    if time_sec <= sorted[0].time_sec || sorted.len() == 1 {
        return sorted[0].weight;
    }
    let last = sorted.len() - 1;
    if time_sec >= sorted[last].time_sec {
        return sorted[last].weight;
    }
    for w in sorted.windows(2) {
        let k0 = w[0];
        let k1 = w[1];
        if time_sec >= k0.time_sec && time_sec <= k1.time_sec {
            if interp == ClipInterpolation::Step || (k1.time_sec - k0.time_sec).abs() <= 1e-12 {
                return k0.weight;
            }
            let alpha = ((time_sec - k0.time_sec) / (k1.time_sec - k0.time_sec)) as f32;
            return k0.weight + (k1.weight - k0.weight) * alpha;
        }
    }
    sorted[last].weight
}

fn eval_joint_keyframes(
    keyframes: &[JointKeyframeSpec],
    interp: ClipInterpolation,
    time_sec: f64,
    rest_t: [f32; 3],
    rest_r: [f32; 4],
    rest_s: [f32; 3],
) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let mut sorted: Vec<&JointKeyframeSpec> = keyframes.iter().collect();
    sorted.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
    let key_rot = |k: &JointKeyframeSpec| -> [f32; 4] {
        if let Some(q) = k.rotation_quat {
            normalize_quat(q)
        } else if let Some(deg) = k.rotation_deg {
            quat_from_euler_deg(deg)
        } else {
            rest_r
        }
    };

    if time_sec <= sorted[0].time_sec || sorted.len() == 1 {
        let k = sorted[0];
        return (
            k.translation.unwrap_or(rest_t),
            key_rot(k),
            k.scale.unwrap_or(rest_s),
        );
    }
    let last = sorted.len() - 1;
    if time_sec >= sorted[last].time_sec {
        let k = sorted[last];
        return (
            k.translation.unwrap_or(rest_t),
            key_rot(k),
            k.scale.unwrap_or(rest_s),
        );
    }
    for w in sorted.windows(2) {
        let k0 = w[0];
        let k1 = w[1];
        if time_sec >= k0.time_sec && time_sec <= k1.time_sec {
            if interp == ClipInterpolation::Step || (k1.time_sec - k0.time_sec).abs() <= 1e-12 {
                return (
                    k0.translation.unwrap_or(rest_t),
                    key_rot(k0),
                    k0.scale.unwrap_or(rest_s),
                );
            }
            let alpha = ((time_sec - k0.time_sec) / (k1.time_sec - k0.time_sec)) as f32;
            let t = lerp_vec3(
                k0.translation.unwrap_or(rest_t),
                k1.translation.unwrap_or(rest_t),
                alpha,
            );
            let r = slerp_quat(key_rot(k0), key_rot(k1), alpha);
            let s = lerp_vec3(k0.scale.unwrap_or(rest_s), k1.scale.unwrap_or(rest_s), alpha);
            return (t, r, s);
        }
    }
    (rest_t, rest_r, rest_s)
}

fn compute_joint_world_matrices(
    joints: &[RigJointSpec],
    local_override: Option<&[[f32; 16]]>,
) -> Result<Vec<[f32; 16]>, PoseError> {
    let n = joints.len();
    let mut world = vec![None::<[f32; 16]>; n];
    let mut visiting = vec![false; n];

    fn resolve(
        idx: usize,
        joints: &[RigJointSpec],
        local_override: Option<&[[f32; 16]]>,
        world: &mut [Option<[f32; 16]>],
        visiting: &mut [bool],
    ) -> Result<[f32; 16], PoseError> {
        if let Some(m) = world[idx] {
            return Ok(m);
        }
        if visiting[idx] {
            return Err(PoseError::InvalidPoseInput(format!(
                "Cycle detected in rig joint hierarchy at joint {idx}"
            )));
        }
        visiting[idx] = true;
        let local = if let Some(ov) = local_override {
            ov[idx]
        } else {
            let j = &joints[idx];
            mat4_from_trs(
                j.rest_translation,
                normalize_quat(j.rest_rotation_quat),
                j.rest_scale,
            )
        };
        let m = match joints[idx].parent {
            Some(p) => {
                if p >= joints.len() {
                    return Err(PoseError::InvalidPoseInput(format!(
                        "Joint {idx} references out-of-range parent {p}"
                    )));
                }
                let pm = resolve(p, joints, local_override, world, visiting)?;
                mat4_mul(&pm, &local)
            }
            None => local,
        };
        visiting[idx] = false;
        world[idx] = Some(m);
        Ok(m)
    }

    for i in 0..n {
        resolve(i, joints, local_override, &mut world, &mut visiting)?;
    }
    Ok(world.into_iter().map(|m| m.unwrap_or(MAT4_IDENTITY)).collect())
}

fn pose_quat(p: &RigidPoseKeyframe) -> [f32; 4] {
    if let Some(q) = p.rotation_quat {
        normalize_quat(q)
    } else {
        quat_from_euler_deg(p.rotation_deg)
    }
}

fn quat_from_euler_deg(deg: [f32; 3]) -> [f32; 4] {
    let (hx, hy, hz) = (
        deg[0].to_radians() * 0.5,
        deg[1].to_radians() * 0.5,
        deg[2].to_radians() * 0.5,
    );
    let (sx, cx) = hx.sin_cos();
    let (sy, cy) = hy.sin_cos();
    let (sz, cz) = hz.sin_cos();
    // Z * Y * X extrinsic (XYZ intrinsic)
    normalize_quat([
        sx * cy * cz - cx * sy * sz,
        cx * sy * cz + sx * cy * sz,
        cx * cy * sz - sx * sy * cz,
        cx * cy * cz + sx * sy * sz,
    ])
}

fn normalize_quat(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if len > 1e-8 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn slerp_quat(a: [f32; 4], mut b: [f32; 4], t: f32) -> [f32; 4] {
    let a = normalize_quat(a);
    b = normalize_quat(b);
    let mut dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        dot = -dot;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if dot > 0.9995 {
        return normalize_quat([
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ]);
    }
    let theta_0 = dot.clamp(-1.0, 1.0).acos();
    let theta = theta_0 * t;
    let sin_theta = theta.sin();
    let sin_theta_0 = theta_0.sin();
    let s0 = theta.cos() - dot * sin_theta / sin_theta_0;
    let s1 = sin_theta / sin_theta_0;
    normalize_quat([
        s0 * a[0] + s1 * b[0],
        s0 * a[1] + s1 * b[1],
        s0 * a[2] + s1 * b[2],
        s0 * a[3] + s1 * b[3],
    ])
}

fn lerp_vec3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn mat4_from_trs(t: [f32; 3], q: [f32; 4], s: [f32; 3]) -> [f32; 16] {
    let [x, y, z, w] = normalize_quat(q);
    let x2 = x + x;
    let y2 = y + y;
    let z2 = z + z;
    let xx = x * x2;
    let xy = x * y2;
    let xz = x * z2;
    let yy = y * y2;
    let yz = y * z2;
    let zz = z * z2;
    let wx = w * x2;
    let wy = w * y2;
    let wz = w * z2;

    // Column-major glTF matrix
    [
        (1.0 - (yy + zz)) * s[0],
        (xy + wz) * s[0],
        (xz - wy) * s[0],
        0.0,
        (xy - wz) * s[1],
        (1.0 - (xx + zz)) * s[1],
        (yz + wx) * s[1],
        0.0,
        (xz + wy) * s[2],
        (yz - wx) * s[2],
        (1.0 - (xx + yy)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0_f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            out[col * 4 + row] = a[row] * b[col * 4]
                + a[4 + row] * b[col * 4 + 1]
                + a[8 + row] * b[col * 4 + 2]
                + a[12 + row] * b[col * 4 + 3];
        }
    }
    out
}

fn mat4_transform_point(m: &[f32; 16], p: [f32; 3]) -> [f32; 3] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn mat4_inverse(m: &[f32; 16]) -> Option<[f32; 16]> {
    let mut inv = [0.0_f32; 16];
    inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
        + m[9] * m[7] * m[14]
        + m[13] * m[6] * m[11]
        - m[13] * m[7] * m[10];
    inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
        - m[8] * m[7] * m[14]
        - m[12] * m[6] * m[11]
        + m[12] * m[7] * m[10];
    inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
        + m[8] * m[7] * m[13]
        + m[12] * m[5] * m[11]
        - m[12] * m[7] * m[9];
    inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
        - m[8] * m[6] * m[13]
        - m[12] * m[5] * m[10]
        + m[12] * m[6] * m[9];
    inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
        - m[9] * m[3] * m[14]
        - m[13] * m[2] * m[11]
        + m[13] * m[3] * m[10];
    inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
        + m[8] * m[3] * m[14]
        + m[12] * m[2] * m[11]
        - m[12] * m[3] * m[10];
    inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
        - m[8] * m[3] * m[13]
        - m[12] * m[1] * m[11]
        + m[12] * m[3] * m[9];
    inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
        + m[8] * m[2] * m[13]
        + m[12] * m[1] * m[10]
        - m[12] * m[2] * m[9];
    inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
        + m[5] * m[3] * m[14]
        + m[13] * m[2] * m[7]
        - m[13] * m[3] * m[6];
    inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
        - m[4] * m[3] * m[14]
        - m[12] * m[2] * m[7]
        + m[12] * m[3] * m[6];
    inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
        + m[4] * m[3] * m[13]
        + m[12] * m[1] * m[7]
        - m[12] * m[3] * m[5];
    inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
        - m[4] * m[2] * m[13]
        - m[12] * m[1] * m[6]
        + m[12] * m[2] * m[5];
    inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
        - m[5] * m[3] * m[10]
        - m[9] * m[2] * m[7]
        + m[9] * m[3] * m[6];
    inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
        + m[4] * m[3] * m[10]
        + m[8] * m[2] * m[7]
        - m[8] * m[3] * m[6];
    inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
        - m[4] * m[3] * m[9]
        - m[8] * m[1] * m[7]
        + m[8] * m[3] * m[5];
    inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
        + m[4] * m[2] * m[9]
        + m[8] * m[1] * m[6]
        - m[8] * m[2] * m[5];

    let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
    if det.abs() < 1e-12 {
        return None;
    }
    let inv_det = 1.0 / det;
    for slot in &mut inv {
        *slot *= inv_det;
    }
    Some(inv)
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let l2 = dot3(a, a);
    if l2 > 1e-12 {
        scale3(a, 1.0 / l2.sqrt())
    } else {
        fallback
    }
}

/// Recompute area-weighted unit vertex normals from triangle geometry.
pub fn compute_vertex_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut accum = vec![[0.0_f32; 3]; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 < positions.len() && i1 < positions.len() && i2 < positions.len() {
            let e1 = sub3(positions[i1], positions[i0]);
            let e2 = sub3(positions[i2], positions[i0]);
            let fn_area = cross3(e1, e2);
            accum[i0] = add3(accum[i0], fn_area);
            accum[i1] = add3(accum[i1], fn_area);
            accum[i2] = add3(accum[i2], fn_area);
        }
    }
    accum
        .into_iter()
        .map(|n| norm3(n, [0.0, 1.0, 0.0]))
        .collect()
}

/// Recompute unit vertex tangents `[tx, ty, tz, w]` orthogonal to `normals`.
pub fn compute_vertex_tangents(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    texcoords0: &[[f32; 2]],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    let n_verts = positions.len();
    let mut tan_acc = vec![[0.0_f32; 3]; n_verts];
    let mut bitan_acc = vec![[0.0_f32; 3]; n_verts];

    for tri in indices.chunks_exact(3) {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if i0 >= n_verts || i1 >= n_verts || i2 >= n_verts {
            continue;
        }
        let e1 = sub3(positions[i1], positions[i0]);
        let e2 = sub3(positions[i2], positions[i0]);
        let uv0 = texcoords0.get(i0).copied().unwrap_or([0.0, 0.0]);
        let uv1 = texcoords0.get(i1).copied().unwrap_or([0.0, 0.0]);
        let uv2 = texcoords0.get(i2).copied().unwrap_or([0.0, 0.0]);
        let du1 = uv1[0] - uv0[0];
        let dv1 = uv1[1] - uv0[1];
        let du2 = uv2[0] - uv0[0];
        let dv2 = uv2[1] - uv0[1];
        let det = du1 * dv2 - du2 * dv1;
        if det.abs() > 1e-12 {
            let r = 1.0 / det;
            let sdir = scale3(sub3(scale3(e1, dv2), scale3(e2, dv1)), r);
            let tdir = scale3(sub3(scale3(e2, du1), scale3(e1, du2)), r);
            for idx in [i0, i1, i2] {
                tan_acc[idx] = add3(tan_acc[idx], sdir);
                bitan_acc[idx] = add3(bitan_acc[idx], tdir);
            }
        }
    }

    (0..n_verts)
        .map(|i| {
            let n = norm3(normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
            let t = tan_acc[i];
            let ortho = sub3(t, scale3(n, dot3(n, t)));
            let len2 = dot3(ortho, ortho);
            if len2 > 1e-12 {
                let unit_t = scale3(ortho, 1.0 / len2.sqrt());
                let w = if dot3(cross3(n, unit_t), bitan_acc[i]) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                [unit_t[0], unit_t[1], unit_t[2], w]
            } else {
                let axis = if n[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                let fallback_t = norm3(cross3(axis, n), [1.0, 0.0, 0.0]);
                [fallback_t[0], fallback_t[1], fallback_t[2], 1.0]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cine3d_schema::{
        JointKeyframeSpec, JointTrackSpec, MorphKeyframeSpec, MorphTrackSpec,
    };

    /// Build a synthetic 3-joint (root -> head_tail, root -> leg_toe) + 1 morph ("eyelid") GLB fixture.
    /// Vertex layout:
    ///   v0: head/tail landmark (rest [0.0, 1.5, 0.0], bound 100% to joint 1 "head_tail")
    ///   v1: weight-bearing toe landmark (rest [0.2, -1.0, 0.0], bound 100% to joint 2 "leg_toe")
    ///   v2: eyelid landmark (rest [0.0, 1.2, 0.1], bound 100% to joint 1 "head_tail", morph delta [0.0, -0.2, 0.0])
    fn build_3joint_eyelid_fixture() -> (GlbDocument, AnimationClipSpec) {
        let positions = vec![
            [0.0_f32, 1.5, 0.0],  // v0: head_tail
            [0.2_f32, -1.0, 0.0], // v1: weight-bearing toe
            [0.0_f32, 1.2, 0.1],  // v2: eyelid
        ];
        let indices = vec![0_u32, 1, 2];
        let texcoords0 = vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
        let normals = compute_vertex_normals(&positions, &indices);
        let tangents = compute_vertex_tangents(&positions, &normals, &texcoords0, &indices);

        let rig = RigSpecV2 {
            joints: vec![
                RigJointSpec {
                    name: "root".to_string(),
                    parent: None,
                    rest_translation: [0.0, 0.0, 0.0],
                    rest_rotation_quat: [0.0, 0.0, 0.0, 1.0],
                    rest_scale: [1.0, 1.0, 1.0],
                    inverse_bind_matrix: None,
                },
                RigJointSpec {
                    name: "head_tail".to_string(),
                    parent: Some(0),
                    rest_translation: [0.0, 1.0, 0.0],
                    rest_rotation_quat: [0.0, 0.0, 0.0, 1.0],
                    rest_scale: [1.0, 1.0, 1.0],
                    inverse_bind_matrix: None,
                },
                RigJointSpec {
                    name: "leg_toe".to_string(),
                    parent: Some(0),
                    rest_translation: [0.0, -1.0, 0.0],
                    rest_rotation_quat: [0.0, 0.0, 0.0, 1.0],
                    rest_scale: [1.0, 1.0, 1.0],
                    inverse_bind_matrix: None,
                },
            ],
            morph_targets: vec!["eyelid".to_string()],
            max_influences: 4,
            unsupported_features: Vec::new(),
        };

        let doc = GlbDocument {
            mesh_data: GlbMeshData {
                primitives: vec![GlbMeshPrimitive {
                    name: Some("mam_rig_mesh".to_string()),
                    node_name: Some("mam".to_string()),
                    positions,
                    normals,
                    texcoords0,
                    tangents,
                    indices,
                    joints0: Some(vec![[1, 0, 0, 0], [2, 0, 0, 0], [1, 0, 0, 0]]),
                    weights0: Some(vec![
                        [1.0, 0.0, 0.0, 0.0],
                        [1.0, 0.0, 0.0, 0.0],
                        [1.0, 0.0, 0.0, 0.0],
                    ]),
                    morph_targets: vec![GlbMorphTarget {
                        name: Some("eyelid".to_string()),
                        position_deltas: vec![
                            [0.0, 0.0, 0.0],
                            [0.0, 0.0, 0.0],
                            [0.0, -0.2, 0.0], // eyelid closes downward -0.2 in local head space
                        ],
                        normal_deltas: None,
                        tangent_deltas: None,
                    }],
                    material_index: Some(0),
                }],
                materials: vec![GlbMaterial {
                    name: Some("clay".to_string()),
                    base_color_factor: [0.8, 0.7, 0.6, 1.0],
                    metallic_factor: 0.0,
                    roughness_factor: 0.65,
                }],
                rig: Some(rig),
                morph_target_names: vec!["eyelid".to_string()],
                unsupported_features: Vec::new(),
            },
        };

        // 30 fps clip (31 frames = 1.0s) with 3 keyframes at 0.0s, 0.5s, 1.0s:
        // - root translates +0.4 in X at 1.0s (linear: +0.2 at 0.5s)
        // - head_tail tilts +90 deg around Z at 1.0s around pivot (0,1,0):
        //   At t=1.0s, morph weight=1.0 moves eyelid v2 from (0,1.2,0.1) to (0,1.0,0.1) first,
        //   then head_tail pivot (0,1,0) + root (+0.4,0,0) places eyelid at (0.4, 1.0, 0.1)
        //   and head_tail v0 (local offset 0,+0.5,0 rotated +90deg Z -> -0.5,0,0) at (-0.1, 1.0, 0.0)!
        // - leg_toe counter-translates -0.4 in X so the weight-bearing toe stays planted at (0.2, -1.0, 0.0)!
        let clip = AnimationClipSpec {
            name: "blink_and_tilt".to_string(),
            source_fps: 30.0,
            duration_sec: 1.0,
            looping: false,
            joint_tracks: vec![
                JointTrackSpec {
                    joint_name: "root".to_string(),
                    interpolation: ClipInterpolation::Linear,
                    keyframes: vec![
                        JointKeyframeSpec {
                            time_sec: 0.0,
                            translation: Some([0.0, 0.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 0.5,
                            translation: Some([0.2, 0.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 1.0,
                            translation: Some([0.4, 0.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                    ],
                },
                JointTrackSpec {
                    joint_name: "head_tail".to_string(),
                    interpolation: ClipInterpolation::Linear,
                    keyframes: vec![
                        JointKeyframeSpec {
                            time_sec: 0.0,
                            translation: Some([0.0, 1.0, 0.0]),
                            rotation_deg: Some([0.0, 0.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 0.5,
                            translation: Some([0.0, 1.0, 0.0]),
                            rotation_deg: Some([0.0, 0.0, 45.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 1.0,
                            translation: Some([0.0, 1.0, 0.0]),
                            rotation_deg: Some([0.0, 0.0, 90.0]),
                            ..JointKeyframeSpec::default()
                        },
                    ],
                },
                JointTrackSpec {
                    joint_name: "leg_toe".to_string(),
                    interpolation: ClipInterpolation::Linear,
                    keyframes: vec![
                        JointKeyframeSpec {
                            time_sec: 0.0,
                            translation: Some([0.0, -1.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 0.5,
                            translation: Some([-0.2, -1.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                        JointKeyframeSpec {
                            time_sec: 1.0,
                            translation: Some([-0.4, -1.0, 0.0]),
                            ..JointKeyframeSpec::default()
                        },
                    ],
                },
            ],
            morph_tracks: vec![MorphTrackSpec {
                target_name: "eyelid".to_string(),
                interpolation: ClipInterpolation::Linear,
                keyframes: vec![
                    MorphKeyframeSpec {
                        time_sec: 0.0,
                        weight: 0.0,
                    },
                    MorphKeyframeSpec {
                        time_sec: 0.5,
                        weight: 0.5,
                    },
                    MorphKeyframeSpec {
                        time_sec: 1.0,
                        weight: 1.0,
                    },
                ],
            }],
            unsupported_channels: Vec::new(),
        };
        (doc, clip)
    }

    fn assert_vec3_close(actual: [f32; 3], expected: [f32; 3], tol: f32, label: &str) {
        for i in 0..3 {
            assert!(
                (actual[i] - expected[i]).abs() <= tol,
                "{label}[{i}]: actual {} != expected {} (tol {tol})",
                actual[i],
                expected[i]
            );
        }
    }

    #[test]
    fn pose_sampler_3joint_eyelid_30fps_into_24fps_and_glb_roundtrip() {
        let (fixture_doc, clip) = build_3joint_eyelid_fixture();
        // Round-trip rigged GLB fixture through binary GLB parser first
        let rigged_glb = fixture_doc.to_rigged_glb_bytes().unwrap();

        // Sample 30fps clip at 24fps film timestamps: f = 0 (0.0s), f = 6 (0.25s), f = 12 (0.5s), f = 24 (1.0s)
        let glb_f0 =
            PoseSampler::sample_posed_glb_bytes(&rigged_glb, None, Some(&clip), &[], 0, 24)
                .unwrap();
        let glb_f6 =
            PoseSampler::sample_posed_glb_bytes(&rigged_glb, None, Some(&clip), &[], 6, 24)
                .unwrap();
        let glb_f12 =
            PoseSampler::sample_posed_glb_bytes(&rigged_glb, None, Some(&clip), &[], 12, 24)
                .unwrap();
        let glb_f24 =
            PoseSampler::sample_posed_glb_bytes(&rigged_glb, None, Some(&clip), &[], 24, 24)
                .unwrap();

        // Verify glTF 2.0 header and float32 attributes on emitted GLB
        for bytes in [&glb_f0, &glb_f6, &glb_f12, &glb_f24] {
            assert_eq!(&bytes[0..4], b"glTF");
            assert_eq!(u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]), 2);
            let json_len =
                u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            let json_val: Value = serde_json::from_slice(&bytes[20..20 + json_len]).unwrap();
            let prim = &json_val["meshes"][0]["primitives"][0];
            assert_eq!(prim["mode"].as_u64(), Some(4));
            assert!(prim["targets"].is_null(), "posed static GLB must strip morph targets");
            assert!(json_val["skins"].is_null(), "posed static GLB must strip skins");
            let attrs = prim["attributes"].as_object().unwrap();
            assert!(!attrs.contains_key("JOINTS_0"));
            assert!(!attrs.contains_key("WEIGHTS_0"));
            for attr_name in ["POSITION", "NORMAL", "TEXCOORD_0", "TANGENT"] {
                let acc_idx = attrs[attr_name].as_u64().unwrap() as usize;
                assert_eq!(
                    json_val["accessors"][acc_idx]["componentType"].as_u64(),
                    Some(5126),
                    "{attr_name} must be FLOAT (5126)"
                );
            }
        }

        let p0 = &GlbDocument::from_glb_bytes(&glb_f0).unwrap().mesh_data.primitives[0];
        let p6 = &GlbDocument::from_glb_bytes(&glb_f6).unwrap().mesh_data.primitives[0];
        let p12 = &GlbDocument::from_glb_bytes(&glb_f12).unwrap().mesh_data.primitives[0];
        let p24 = &GlbDocument::from_glb_bytes(&glb_f24).unwrap().mesh_data.primitives[0];

        // t = 0.0s (frame 0 @ 24fps): rest landmarks
        assert_vec3_close(p0.positions[0], [0.0, 1.5, 0.0], 1e-4, "f0 head_tail");
        assert_vec3_close(p0.positions[1], [0.2, -1.0, 0.0], 1e-4, "f0 toe");
        assert_vec3_close(p0.positions[2], [0.0, 1.2, 0.1], 1e-4, "f0 eyelid");

        // t = 0.25s (frame 6 @ 24fps -> fractional 7.5 in 30fps clip):
        // root x=+0.1, head_tail rotZ=+22.5 deg, eyelid morph w=0.25 (local y=1.15 -> offset +0.15 from pivot)
        let s22 = 22.5_f32.to_radians().sin();
        let c22 = 22.5_f32.to_radians().cos();
        assert_vec3_close(
            p6.positions[0],
            [0.1 - 0.5 * s22, 1.0 + 0.5 * c22, 0.0],
            1e-4,
            "f6 head_tail",
        );
        assert_vec3_close(p6.positions[1], [0.2, -1.0, 0.0], 1e-4, "f6 planted toe");
        assert_vec3_close(
            p6.positions[2],
            [0.1 - 0.15 * s22, 1.0 + 0.15 * c22, 0.1],
            1e-4,
            "f6 eyelid morph->LBS",
        );

        // t = 0.5s (frame 12 @ 24fps): root x=+0.2, head_tail rotZ=+45 deg, eyelid morph w=0.5 (offset +0.1)
        let s45 = std::f32::consts::FRAC_1_SQRT_2;
        assert_vec3_close(
            p12.positions[0],
            [0.2 - 0.5 * s45, 1.0 + 0.5 * s45, 0.0],
            1e-4,
            "f12 head_tail",
        );
        assert_vec3_close(p12.positions[1], [0.2, -1.0, 0.0], 1e-4, "f12 planted toe");
        assert_vec3_close(
            p12.positions[2],
            [0.2 - 0.1 * s45, 1.0 + 0.1 * s45, 0.1],
            1e-4,
            "f12 eyelid morph->LBS",
        );

        // t = 1.0s (frame 24 @ 24fps): root x=+0.4, head_tail rotZ=+90 deg, eyelid morph w=1.0 (at pivot)
        assert_vec3_close(p24.positions[0], [-0.1, 1.0, 0.0], 1e-4, "f24 head_tail");
        assert_vec3_close(p24.positions[1], [0.2, -1.0, 0.0], 1e-4, "f24 planted toe");
        assert_vec3_close(p24.positions[2], [0.4, 1.0, 0.1], 1e-4, "f24 eyelid morph->LBS");

        // Confirm unit-length NORMAL and TANGENT on emitted GLB
        for n in &p24.normals {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "non-unit normal len={len}");
        }
        for t in &p24.tangents {
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "non-unit tangent len={len}");
            assert!((t[3].abs() - 1.0).abs() < 1e-4, "tangent w must be +-1");
        }
    }

    #[test]
    fn pose_sampler_rigid_keyframes_match_endpoints_and_interpolate() {
        let doc = GlbDocument {
            mesh_data: GlbMeshData {
                primitives: vec![GlbMeshPrimitive {
                    name: Some("roof".to_string()),
                    node_name: Some("roof".to_string()),
                    positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                    normals: vec![[0.0, 1.0, 0.0]; 3],
                    texcoords0: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                    tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
                    indices: vec![0, 1, 2],
                    joints0: None,
                    weights0: None,
                    morph_targets: Vec::new(),
                    material_index: Some(0),
                }],
                materials: vec![GlbMaterial::default()],
                ..GlbMeshData::default()
            },
        };
        let poses = vec![
            RigidPoseKeyframe {
                frame: Some(0),
                translation: [0.0, 0.020, 0.0], // 20mm lift
                ..RigidPoseKeyframe::default()
            },
            RigidPoseKeyframe {
                frame: Some(4),
                translation: [0.0, 0.0, 0.0], // 0mm rest
                ..RigidPoseKeyframe::default()
            },
        ];
        let p0 = PoseSampler::sample_posed_document(&doc, None, None, &poses, 0.0, 24).unwrap();
        let p2 = PoseSampler::sample_posed_document(&doc, None, None, &poses, 2.0 / 24.0, 24)
            .unwrap();
        let p4 = PoseSampler::sample_posed_document(&doc, None, None, &poses, 4.0 / 24.0, 24)
            .unwrap();

        assert_vec3_close(p0.mesh_data.primitives[0].positions[0], [0.0, 0.020, 0.0], 1e-6, "pose 0");
        assert_vec3_close(p2.mesh_data.primitives[0].positions[0], [0.0, 0.010, 0.0], 1e-6, "pose 2");
        assert_vec3_close(p4.mesh_data.primitives[0].positions[0], [0.0, 0.0, 0.0], 1e-6, "pose 4");
    }

    #[test]
    fn pose_sampler_returns_structured_error_for_unsupported_rig_features() {
        let (mut doc, mut clip) = build_3joint_eyelid_fixture();
        clip.unsupported_channels.push("dual_quaternion".to_string());
        let err = PoseSampler::sample_posed_document(&doc, None, Some(&clip), &[], 0.0, 24)
            .unwrap_err();
        assert!(matches!(
            err,
            PoseError::UnsupportedRigFeature { ref feature, .. } if feature == "dual_quaternion"
        ));

        clip.unsupported_channels.clear();
        doc.mesh_data.rig.as_mut().unwrap().max_influences = 8;
        let err2 = PoseSampler::sample_posed_document(&doc, None, Some(&clip), &[], 0.0, 24)
            .unwrap_err();
        assert!(matches!(
            err2,
            PoseError::UnsupportedRigFeature { ref feature, .. } if feature == "max_influences_8"
        ));
    }
}
