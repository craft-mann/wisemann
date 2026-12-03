//! `settings.json`: typed, validated, written atomically. The file is the source of truth and is
//! re-read on every call, so edits (and the app's own writes) apply without a restart.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};
use wm_types::{AppError, AppResult, ErrorCode, Settings, AGENT_SETTING_KEYS};

use crate::internal;

#[derive(Clone)]
pub struct SettingsFile {
    path: PathBuf,
    /// Serialises read-modify-write.
    lock: Arc<Mutex<()>>,
}

impl SettingsFile {
    pub fn new(data_dir: &Path) -> SettingsFile {
        SettingsFile {
            path: data_dir.join("settings.json"),
            lock: Arc::default(),
        }
    }

    /// The current settings. A missing file gives defaults; an unreadable one gives defaults too and
    /// is kept as `settings.json.bad` so nothing is lost (agent access then stays off).
    pub fn load(&self) -> Settings {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(s) => s,
            Err(_) => {
                let _ = std::fs::rename(&self.path, self.path.with_extension("json.bad"));
                Settings::default()
            }
        }
    }

    /// Merge `patch` (a JSON object of changed keys) into the settings, validate, and save.
    /// `allow_agent_keys` is true only for the desktop app: an agent can't change its own permissions.
    pub fn update(&self, patch: &Value, allow_agent_keys: bool) -> AppResult<Settings> {
        let Some(patch) = patch.as_object() else {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "settings patch must be an object",
            ));
        };
        if !allow_agent_keys {
            if let Some(k) = AGENT_SETTING_KEYS.iter().find(|k| patch.contains_key(**k)) {
                return Err(AppError::new(
                    ErrorCode::PermissionDenied,
                    format!("only the app can change `{k}`"),
                ));
            }
        }
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let current = self.load();
        let mut merged: Map<String, Value> =
            match serde_json::to_value(&current).map_err(internal)? {
                Value::Object(m) => m,
                _ => unreachable!("Settings serialises to an object"),
            };
        for (k, v) in patch {
            if !merged.contains_key(k) {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    format!("unknown setting `{k}`"),
                ));
            }
            merged.insert(k.clone(), v.clone());
        }
        let next: Settings = serde_json::from_value(Value::Object(merged))
            .map_err(|e| AppError::new(ErrorCode::InvalidInput, e.to_string()))?;
        validate(&next)?;
        self.write(&next)?;
        Ok(next)
    }

    fn write(&self, s: &Settings) -> AppResult<()> {
        let tmp = self.path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(s).map_err(internal)?;
        std::fs::write(&tmp, text).map_err(internal)?;
        std::fs::rename(&tmp, &self.path).map_err(internal)
    }
}

fn validate(s: &Settings) -> AppResult<()> {
    if s.global_shortcut.trim().is_empty() {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "global_shortcut must not be empty",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wm_types::{Locale, Theme, ToolPolicy};

    fn file() -> (tempfile::TempDir, SettingsFile) {
        let d = tempfile::tempdir().unwrap();
        let f = SettingsFile::new(d.path());
        (d, f)
    }

    #[test]
    fn missing_file_gives_private_defaults() {
        let (_d, f) = file();
        assert!(!f.load().agent_access);
    }

    #[test]
    fn careful_mode_is_on_by_default_and_can_be_switched_off_by_anyone() {
        let (_d, f) = file();
        assert!(f.load().careful);
        // Not an agent-only key: the CLI and MCP can change it like the app.
        f.update(&json!({"careful": false}), false).unwrap();
        assert!(!f.load().careful);
        f.update(&json!({"careful": true}), false).unwrap();
        assert!(f.load().careful);
    }

    #[test]
    fn theme_and_locale_persist() {
        let (_d, f) = file();
        f.update(&json!({"theme": "dark", "locale": "vi"}), false)
            .unwrap();
        let s = f.load();
        assert_eq!((s.theme, s.locale), (Theme::Dark, Locale::Vi)); // FR-SET-01, FR-SET-02
    }

    #[test]
    fn bad_values_and_unknown_keys_are_rejected_without_writing() {
        let (_d, f) = file();
        assert_eq!(
            f.update(&json!({"theme": "purple"}), false)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            f.update(&json!({"nope": 1}), false).unwrap_err().code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            f.update(&json!({"global_shortcut": " "}), false)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(f.load(), Settings::default());
    }

    #[test]
    fn agents_cannot_change_their_own_permissions() {
        let (_d, f) = file();
        let e = f.update(&json!({"agent_access": true}), false).unwrap_err();
        assert_eq!(e.code, ErrorCode::PermissionDenied);
        let e = f
            .update(&json!({"tool_policy": {"search": "allow"}}), false)
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::PermissionDenied);
        f.update(
            &json!({"agent_access": true, "tool_policy": {"search": "ask"}}),
            true,
        )
        .unwrap();
        let s = f.load();
        assert!(s.agent_access);
        assert_eq!(s.tool_policy["search"], ToolPolicy::Ask);
    }

    #[test]
    fn a_corrupt_file_is_kept_aside_and_defaults_apply() {
        let (d, f) = file();
        std::fs::write(d.path().join("settings.json"), "{ not json").unwrap();
        assert_eq!(f.load(), Settings::default());
        assert!(d.path().join("settings.json.bad").exists());
    }
}
