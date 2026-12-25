use cine3d_schema::{new_sandboxed_rhai_engine, SceneSpec};
use rhai::{Array, Dynamic, Engine, Scope, AST};
use std::collections::HashMap;

pub struct CompiledSceneScripts {
    pub engine: Engine,
    pub motion_asts: HashMap<String, AST>,
    pub material_asts: HashMap<String, AST>,
}

impl CompiledSceneScripts {
    pub fn compile(scene: &SceneSpec) -> anyhow::Result<Self> {
        let engine = new_sandboxed_rhai_engine();
        let mut motion_asts = HashMap::new();
        let mut material_asts = HashMap::new();

        for obj in &scene.objects {
            if let Some(expr) = &obj.motion_rhai {
                let ast = engine
                    .compile(expr)
                    .map_err(|e| anyhow::anyhow!("motion_rhai in '{}': {e}", obj.part_id))?;
                motion_asts.insert(obj.part_id.clone(), ast);
            }
            if let Some(expr) = &obj.material_rhai {
                let ast = engine
                    .compile(expr)
                    .map_err(|e| anyhow::anyhow!("material_rhai in '{}': {e}", obj.part_id))?;
                material_asts.insert(obj.part_id.clone(), ast);
            }
        }

        Ok(Self {
            engine,
            motion_asts,
            material_asts,
        })
    }

    pub fn eval_motion(&self, part_id: &str, t: f32, idx: usize, base: [f32; 3]) -> [f32; 3] {
        let Some(ast) = self.motion_asts.get(part_id) else {
            return [0.0, 0.0, 0.0];
        };
        let mut scope = Scope::new();
        scope.push("t", t as f64);
        scope.push("idx", idx as i64);
        scope.push("x", base[0] as f64);
        scope.push("y", base[1] as f64);
        scope.push("z", base[2] as f64);
        match self.engine.eval_ast_with_scope::<Dynamic>(&mut scope, ast) {
            Ok(val) => extract_vec3(val, [0.0, 0.0, 0.0]),
            Err(_) => [0.0, 0.0, 0.0],
        }
    }

    pub fn eval_material(
        &self,
        part_id: &str,
        t: f32,
        p: [f32; 3],
        ny: f32,
        fallback: [f32; 3],
    ) -> [f32; 3] {
        let Some(ast) = self.material_asts.get(part_id) else {
            return fallback;
        };
        let mut scope = Scope::new();
        scope.push("t", t as f64);
        scope.push("px", p[0] as f64);
        scope.push("py", p[1] as f64);
        scope.push("pz", p[2] as f64);
        scope.push("ny", ny as f64);
        match self.engine.eval_ast_with_scope::<Dynamic>(&mut scope, ast) {
            Ok(val) => extract_vec3(val, fallback),
            Err(_) => fallback,
        }
    }
}

fn extract_vec3(val: Dynamic, fallback: [f32; 3]) -> [f32; 3] {
    if let Ok(arr) = val.clone().into_typed_array::<f64>() {
        if arr.len() >= 3 {
            return [
                sanitize_f32(arr[0], fallback[0]),
                sanitize_f32(arr[1], fallback[1]),
                sanitize_f32(arr[2], fallback[2]),
            ];
        }
    }
    if let Some(arr) = val.clone().try_cast::<Array>() {
        if arr.len() >= 3 {
            let to_f = |d: &Dynamic, fb: f32| -> f32 {
                if let Ok(f) = d.as_float() {
                    sanitize_f32(f, fb)
                } else if let Ok(i) = d.as_int() {
                    i as f32
                } else {
                    fb
                }
            };
            return [
                to_f(&arr[0], fallback[0]),
                to_f(&arr[1], fallback[1]),
                to_f(&arr[2], fallback[2]),
            ];
        }
    }
    if let Ok(scalar) = val.as_float() {
        let s = sanitize_f32(scalar, 1.0);
        return [fallback[0] * s, fallback[1] * s, fallback[2] * s];
    }
    fallback
}

#[inline]
fn sanitize_f32(v: f64, fb: f32) -> f32 {
    if v.is_finite() {
        v as f32
    } else {
        fb
    }
}
