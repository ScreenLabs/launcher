//! JSON models for Mojang, Fabric and Modrinth metadata.
//!
//! Taken from PandoraLauncher's `schema` crate (MIT, Copyright (c) 2025 Moulberry),
//! keeping only the modules this launcher uses. See `LICENSE-PANDORA`.

use once_cell::sync::Lazy;
use serde::Deserialize;

pub mod assets_index;
pub mod fabric_launch;
pub mod fabric_loader_manifest;
pub mod java_runtime_component;
pub mod java_runtimes;
pub mod maven;
pub mod minecraft_profile;
pub mod modrinth;
pub mod server_status;
pub mod text_component;
pub mod version;
pub mod version_manifest;

pub static USER_AGENT: Lazy<String> =
    Lazy::new(|| format!("Pericles/{} (https://github.com/pericles-launcher/pericles)", env!("CARGO_PKG_VERSION")));

pub fn try_deserialize<'de, T, D>(deserializer: D) -> Result<T, D::Error>
where
    T: Deserialize<'de> + Default,
    D: serde::Deserializer<'de>,
{
    Ok(T::deserialize(serde_json::Value::deserialize(deserializer)?).unwrap_or_default())
}
