use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use parking_lot::RwLock;
use rquickjs::{Context, Function, Object, Runtime};
use tracing::{info, warn};

use crate::error::{CoreError, CoreResult};
use crate::models::{JsModuleInfo, JsModuleRunResult};

/// Sandboxed JavaScript Module Host powered by QuickJS (`rquickjs`).
/// Runs user and built-in BitChord extensions with strict memory and stack caps.
pub struct JsModuleHost {
    store_path: PathBuf,
    modules: RwLock<Vec<JsModuleInfo>>,
}

impl JsModuleHost {
    pub fn load_default() -> Self {
        let dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("BitChord");
        let _ = std::fs::create_dir_all(&dir);
        let store_path = dir.join("js_modules.json");

        let mut loaded: Vec<JsModuleInfo> = std::fs::read_to_string(&store_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        // Ensure built-in reference modules are present
        for builtin in builtin_modules() {
            if !loaded.iter().any(|m| m.id == builtin.id) {
                loaded.push(builtin);
            }
        }

        Self {
            store_path,
            modules: RwLock::new(loaded),
        }
    }

    pub fn list(&self) -> Vec<JsModuleInfo> {
        self.modules.read().clone()
    }

    pub fn upsert(&self, module: JsModuleInfo) -> CoreResult<JsModuleInfo> {
        // Quick syntax validation inside sandbox before persisting
        self.validate_script(&module.code)?;
        {
            let mut list = self.modules.write();
            if let Some(slot) = list.iter_mut().find(|m| m.id == module.id) {
                *slot = module.clone();
            } else {
                list.push(module.clone());
            }
        }
        self.persist()?;
        Ok(module)
    }

    pub fn toggle(&self, module_id: &str, enabled: bool) -> CoreResult<JsModuleInfo> {
        let updated = {
            let mut list = self.modules.write();
            let Some(m) = list.iter_mut().find(|m| m.id == module_id) else {
                return Err(CoreError::NotFound(format!("JS module {module_id}")));
            };
            m.enabled = enabled;
            m.clone()
        };
        self.persist()?;
        Ok(updated)
    }

    pub fn delete(&self, module_id: &str) -> CoreResult<()> {
        {
            let mut list = self.modules.write();
            list.retain(|m| m.id != module_id || m.builtin);
        }
        self.persist()
    }

    fn persist(&self) -> CoreResult<()> {
        let json = serde_json::to_string_pretty(&*self.modules.read())?;
        if let Some(parent) = self.store_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&self.store_path, json)?;
        Ok(())
    }

    fn validate_script(&self, code: &str) -> CoreResult<()> {
        let runtime = Runtime::new().map_err(|e| CoreError::Other(e.to_string()))?;
        runtime.set_memory_limit(16 * 1024 * 1024);
        runtime.set_max_stack_size(256 * 1024);
        let ctx = Context::full(&runtime).map_err(|e| CoreError::Other(e.to_string()))?;
        ctx.with(|ctx| -> CoreResult<()> {
            // Wrap in function body parse check so scripts don't execute side effects on save
            let check = format!("new Function('BitChord', 'input', {})", serde_json::to_string(code)?);
            let _: rquickjs::Value = ctx
                .eval(check)
                .map_err(|e| CoreError::InvalidInput(format!("JS syntax error: {e}")))?;
            Ok(())
        })
    }

    /// Executes a registered module in a fresh isolated QuickJS runtime with `input_json`.
    pub fn run_module(&self, module_id: &str, input_json: &str) -> CoreResult<JsModuleRunResult> {
        let module = self
            .modules
            .read()
            .iter()
            .find(|m| m.id == module_id)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(format!("JS module {module_id}")))?;

        let started = Instant::now();
        let res = execute_sandboxed_js(&module.id, &module.code, input_json);
        let elapsed_ms = started.elapsed().as_millis() as u64;

        match res {
            Ok((output, logs)) => {
                info!(module = %module.id, elapsed_ms, "Executed JS module");
                Ok(JsModuleRunResult {
                    module_id: module.id,
                    ok: true,
                    output,
                    logs,
                    elapsed_ms,
                })
            }
            Err((err_msg, logs)) => {
                warn!(module = %module.id, error = %err_msg, "JS module error");
                Ok(JsModuleRunResult {
                    module_id: module.id,
                    ok: false,
                    output: err_msg,
                    logs,
                    elapsed_ms,
                })
            }
        }
    }
}

pub fn execute_sandboxed_js(
    module_id: &str,
    code: &str,
    input_json: &str,
) -> Result<(String, Vec<String>), (String, Vec<String>)> {
    let logs = Arc::new(parking_lot::Mutex::new(Vec::<String>::new()));

    let runtime = Runtime::new().map_err(|e| (e.to_string(), vec![]))?;
    // Hard sandbox bounds: 16 MB heap, 256 KB stack
    runtime.set_memory_limit(16 * 1024 * 1024);
    runtime.set_max_stack_size(256 * 1024);

    let ctx = Context::full(&runtime).map_err(|e| (e.to_string(), vec![]))?;
    let logs_clone = Arc::clone(&logs);
    let mod_id = module_id.to_string();

    let eval_result: Result<String, String> = ctx.with(|ctx| {
        let globals = ctx.globals();

        // Expose `BitChord` host API object
        let api_obj = Object::new(ctx.clone()).map_err(|e| e.to_string())?;
        api_obj.set("version", "0.5.0-rs").map_err(|e| e.to_string())?;
        api_obj.set("moduleId", mod_id).map_err(|e| e.to_string())?;

        let log_sink = Arc::clone(&logs_clone);
        let log_fn = Function::new(ctx.clone(), move |msg: String| {
            let mut guard = log_sink.lock();
            if guard.len() < 64 {
                guard.push(msg);
            }
        })
        .map_err(|e| e.to_string())?;
        api_obj.set("log", log_fn).map_err(|e| e.to_string())?;

        globals.set("BitChord", api_obj).map_err(|e| e.to_string())?;

        let safe_input = serde_json::to_string(input_json).unwrap_or_else(|_| "\"{}\"".into());
        let wrapped = format!(
            r#"(function() {{
                const input = JSON.parse({safe_input});
                const __res = (function(BitChord, input) {{
                    {code}
                }})(BitChord, input);
                if (typeof __res === "undefined") return "undefined";
                if (typeof __res === "string") return __res;
                return JSON.stringify(__res, null, 2);
            }})()"#
        );

        ctx.eval::<String, _>(wrapped).map_err(|e| e.to_string())
    });

    let collected_logs = logs.lock().clone();
    match eval_result {
        Ok(output) => Ok((output, collected_logs)),
        Err(err) => Err((err, collected_logs)),
    }
}

fn builtin_modules() -> Vec<JsModuleInfo> {
    vec![
        JsModuleInfo {
            id: "builtin.smart_title_cleaner".into(),
            name: "Smart Title Cleaner".into(),
            version: "1.0.0".into(),
            author: "BitChord Core".into(),
            description: "Strips YouTube video noise like (Official Video) or [4K Remastered] before lyrics & scrobble lookups.".into(),
            enabled: true,
            hooks: vec!["transformTitle".into(), "onTrackChange".into()],
            builtin: true,
            code: r#"const raw = (input && input.title) ? String(input.title) : "Blinding Lights (Official Music Video) [4K]";
const cleaned = raw
  .replace(/\s*[\(\[]\s*(official|music video|lyric video|audio|4k|hd|remastered)[^\)\]]*[\)\]]/gi, "")
  .trim();
BitChord.log("Cleaned title: " + raw + " -> " + cleaned);
return { original: raw, cleaned, changed: raw !== cleaned };"#.into(),
        },
        JsModuleInfo {
            id: "builtin.camelot_dj_tagger".into(),
            name: "Camelot DJ Tag Formatter".into(),
            version: "1.0.0".into(),
            author: "BitChord Core".into(),
            description: "Formats AutoMix BPM and Camelot harmonic keys into DJ-friendly status strings.".into(),
            enabled: true,
            hooks: vec!["onAutoMixPlan".into()],
            builtin: true,
            code: r#"const bpm = Number((input && input.bpm) || 122);
const camelot = (input && input.camelot) || "8A";
const title = (input && input.title) || "Track";
const badge = "[" + Math.round(bpm) + " BPM · " + camelot + "] " + title;
BitChord.log("Generated DJ badge: " + badge);
return { badge, energyClass: bpm >= 124 ? "Peak Hour" : bpm >= 105 ? "Groove" : "Warmup" };"#.into(),
        },
        JsModuleInfo {
            id: "builtin.scrobble_filter".into(),
            name: "Scrobble Noise Filter".into(),
            version: "1.0.0".into(),
            author: "BitChord Core".into(),
            description: "Skips scrobbling short interludes (< 30s) and cleans '- Topic' suffixes from artist names.".into(),
            enabled: false,
            hooks: vec!["beforeScrobble".into()],
            builtin: true,
            code: r#"const artist = String((input && input.artist) || "The Weeknd - Topic").replace(/\s*-\s*Topic$/i, "");
const durationSecs = Number((input && input.durationSecs) || 200);
const allow = durationSecs >= 30;
BitChord.log("Scrobble decision for " + artist + ": " + (allow ? "ALLOW" : "SKIP"));
return { allow, normalizedArtist: artist, durationSecs };"#.into(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_sandboxed_rquickjs_module_with_logs_and_json_output() {
        let code = r#"
            BitChord.log("hello " + input.name);
            return { version: BitChord.version, upper: input.name.toUpperCase() };
        "#;
        let (out, logs) =
            execute_sandboxed_js("test.mod", code, r#"{"name":"bitchord"}"#).unwrap();
        assert_eq!(logs, vec!["hello bitchord"]);
        assert!(out.contains("\"BITCHORD\""));
        assert!(out.contains("0.5.0-rs"));
    }
}
