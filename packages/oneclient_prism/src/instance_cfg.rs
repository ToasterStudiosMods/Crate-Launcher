//! Prism Launcher / MultiMC `instance.cfg` INI parser and serializer.
//!
//! Mirrors `launcher/settings/INIFile.cpp`, `launcher/BaseInstance.cpp`, and
//! `launcher/minecraft/MinecraftInstance.cpp` including `ConfigVersion=1.3`
//! backwards-compatibility migration from legacy (unversioned, 1.1, 1.2) configs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{PrismError, PrismResult};

pub const CURRENT_CONFIG_VERSION: &str = "1.3";

/// Low-level key-value INI document compatible with Qt `QSettings::IniFormat`
/// and legacy MultiMC/Prism `instance.cfg` escaping rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IniDocument {
    pub entries: BTreeMap<String, String>,
}

impl IniDocument {
    pub fn parse(text: &str) -> Self {
        let mut raw_entries: Vec<(String, String)> = Vec::new();
        let mut config_version: Option<String> = None;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty()
                || line.starts_with('#')
                || line.starts_with(';')
                || (line.starts_with('[') && line.ends_with(']'))
            {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if key == "ConfigVersion" {
                config_version = Some(val.clone());
            }
            raw_entries.push((key, val));
        }

        let is_legacy = config_version.is_none();
        let mut entries = BTreeMap::new();
        for (key, val) in raw_entries {
            let decoded = if is_legacy {
                unescape_legacy(&val)
            } else {
                unescape_qsettings(&val)
            };
            entries.insert(key, decoded);
        }

        // ConfigVersion 1.1/1.2 migration: normalize Env & linkedInstances to JSON strings
        if matches!(config_version.as_deref(), Some("1.1") | Some("1.2") | None) {
            if let Some(env_val) = entries.get("Env").cloned() {
                if !env_val.trim_start().starts_with('{') && !env_val.is_empty() {
                    let mut map = BTreeMap::new();
                    for part in env_val.split(',') {
                        if let Some((ek, ev)) = part.split_once('=') {
                            map.insert(ek.trim().to_string(), ev.trim().to_string());
                        }
                    }
                    if let Ok(json) = serde_json::to_string(&map) {
                        entries.insert("Env".to_string(), json);
                    }
                }
            }
            if let Some(linked) = entries.get("linkedInstances").cloned() {
                if !linked.trim_start().starts_with('[') && !linked.is_empty() {
                    let list: Vec<String> = linked
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if let Ok(json) = serde_json::to_string(&list) {
                        entries.insert("linkedInstances".to_string(), json);
                    }
                }
            }
        }

        Self { entries }
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push_str("[General]\n");
        let mut all = self.entries.clone();
        all.insert(
            "ConfigVersion".to_string(),
            CURRENT_CONFIG_VERSION.to_string(),
        );
        for (k, v) in &all {
            out.push_str(k);
            out.push('=');
            out.push_str(&escape_qsettings(v));
            out.push('\n');
        }
        out
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn get_any(&self, keys: &[&str]) -> Option<&str> {
        for key in keys {
            if let Some(v) = self.get(key) {
                return Some(v);
            }
        }
        None
    }

    pub fn get_bool(&self, keys: &[&str], default: bool) -> bool {
        self.get_any(keys)
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
            .unwrap_or(default)
    }

    pub fn get_i64(&self, keys: &[&str], default: i64) -> i64 {
        self.get_any(keys)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(default)
    }

    pub fn get_u32(&self, keys: &[&str], default: u32) -> u32 {
        self.get_any(keys)
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(default)
    }

    pub fn set(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.entries.insert(key.into(), val.into());
    }

    pub fn set_bool(&mut self, key: impl Into<String>, val: bool) {
        self.entries
            .insert(key.into(), if val { "true" } else { "false" }.to_string());
    }
}

fn unescape_legacy(raw: &str) -> String {
    let trimmed = if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        &raw[1..raw.len() - 1]
    } else {
        raw
    };
    let mut out = String::with_capacity(trimmed.len());
    let mut chars = trimmed.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('#') => out.push('#'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape_qsettings(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else {
        raw.replace("\\n", "\n").replace("\\t", "\t")
    }
}

fn escape_qsettings(val: &str) -> String {
    let needs_quotes = val.contains([';', '=', ',', '"', '\n', '\r', '\t', '#'])
        || val.starts_with(' ')
        || val.ends_with(' ');
    if !needs_quotes {
        return val.to_string();
    }
    let mut out = String::with_capacity(val.len() + 2);
    out.push('"');
    for c in val.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub name: String,
    #[serde(rename = "filePath")]
    pub file_path: String,
    pub target: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManagedPackInfo {
    pub enabled: bool,
    /// `"flame"`, `"modrinth"`, `"atlauncher"`, `"ftb"`, etc.
    pub pack_type: String,
    pub pack_id: String,
    pub pack_name: String,
    pub version_id: String,
    pub version_name: String,
    pub url: String,
}

/// Complete typed representation of Prism Launcher's `instance.cfg`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrismInstanceConfig {
    pub instance_type: String,
    pub name: String,
    pub icon_key: String,
    pub notes: String,
    pub uuid: String,
    pub linked_instances: Vec<String>,
    pub shortcuts: Vec<ShortcutEntry>,

    // Playtime
    pub last_launch_time_ms: i64,
    pub total_time_played_secs: i64,
    pub last_time_played_secs: i64,
    pub count_game_time: bool,
    pub override_game_time: bool,
    pub show_game_time: bool,
    pub record_game_time: bool,

    // Commands
    pub override_commands: bool,
    pub pre_load_command: String,
    pub pre_launch_command: String,
    pub wrapper_command: String,
    pub post_exit_command: String,

    // Console
    pub override_console: bool,
    pub show_console: bool,
    pub auto_close_console: bool,
    pub show_console_on_error: bool,
    pub log_pre_post_output: bool,

    // Managed pack
    pub managed_pack: ManagedPackInfo,

    // Java
    pub override_java_location: bool,
    pub java_path: String,
    pub ignore_java_compatibility: bool,
    pub override_java_args: bool,
    pub jvm_args: String,
    pub automatic_java: bool,

    // Memory (MB)
    pub override_memory: bool,
    pub min_mem_alloc: u32,
    pub max_mem_alloc: u32,
    pub perm_gen: u32,

    // Window
    pub override_window: bool,
    pub launch_maximized: bool,
    pub minecraft_win_width: u32,
    pub minecraft_win_height: u32,

    // Environment
    pub override_env: bool,
    pub env: BTreeMap<String, String>,

    // Native workarounds & performance
    pub override_native_workarounds: bool,
    pub use_native_openal: bool,
    pub custom_openal_path: String,
    pub use_native_glfw: bool,
    pub custom_glfw_path: String,
    pub use_native_sdl: bool,
    pub custom_sdl_path: String,

    pub override_performance: bool,
    pub enable_feral_gamemode: bool,
    pub enable_mangohud: bool,
    pub use_discrete_gpu: bool,
    pub use_zink: bool,

    // Legacy & Quick join & Account
    pub override_legacy_settings: bool,
    pub online_fixes: bool,
    pub join_server_on_launch: bool,
    pub join_server_on_launch_address: String,
    pub join_world_on_launch: String,
    pub use_account_for_instance: bool,
    pub instance_account_id: String,
    pub global_data_packs_enabled: bool,
    pub global_data_packs_path: String,

    /// Extra/unknown keys preserved on round-trip
    pub extra: BTreeMap<String, String>,
}

impl Default for PrismInstanceConfig {
    fn default() -> Self {
        Self {
            instance_type: "OneSix".to_string(),
            name: "Unnamed Instance".to_string(),
            icon_key: "default".to_string(),
            notes: String::new(),
            uuid: Uuid::new_v4().simple().to_string(),
            linked_instances: Vec::new(),
            shortcuts: Vec::new(),
            last_launch_time_ms: 0,
            total_time_played_secs: 0,
            last_time_played_secs: 0,
            count_game_time: true,
            override_game_time: false,
            show_game_time: true,
            record_game_time: true,
            override_commands: false,
            pre_load_command: String::new(),
            pre_launch_command: String::new(),
            wrapper_command: String::new(),
            post_exit_command: String::new(),
            override_console: false,
            show_console: false,
            auto_close_console: false,
            show_console_on_error: true,
            log_pre_post_output: true,
            managed_pack: ManagedPackInfo::default(),
            override_java_location: false,
            java_path: String::new(),
            ignore_java_compatibility: false,
            override_java_args: false,
            jvm_args: String::new(),
            automatic_java: false,
            override_memory: false,
            min_mem_alloc: 512,
            max_mem_alloc: 4096,
            perm_gen: 128,
            override_window: false,
            launch_maximized: false,
            minecraft_win_width: 854,
            minecraft_win_height: 480,
            override_env: false,
            env: BTreeMap::new(),
            override_native_workarounds: false,
            use_native_openal: false,
            custom_openal_path: String::new(),
            use_native_glfw: false,
            custom_glfw_path: String::new(),
            use_native_sdl: false,
            custom_sdl_path: String::new(),
            override_performance: false,
            enable_feral_gamemode: false,
            enable_mangohud: false,
            use_discrete_gpu: false,
            use_zink: false,
            override_legacy_settings: false,
            online_fixes: false,
            join_server_on_launch: false,
            join_server_on_launch_address: String::new(),
            join_world_on_launch: String::new(),
            use_account_for_instance: false,
            instance_account_id: String::new(),
            global_data_packs_enabled: false,
            global_data_packs_path: String::new(),
            extra: BTreeMap::new(),
        }
    }
}

impl PrismInstanceConfig {
    pub fn from_ini_str(text: &str) -> PrismResult<Self> {
        let doc = IniDocument::parse(text);
        Self::from_ini(&doc)
    }

    pub fn from_ini(doc: &IniDocument) -> PrismResult<Self> {
        let instance_type = doc.get("InstanceType").unwrap_or("OneSix").to_string();
        if !instance_type.is_empty() && instance_type != "OneSix" {
            return Err(PrismError::UnsupportedInstanceType(instance_type));
        }

        let mut cfg = Self::default();
        cfg.instance_type = if instance_type.is_empty() {
            "OneSix".to_string()
        } else {
            instance_type
        };
        if let Some(name) = doc.get("name") {
            cfg.name = name.to_string();
        }
        if let Some(icon) = doc.get("iconKey") {
            cfg.icon_key = icon.to_string();
        }
        if let Some(notes) = doc.get("notes") {
            cfg.notes = notes.to_string();
        }
        if let Some(uuid) = doc.get("uuid").filter(|u| !u.is_empty()) {
            cfg.uuid = uuid.to_string();
        }
        if let Some(linked) = doc.get("linkedInstances") {
            if let Ok(parsed) = serde_json::from_str::<Vec<String>>(linked) {
                cfg.linked_instances = parsed;
            }
        }
        if let Some(shortcuts) = doc.get("shortcuts") {
            if let Ok(parsed) = serde_json::from_str::<Vec<ShortcutEntry>>(shortcuts) {
                cfg.shortcuts = parsed;
            }
        }

        cfg.last_launch_time_ms = doc.get_i64(&["lastLaunchTime"], 0);
        cfg.total_time_played_secs = doc.get_i64(&["totalTimePlayed"], 0).max(0);
        cfg.last_time_played_secs = doc.get_i64(&["lastTimePlayed"], 0).max(0);
        cfg.count_game_time = doc.get_bool(&["CountGameTime"], true);
        cfg.override_game_time = doc.get_bool(&["OverrideGameTime"], false);
        cfg.show_game_time = doc.get_bool(&["ShowGameTime"], true);
        cfg.record_game_time = doc.get_bool(&["RecordGameTime"], true);

        cfg.override_commands = doc.get_bool(&["OverrideCommands", "OverrideLaunchCmd"], false);
        cfg.pre_load_command = doc
            .get_any(&["PreLoadCommand", "PreLoadCmd"])
            .unwrap_or_default()
            .to_string();
        cfg.pre_launch_command = doc
            .get_any(&["PreLaunchCommand", "PreLaunchCmd"])
            .unwrap_or_default()
            .to_string();
        cfg.wrapper_command = doc.get("WrapperCommand").unwrap_or_default().to_string();
        cfg.post_exit_command = doc
            .get_any(&["PostExitCommand", "PostExitCmd"])
            .unwrap_or_default()
            .to_string();

        cfg.override_console = doc.get_bool(&["OverrideConsole"], false);
        cfg.show_console = doc.get_bool(&["ShowConsole"], false);
        cfg.auto_close_console = doc.get_bool(&["AutoCloseConsole"], false);
        cfg.show_console_on_error = doc.get_bool(&["ShowConsoleOnError"], true);
        cfg.log_pre_post_output = doc.get_bool(&["LogPrePostOutput"], true);

        cfg.managed_pack = ManagedPackInfo {
            enabled: doc.get_bool(&["ManagedPack"], false),
            pack_type: doc.get("ManagedPackType").unwrap_or_default().to_string(),
            pack_id: doc.get("ManagedPackID").unwrap_or_default().to_string(),
            pack_name: doc.get("ManagedPackName").unwrap_or_default().to_string(),
            version_id: doc
                .get("ManagedPackVersionID")
                .unwrap_or_default()
                .to_string(),
            version_name: doc
                .get("ManagedPackVersionName")
                .unwrap_or_default()
                .to_string(),
            url: doc.get("ManagedPackURL").unwrap_or_default().to_string(),
        };

        cfg.override_java_location = doc.get_bool(&["OverrideJavaLocation"], false);
        cfg.java_path = doc.get("JavaPath").unwrap_or_default().to_string();
        cfg.ignore_java_compatibility = doc.get_bool(&["IgnoreJavaCompatibility"], false);
        cfg.override_java_args = doc.get_bool(&["OverrideJavaArgs"], false);
        cfg.jvm_args = doc.get("JvmArgs").unwrap_or_default().to_string();
        cfg.automatic_java = doc.get_bool(&["AutomaticJava"], false);

        cfg.override_memory = doc.get_bool(&["OverrideMemory"], false);
        cfg.min_mem_alloc = doc.get_u32(&["MinMemAlloc", "MinMemoryAlloc"], 512);
        cfg.max_mem_alloc = doc.get_u32(&["MaxMemAlloc", "MaxMemoryAlloc"], 4096);
        cfg.perm_gen = doc.get_u32(&["PermGen"], 128);

        cfg.override_window = doc.get_bool(&["OverrideWindow"], false);
        cfg.launch_maximized = doc.get_bool(&["LaunchMaximized", "MCWindowMaximize"], false);
        cfg.minecraft_win_width = doc.get_u32(&["MinecraftWinWidth", "MCWindowWidth"], 854);
        cfg.minecraft_win_height = doc.get_u32(&["MinecraftWinHeight", "MCWindowHeight"], 480);

        cfg.override_env = doc.get_bool(&["OverrideEnv"], false);
        if let Some(env_json) = doc.get("Env") {
            if let Ok(parsed) = serde_json::from_str::<BTreeMap<String, String>>(env_json) {
                cfg.env = parsed;
            }
        }

        cfg.override_native_workarounds = doc.get_bool(&["OverrideNativeWorkarounds"], false);
        cfg.use_native_openal = doc.get_bool(&["UseNativeOpenAL"], false);
        cfg.custom_openal_path = doc.get("CustomOpenALPath").unwrap_or_default().to_string();
        cfg.use_native_glfw = doc.get_bool(&["UseNativeGLFW"], false);
        cfg.custom_glfw_path = doc.get("CustomGLFWPath").unwrap_or_default().to_string();
        cfg.use_native_sdl = doc.get_bool(&["UseNativeSDL"], false);
        cfg.custom_sdl_path = doc.get("CustomSDLPath").unwrap_or_default().to_string();

        cfg.override_performance = doc.get_bool(&["OverridePerformance"], false);
        cfg.enable_feral_gamemode = doc.get_bool(&["EnableFeralGamemode"], false);
        cfg.enable_mangohud = doc.get_bool(&["EnableMangoHud"], false);
        cfg.use_discrete_gpu = doc.get_bool(&["UseDiscreteGpu"], false);
        cfg.use_zink = doc.get_bool(&["UseZink"], false);

        cfg.override_legacy_settings = doc.get_bool(&["OverrideLegacySettings"], false);
        cfg.online_fixes = doc.get_bool(&["OnlineFixes"], false);

        cfg.join_server_on_launch = doc.get_bool(&["JoinServerOnLaunch"], false);
        cfg.join_server_on_launch_address = doc
            .get("JoinServerOnLaunchAddress")
            .unwrap_or_default()
            .to_string();
        cfg.join_world_on_launch = doc.get("JoinWorldOnLaunch").unwrap_or_default().to_string();
        cfg.use_account_for_instance = doc.get_bool(&["UseAccountForInstance"], false);
        cfg.instance_account_id = doc.get("InstanceAccountId").unwrap_or_default().to_string();
        cfg.global_data_packs_enabled = doc.get_bool(&["GlobalDataPacksEnabled"], false);
        cfg.global_data_packs_path = doc
            .get("GlobalDataPacksPath")
            .unwrap_or_default()
            .to_string();

        // Preserve any extra keys we don't explicitly model
        const KNOWN_KEYS: &[&str] = &[
            "ConfigVersion",
            "InstanceType",
            "name",
            "iconKey",
            "notes",
            "uuid",
            "linkedInstances",
            "shortcuts",
            "lastLaunchTime",
            "totalTimePlayed",
            "lastTimePlayed",
            "CountGameTime",
            "OverrideGameTime",
            "ShowGameTime",
            "RecordGameTime",
            "OverrideCommands",
            "OverrideLaunchCmd",
            "PreLoadCommand",
            "PreLoadCmd",
            "PreLaunchCommand",
            "PreLaunchCmd",
            "WrapperCommand",
            "PostExitCommand",
            "PostExitCmd",
            "OverrideConsole",
            "ShowConsole",
            "AutoCloseConsole",
            "ShowConsoleOnError",
            "LogPrePostOutput",
            "ManagedPack",
            "ManagedPackType",
            "ManagedPackID",
            "ManagedPackName",
            "ManagedPackVersionID",
            "ManagedPackVersionName",
            "ManagedPackURL",
            "OverrideJavaLocation",
            "JavaPath",
            "IgnoreJavaCompatibility",
            "OverrideJavaArgs",
            "JvmArgs",
            "AutomaticJava",
            "OverrideMemory",
            "MinMemAlloc",
            "MinMemoryAlloc",
            "MaxMemAlloc",
            "MaxMemoryAlloc",
            "PermGen",
            "OverrideWindow",
            "LaunchMaximized",
            "MCWindowMaximize",
            "MinecraftWinWidth",
            "MCWindowWidth",
            "MinecraftWinHeight",
            "MCWindowHeight",
            "OverrideEnv",
            "Env",
            "OverrideNativeWorkarounds",
            "UseNativeOpenAL",
            "CustomOpenALPath",
            "UseNativeGLFW",
            "CustomGLFWPath",
            "UseNativeSDL",
            "CustomSDLPath",
            "OverridePerformance",
            "EnableFeralGamemode",
            "EnableMangoHud",
            "UseDiscreteGpu",
            "UseZink",
            "OverrideLegacySettings",
            "OnlineFixes",
            "JoinServerOnLaunch",
            "JoinServerOnLaunchAddress",
            "JoinWorldOnLaunch",
            "UseAccountForInstance",
            "InstanceAccountId",
            "GlobalDataPacksEnabled",
            "GlobalDataPacksPath",
        ];
        for (k, v) in &doc.entries {
            if !KNOWN_KEYS.contains(&k.as_str()) {
                cfg.extra.insert(k.clone(), v.clone());
            }
        }

        Ok(cfg)
    }

    pub fn to_ini(&self) -> IniDocument {
        let mut doc = IniDocument {
            entries: self.extra.clone(),
        };
        doc.set("InstanceType", &self.instance_type);
        doc.set("name", &self.name);
        doc.set("iconKey", &self.icon_key);
        if !self.notes.is_empty() {
            doc.set("notes", &self.notes);
        }
        doc.set("uuid", &self.uuid);
        if !self.linked_instances.is_empty() {
            if let Ok(j) = serde_json::to_string(&self.linked_instances) {
                doc.set("linkedInstances", j);
            }
        }
        if !self.shortcuts.is_empty() {
            if let Ok(j) = serde_json::to_string(&self.shortcuts) {
                doc.set("shortcuts", j);
            }
        }
        if self.last_launch_time_ms > 0 {
            doc.set("lastLaunchTime", self.last_launch_time_ms.to_string());
        }
        if self.total_time_played_secs > 0 {
            doc.set("totalTimePlayed", self.total_time_played_secs.to_string());
        }
        if self.last_time_played_secs > 0 {
            doc.set("lastTimePlayed", self.last_time_played_secs.to_string());
        }
        if self.override_commands {
            doc.set_bool("OverrideCommands", true);
            if !self.pre_load_command.is_empty() {
                doc.set("PreLoadCommand", &self.pre_load_command);
            }
            if !self.pre_launch_command.is_empty() {
                doc.set("PreLaunchCommand", &self.pre_launch_command);
            }
            if !self.wrapper_command.is_empty() {
                doc.set("WrapperCommand", &self.wrapper_command);
            }
            if !self.post_exit_command.is_empty() {
                doc.set("PostExitCommand", &self.post_exit_command);
            }
        }
        if self.override_console {
            doc.set_bool("OverrideConsole", true);
            doc.set_bool("ShowConsole", self.show_console);
            doc.set_bool("AutoCloseConsole", self.auto_close_console);
            doc.set_bool("ShowConsoleOnError", self.show_console_on_error);
            doc.set_bool("LogPrePostOutput", self.log_pre_post_output);
        }
        if self.managed_pack.enabled {
            doc.set_bool("ManagedPack", true);
            doc.set("ManagedPackType", &self.managed_pack.pack_type);
            doc.set("ManagedPackID", &self.managed_pack.pack_id);
            doc.set("ManagedPackName", &self.managed_pack.pack_name);
            doc.set("ManagedPackVersionID", &self.managed_pack.version_id);
            doc.set("ManagedPackVersionName", &self.managed_pack.version_name);
            if !self.managed_pack.url.is_empty() {
                doc.set("ManagedPackURL", &self.managed_pack.url);
            }
        }
        if self.override_java_location {
            doc.set_bool("OverrideJavaLocation", true);
            doc.set("JavaPath", &self.java_path);
            doc.set_bool("IgnoreJavaCompatibility", self.ignore_java_compatibility);
        }
        if self.override_java_args {
            doc.set_bool("OverrideJavaArgs", true);
            doc.set("JvmArgs", &self.jvm_args);
        }
        if self.automatic_java {
            doc.set_bool("AutomaticJava", true);
        }
        if self.override_memory {
            doc.set_bool("OverrideMemory", true);
            doc.set("MinMemAlloc", self.min_mem_alloc.to_string());
            doc.set("MaxMemAlloc", self.max_mem_alloc.to_string());
            doc.set("PermGen", self.perm_gen.to_string());
        }
        if self.override_window {
            doc.set_bool("OverrideWindow", true);
            doc.set_bool("LaunchMaximized", self.launch_maximized);
            doc.set("MinecraftWinWidth", self.minecraft_win_width.to_string());
            doc.set("MinecraftWinHeight", self.minecraft_win_height.to_string());
        }
        if self.override_env {
            doc.set_bool("OverrideEnv", true);
            if let Ok(j) = serde_json::to_string(&self.env) {
                doc.set("Env", j);
            }
        }
        if self.override_native_workarounds {
            doc.set_bool("OverrideNativeWorkarounds", true);
            doc.set_bool("UseNativeOpenAL", self.use_native_openal);
            doc.set("CustomOpenALPath", &self.custom_openal_path);
            doc.set_bool("UseNativeGLFW", self.use_native_glfw);
            doc.set("CustomGLFWPath", &self.custom_glfw_path);
            doc.set_bool("UseNativeSDL", self.use_native_sdl);
            doc.set("CustomSDLPath", &self.custom_sdl_path);
        }
        if self.override_performance {
            doc.set_bool("OverridePerformance", true);
            doc.set_bool("EnableFeralGamemode", self.enable_feral_gamemode);
            doc.set_bool("EnableMangoHud", self.enable_mangohud);
            doc.set_bool("UseDiscreteGpu", self.use_discrete_gpu);
            doc.set_bool("UseZink", self.use_zink);
        }
        if self.override_legacy_settings {
            doc.set_bool("OverrideLegacySettings", true);
            doc.set_bool("OnlineFixes", self.online_fixes);
        }
        if self.join_server_on_launch {
            doc.set_bool("JoinServerOnLaunch", true);
            doc.set(
                "JoinServerOnLaunchAddress",
                &self.join_server_on_launch_address,
            );
        }
        if !self.join_world_on_launch.is_empty() {
            doc.set("JoinWorldOnLaunch", &self.join_world_on_launch);
        }
        if self.use_account_for_instance {
            doc.set_bool("UseAccountForInstance", true);
            doc.set("InstanceAccountId", &self.instance_account_id);
        }
        if self.global_data_packs_enabled {
            doc.set_bool("GlobalDataPacksEnabled", true);
            doc.set("GlobalDataPacksPath", &self.global_data_packs_path);
        }
        doc
    }

    pub fn to_ini_string(&self) -> String {
        self.to_ini().serialize()
    }

    pub async fn load(path: &Path) -> PrismResult<Self> {
        let text = tokio::fs::read_to_string(path).await?;
        Self::from_ini_str(&text)
    }

    pub async fn save(&self, path: &Path) -> PrismResult<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(path, self.to_ini_string()).await?;
        Ok(())
    }

    /// Resolves the game root directory following `MinecraftInstance.cpp:372-381`:
    /// `<instanceRoot>/.minecraft` if it exists and `minecraft/` does not; otherwise `<instanceRoot>/minecraft`.
    pub fn resolve_game_root(instance_root: &Path) -> PathBuf {
        let dot_mc = instance_root.join(".minecraft");
        let mc = instance_root.join("minecraft");
        if dot_mc.is_dir() && !mc.is_dir() {
            dot_mc
        } else {
            mc
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_prism_instance_cfg() {
        let legacy = r#"
# Legacy MultiMC config
InstanceType=OneSix
name=Beta 1.7.3 Nostalgia
iconKey=grass
notes="Line 1\nLine 2"
OverrideLaunchCmd=true
PreLaunchCmd=echo hi
WrapperCommand=gamemoderun
OverrideMemory=true
MinMemoryAlloc=1024
MaxMemoryAlloc=4096
OverrideEnv=true
Env=FOO=bar,BAZ=qux
OverrideLegacySettings=true
OnlineFixes=true
"#;
        let parsed = PrismInstanceConfig::from_ini_str(legacy).unwrap();
        assert_eq!(parsed.name, "Beta 1.7.3 Nostalgia");
        assert_eq!(parsed.notes, "Line 1\nLine 2");
        assert!(parsed.override_commands);
        assert_eq!(parsed.pre_launch_command, "echo hi");
        assert_eq!(parsed.wrapper_command, "gamemoderun");
        assert_eq!(parsed.min_mem_alloc, 1024);
        assert_eq!(parsed.max_mem_alloc, 4096);
        assert_eq!(parsed.env.get("FOO").map(String::as_str), Some("bar"));
        assert!(parsed.online_fixes);

        let serialized = parsed.to_ini_string();
        assert!(serialized.contains("ConfigVersion=1.3"));
        let reparsed = PrismInstanceConfig::from_ini_str(&serialized).unwrap();
        assert_eq!(reparsed.name, parsed.name);
        assert_eq!(reparsed.notes, parsed.notes);
        assert_eq!(reparsed.env, parsed.env);
        assert_eq!(reparsed.online_fixes, parsed.online_fixes);
    }
}
