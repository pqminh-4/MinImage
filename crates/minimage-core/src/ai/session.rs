use std::collections::HashMap;
use std::path::Path;

use ort::environment::Environment;
use ort::ep::DirectML;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;

use crate::ai::models::verify_model_integrity;

pub struct LoadedSession {
    pub session: Session,
    pub provider_label: String,
}

/// Manages cached offline ONNX Runtime sessions with DirectML GPU acceleration and CPU fallback.
pub struct AiSessionManager {
    env: Option<Environment>,
    sessions: HashMap<String, LoadedSession>,
    pub prefer_gpu_directml: bool,
}

impl AiSessionManager {
    pub fn new() -> Self {
        Self {
            env: None,
            sessions: HashMap::new(),
            prefer_gpu_directml: true,
        }
    }

    fn ensure_env(&mut self) -> Result<&Environment, String> {
        if self.env.is_none() {
            let env = ort::init()
                .with_name("MinImage")
                .build()
                .map_err(|e| format!("ONNX Runtime environment init error: {e}"))?;
            self.env = Some(env);
        }
        Ok(self.env.as_ref().unwrap())
    }

    pub fn get_or_load(
        &mut self,
        models_dir: &Path,
        model_id: &str,
    ) -> Result<&mut LoadedSession, String> {
        if !self.sessions.contains_key(model_id) {
            let model_path = verify_model_integrity(models_dir, model_id)?;
            let prefer_dml = self.prefer_gpu_directml;
            let env = self.ensure_env()?;

            let threads = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 8))
                .unwrap_or(4);

            // Try DirectML GPU first on Windows for 5x–15x faster offline AI inference!
            let loaded = if prefer_dml {
                let dml_attempt: Result<Session, String> = (|| {
                    let b = Session::builder(env).map_err(|e| e.to_string())?;
                    let b = b
                        .with_optimization_level(GraphOptimizationLevel::Level3)
                        .map_err(|e| e.to_string())?;
                    let b = b
                        .with_execution_providers([DirectML::default().build()])
                        .map_err(|e| e.to_string())?;
                    let mut b = b.with_parallel_execution(false).map_err(|e| e.to_string())?;
                    b.commit_from_file(&model_path).map_err(|e| e.to_string())
                })();

                match dml_attempt {
                    Ok(session) => LoadedSession {
                        session,
                        provider_label: "DirectML GPU (DX12)".to_string(),
                    },
                    Err(dml_err) => {
                        tracing::warn!(
                            "DirectML unavailable for {model_id} ({dml_err}), falling back to CPU"
                        );
                        let cpu_sess = Session::builder(env)
                            .map_err(|e| format!("ORT CPU builder error: {e}"))?
                            .with_optimization_level(GraphOptimizationLevel::Level3)
                            .map_err(|e| e.to_string())?
                            .with_intra_threads(threads)
                            .map_err(|e| e.to_string())?
                            .commit_from_file(&model_path)
                            .map_err(|e| format!("Failed loading ONNX model: {e}"))?;
                        LoadedSession {
                            session: cpu_sess,
                            provider_label: format!("CPU ({threads}T)"),
                        }
                    }
                }
            } else {
                let cpu_sess = Session::builder(env)
                    .map_err(|e| format!("ORT CPU builder error: {e}"))?
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| e.to_string())?
                    .with_intra_threads(threads)
                    .map_err(|e| e.to_string())?
                    .commit_from_file(&model_path)
                    .map_err(|e| format!("Failed loading ONNX model: {e}"))?;
                LoadedSession {
                    session: cpu_sess,
                    provider_label: format!("CPU ({threads}T)"),
                }
            };

            self.sessions.insert(model_id.to_string(), loaded);
        }

        Ok(self.sessions.get_mut(model_id).unwrap())
    }

    pub fn unload_model(&mut self, model_id: &str) {
        self.sessions.remove(model_id);
    }

    pub fn unload_all(&mut self) {
        self.sessions.clear();
    }

    pub fn active_providers(&self) -> HashMap<String, String> {
        self.sessions
            .iter()
            .map(|(k, v)| (k.clone(), v.provider_label.clone()))
            .collect()
    }
}

impl Default for AiSessionManager {
    fn default() -> Self {
        Self::new()
    }
}
