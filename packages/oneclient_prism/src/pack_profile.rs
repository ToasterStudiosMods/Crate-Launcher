//! `mmc-pack.json`, `instgroups.json`, and `patches/*.json` management.
//!
//! Mirrors `launcher/minecraft/PackProfile.cpp`, `Component.cpp`,
//! `ComponentUpdateTask.cpp`, and `InstanceList.cpp`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::meta::{Library, PrismVersion, VersionFile, VersionRequirement};
use crate::{PrismError, PrismResult};

/// Known mutually-exclusive modloader UIDs (LiteLoader is NOT mutually exclusive with Forge).
pub const KNOWN_MODLOADERS: &[&str] = &[
    "net.neoforged",
    "net.minecraftforge",
    "net.fabricmc.fabric-loader",
    "org.quiltmc.quilt-loader",
    "com.mumfrey.liteloader",
];

pub const EXCLUSIVE_MODLOADERS: &[&str] = &[
    "net.neoforged",
    "net.minecraftforge",
    "net.fabricmc.fabric-loader",
    "org.quiltmc.quilt-loader",
];

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackComponent {
    pub uid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(
        rename = "cachedName",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cached_name: Option<String>,
    #[serde(
        rename = "cachedVersion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cached_version: Option<String>,
    #[serde(
        rename = "cachedRequires",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub cached_requires: Vec<VersionRequirement>,
    #[serde(
        rename = "cachedConflicts",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub cached_conflicts: Vec<VersionRequirement>,
    /// Prism C++ writes `cachedVolatile`, while some old files use `volatile`.
    #[serde(
        rename = "cachedVolatile",
        alias = "volatile",
        default,
        skip_serializing_if = "is_false"
    )]
    pub cached_volatile: bool,
    #[serde(
        rename = "dependencyOnly",
        default,
        skip_serializing_if = "is_false"
    )]
    pub dependency_only: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub important: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub disabled: bool,
}

impl PackComponent {
    pub fn new(uid: impl Into<String>, version: impl Into<String>) -> Self {
        let uid = uid.into();
        let version = version.into();
        let important = uid == "net.minecraft";
        Self {
            uid,
            version: Some(version.clone()),
            cached_version: Some(version),
            important,
            ..Default::default()
        }
    }

    pub fn effective_version(&self) -> Option<&str> {
        self.version
            .as_deref()
            .filter(|v| !v.is_empty())
            .or_else(|| self.cached_version.as_deref().filter(|v| !v.is_empty()))
    }

    pub fn display_name(&self) -> &str {
        self.cached_name
            .as_deref()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(&self.uid)
    }

    /// Important and dependency-only components cannot be disabled (`Component.cpp:175-186`).
    pub fn is_enabled(&self) -> bool {
        if self.important || self.dependency_only {
            true
        } else {
            !self.disabled
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackProfile {
    #[serde(rename = "formatVersion", default = "default_format_version")]
    pub format_version: u32,
    #[serde(default)]
    pub components: Vec<PackComponent>,
}

fn default_format_version() -> u32 {
    1
}

impl Default for PackProfile {
    fn default() -> Self {
        Self {
            format_version: 1,
            components: Vec::new(),
        }
    }
}

impl PackProfile {
    pub fn from_json_str(text: &str) -> PrismResult<Self> {
        let mut pack: Self = serde_json::from_str(text)?;
        if pack.format_version != 1 {
            return Err(PrismError::InvalidFormat(format!(
                "unsupported mmc-pack.json formatVersion: {}",
                pack.format_version
            )));
        }
        // Deduplicate by uid (first wins) and enforce important/dependencyOnly enabled invariant
        let mut seen = HashSet::new();
        pack.components.retain_mut(|c| {
            if c.important || c.dependency_only {
                c.disabled = false;
            }
            seen.insert(c.uid.clone())
        });
        Ok(pack)
    }

    pub fn to_json_string(&self) -> PrismResult<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub async fn load(path: &Path) -> PrismResult<Self> {
        let text = tokio::fs::read_to_string(path).await?;
        Self::from_json_str(&text)
    }

    pub async fn save(&self, path: &Path) -> PrismResult<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(path, self.to_json_string()?).await?;
        Ok(())
    }

    pub fn minecraft_version(&self) -> Option<&str> {
        self.components
            .iter()
            .find(|c| c.uid == "net.minecraft")
            .and_then(PackComponent::effective_version)
    }

    pub fn get(&self, uid: &str) -> Option<&PackComponent> {
        self.components.iter().find(|c| c.uid == uid)
    }

    pub fn get_mut(&mut self, uid: &str) -> Option<&mut PackComponent> {
        self.components.iter_mut().find(|c| c.uid == uid)
    }

    pub fn set_component(&mut self, component: PackComponent) {
        if let Some(existing) = self.get_mut(&component.uid) {
            *existing = component;
        } else {
            self.components.push(component);
        }
    }

    pub fn remove_component(&mut self, uid: &str) -> bool {
        let before = self.components.len();
        self.components.retain(|c| c.uid != uid);
        self.components.len() != before
    }

    pub fn move_component(&mut self, uid: &str, delta: isize) -> bool {
        let Some(idx) = self.components.iter().position(|c| c.uid == uid) else {
            return false;
        };
        let target = idx as isize + delta;
        if target < 0 || target >= self.components.len() as isize {
            return false;
        }
        let item = self.components.remove(idx);
        self.components.insert(target as usize, item);
        true
    }

    /// Resolves `requires` and `conflicts` across enabled components (`ComponentUpdateTask.cpp:263-572`).
    /// Injects missing required dependencies (such as LWJGL / intermediary / hashed) before their first dependee
    /// and prunes stale `dependencyOnly && cachedVolatile` entries.
    pub fn resolve_dependencies(&mut self) -> PrismResult<()> {
        // 1. Check mutually exclusive modloader conflicts
        let active_exclusive: Vec<String> = self
            .components
            .iter()
            .filter(|c| c.is_enabled() && EXCLUSIVE_MODLOADERS.contains(&c.uid.as_str()))
            .map(|c| c.uid.clone())
            .collect();
        if active_exclusive.len() > 1 {
            return Err(PrismError::DependencyConflict(format!(
                "conflicting mod loaders enabled: {}",
                active_exclusive.join(", ")
            )));
        }

        // 2. Collect requirements (equals vs suggests) and first dependee index
        let mut required_equals: HashMap<String, String> = HashMap::new();
        let mut required_suggests: HashMap<String, String> = HashMap::new();
        let mut first_dependee: HashMap<String, usize> = HashMap::new();
        let mut required_uids: HashSet<String> = HashSet::new();

        for (idx, comp) in self.components.iter().enumerate() {
            if !comp.is_enabled() {
                continue;
            }
            for req in &comp.cached_requires {
                required_uids.insert(req.uid.clone());
                first_dependee.entry(req.uid.clone()).or_insert(idx);

                if let Some(eq) = req.equals.as_deref().filter(|s| !s.is_empty()) {
                    if let Some(prev) = required_equals.get(&req.uid) {
                        if prev != eq {
                            return Err(PrismError::DependencyConflict(format!(
                                "component {} requires {} == {}, conflicting with {}",
                                comp.uid, req.uid, eq, prev
                            )));
                        }
                    } else {
                        required_equals.insert(req.uid.clone(), eq.to_string());
                    }
                }
                if let Some(sug) = req.suggests.as_deref().filter(|s| !s.is_empty()) {
                    let replace = required_suggests
                        .get(&req.uid)
                        .is_none_or(|cur| PrismVersion::parse(sug) > PrismVersion::parse(cur));
                    if replace {
                        required_suggests.insert(req.uid.clone(), sug.to_string());
                    }
                }
            }
        }

        // 3. Prune unused dependencyOnly && cachedVolatile components
        self.components.retain(|c| {
            !(c.dependency_only && c.cached_volatile && !required_uids.contains(&c.uid))
        });

        let mc_ver = self.minecraft_version().map(str::to_string);

        // 4. Update or inject missing required components
        let mut to_insert: Vec<(usize, PackComponent)> = Vec::new();
        for uid in required_uids {
            let desired_ver = required_equals
                .get(&uid)
                .cloned()
                .or_else(|| required_suggests.get(&uid).cloned())
                .or_else(|| fallback_dependency_version(&uid, mc_ver.as_deref()));

            if let Some(existing) = self.get_mut(&uid) {
                if let Some(eq) = required_equals.get(&uid) {
                    existing.version = Some(eq.clone());
                    existing.cached_version = Some(eq.clone());
                } else if existing.dependency_only {
                    if let Some(ver) = desired_ver {
                        existing.version = Some(ver.clone());
                        existing.cached_version = Some(ver);
                    }
                }
            } else {
                let insert_at = first_dependee.get(&uid).copied().unwrap_or(0);
                let comp = PackComponent {
                    uid: uid.clone(),
                    version: desired_ver.clone(),
                    cached_version: desired_ver,
                    cached_volatile: true,
                    dependency_only: true,
                    ..Default::default()
                };
                to_insert.push((insert_at, comp));
            }
        }

        // Insert from lowest index upwards, adjusting offset
        to_insert.sort_by_key(|(idx, _)| *idx);
        for (offset, (idx, comp)) in to_insert.into_iter().enumerate() {
            let pos = (idx + offset).min(self.components.len());
            self.components.insert(pos, comp);
        }

        Ok(())
    }
}

fn fallback_dependency_version(uid: &str, mc_version: Option<&str>) -> Option<String> {
    match uid {
        "org.lwjgl" => Some("2.9.1".to_string()),
        "org.lwjgl3" => Some("3.1.2".to_string()),
        "net.fabricmc.intermediary" | "org.quiltmc.hashed" => mc_version.map(str::to_string),
        _ => None,
    }
}

/// Builds a custom `patches/custom.jarmod.<uuid>.json` VersionFile matching `PackProfile.cpp:798-849`.
pub fn build_jarmod_patch(display_name: &str, filename: &str) -> (String, VersionFile) {
    let id = Uuid::new_v4().simple().to_string();
    let uid = format!("custom.jarmod.{id}");
    let lib = Library {
        name: format!("custom.jarmods:{id}:1"),
        mmc_hint: Some("local".to_string()),
        mmc_filename: Some(filename.to_string()),
        mmc_displayname: Some(display_name.to_string()),
        ..Default::default()
    };
    let vf = VersionFile {
        format_version: 1,
        uid: uid.clone(),
        name: display_name.to_string(),
        version: Some("1".to_string()),
        jar_mods: vec![lib],
        ..Default::default()
    };
    (uid, vf)
}

/// Builds a custom `patches/customjar.json` VersionFile matching `PackProfile::installCustomJar_internal`.
pub fn build_custom_jar_patch(display_name: &str) -> VersionFile {
    let lib = Library {
        name: "custom:customjar:1".to_string(),
        mmc_hint: Some("local".to_string()),
        mmc_filename: Some("customjar-1.jar".to_string()),
        mmc_displayname: Some(display_name.to_string()),
        ..Default::default()
    };
    VersionFile {
        format_version: 1,
        uid: "customjar".to_string(),
        name: display_name.to_string(),
        version: Some("1".to_string()),
        main_jar: Some(lib),
        ..Default::default()
    }
}

/// Builds a custom `patches/custom.agent.<uuid>.json` VersionFile matching `PackProfile::installAgents_internal`.
pub fn build_agent_patch(
    display_name: &str,
    filename: &str,
    argument: Option<String>,
) -> (String, VersionFile) {
    let id = Uuid::new_v4().simple().to_string();
    let uid = format!("custom.agent.{id}");
    let agent = crate::meta::JavaAgent {
        library: Library {
            name: format!("custom.agents:{id}:1"),
            mmc_hint: Some("local".to_string()),
            mmc_filename: Some(filename.to_string()),
            mmc_displayname: Some(display_name.to_string()),
            ..Default::default()
        },
        argument,
    };
    let vf = VersionFile {
        format_version: 1,
        uid: uid.clone(),
        name: display_name.to_string(),
        version: Some("1".to_string()),
        agents: vec![agent],
        ..Default::default()
    };
    (uid, vf)
}

// =============================================================================
// instgroups.json (Instance Groups)
// =============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstGroup {
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default)]
    pub instances: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UngroupedState {
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstGroupsFile {
    #[serde(rename = "formatVersion", default = "default_groups_format_version")]
    pub format_version: String,
    #[serde(default)]
    pub groups: BTreeMap<String, InstGroup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ungrouped: Option<UngroupedState>,
}

fn default_groups_format_version() -> String {
    "1".to_string()
}

impl Default for InstGroupsFile {
    fn default() -> Self {
        Self {
            format_version: "1".to_string(),
            groups: BTreeMap::new(),
            ungrouped: None,
        }
    }
}

impl InstGroupsFile {
    pub fn from_json_str(text: &str) -> PrismResult<Self> {
        let val: serde_json::Value = serde_json::from_str(text)?;
        let fv = val.get("formatVersion").and_then(|v| {
            v.as_str()
                .and_then(|s| s.parse::<i64>().ok())
                .or_else(|| v.as_i64())
        });
        if fv != Some(1) {
            return Err(PrismError::InvalidFormat(format!(
                "unsupported instgroups.json formatVersion: {fv:?}"
            )));
        }
        let mut parsed: Self = serde_json::from_value(val)?;
        parsed.groups.retain(|k, _| !k.is_empty());
        Ok(parsed)
    }

    pub async fn load(path: &Path) -> PrismResult<Self> {
        let text = tokio::fs::read_to_string(path).await?;
        Self::from_json_str(&text)
    }

    pub async fn save(&self, path: &Path) -> PrismResult<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(self)?;
        tokio::fs::write(path, json).await?;
        Ok(())
    }

    pub fn assign_instance(&mut self, instance_id: &str, group_name: Option<&str>) {
        for group in self.groups.values_mut() {
            group.instances.retain(|id| id != instance_id);
        }
        if let Some(name) = group_name.filter(|n| !n.trim().is_empty()) {
            let entry = self.groups.entry(name.to_string()).or_default();
            if !entry.instances.iter().any(|id| id == instance_id) {
                entry.instances.push(instance_id.to_string());
            }
        }
    }

    pub fn group_of(&self, instance_id: &str) -> Option<&str> {
        self.groups.iter().find_map(|(name, g)| {
            g.instances
                .iter()
                .any(|id| id == instance_id)
                .then_some(name.as_str())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dependencies_and_detects_conflicts() {
        let mut pack = PackProfile {
            format_version: 1,
            components: vec![
                PackComponent {
                    uid: "net.minecraft".into(),
                    version: Some("1.20.4".into()),
                    important: true,
                    cached_requires: vec![VersionRequirement {
                        uid: "org.lwjgl3".into(),
                        equals: None,
                        suggests: Some("3.3.2".into()),
                    }],
                    ..Default::default()
                },
                PackComponent {
                    uid: "net.fabricmc.fabric-loader".into(),
                    version: Some("0.15.11".into()),
                    cached_requires: vec![VersionRequirement {
                        uid: "net.fabricmc.intermediary".into(),
                        equals: None,
                        suggests: None,
                    }],
                    ..Default::default()
                },
            ],
        };

        pack.resolve_dependencies().unwrap();
        let uids: Vec<&str> = pack.components.iter().map(|c| c.uid.as_str()).collect();
        assert!(uids.contains(&"org.lwjgl3"));
        assert!(uids.contains(&"net.fabricmc.intermediary"));
        assert_eq!(
            pack.get("net.fabricmc.intermediary")
                .and_then(PackComponent::effective_version),
            Some("1.20.4")
        );

        // Adding Forge alongside Fabric must conflict
        pack.set_component(PackComponent::new("net.minecraftforge", "49.0.30"));
        assert!(pack.resolve_dependencies().is_err());
    }
}
