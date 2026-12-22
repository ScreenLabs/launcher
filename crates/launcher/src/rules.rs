//! Mojang's "rules": which arguments and libraries apply to this machine.
//! Follows PandoraLauncher's `LaunchRuleContext`.

use std::{cmp::Ordering, collections::HashMap};

use schema::{
    maven::MavenCoordinate,
    version::{GameLibrary, GameLibraryArtifact, OsArch, OsName, Rule, RuleAction},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct RuleContext {
    /// True when the game is started straight into a server.
    pub quick_play_multiplayer: bool,
    /// True when the game is started straight into a world.
    pub quick_play_singleplayer: bool,
}

impl RuleContext {
    /// The last rule that matches decides; no matching rule means "no".
    pub fn check_rules(&self, rules: &[Rule]) -> bool {
        let mut allowed = false;
        for rule in rules {
            if self.rule_applies(rule) {
                allowed = rule.action == RuleAction::Allow;
            }
        }
        allowed
    }

    fn rule_applies(&self, rule: &Rule) -> bool {
        if let Some(features) = &rule.features {
            // Demo mode, custom resolution, the quick play log file and
            // Realms quick play are things this launcher never asks for.
            if features.is_demo_user
                || features.has_custom_resolution
                || features.has_quick_plays_support
                || features.is_quick_play_realms
            {
                return false;
            }
            if features.is_quick_play_multiplayer && !self.quick_play_multiplayer {
                return false;
            }
            if features.is_quick_play_singleplayer && !self.quick_play_singleplayer {
                return false;
            }
        }

        if let Some(os) = &rule.os {
            let os_matches = match os.name {
                Some(OsName::Linux) => cfg!(target_os = "linux"),
                Some(OsName::Osx) => cfg!(target_os = "macos"),
                Some(OsName::Windows) => cfg!(target_os = "windows"),
                None => true,
            };
            let arch_matches = match os.arch {
                Some(OsArch::Arm64) => cfg!(target_arch = "aarch64"),
                Some(OsArch::X86) => cfg!(target_arch = "x86"),
                None => true,
            };
            // `os.version` (a regex over the system version) only appears in
            // versions older than the ones this launcher supports.
            if !os_matches || !arch_matches {
                return false;
            }
        }

        true
    }

    /// The jars of this version for this machine, in a stable order, with
    /// duplicates of the same library reduced to the newest version.
    pub fn collect_artifacts(&self, libraries: &[GameLibrary]) -> Vec<GameLibraryArtifact> {
        // Library key -> position in `kept`, so the order of the version file survives.
        let mut positions: HashMap<String, usize> = HashMap::new();
        let mut kept: Vec<(Vec<isize>, GameLibraryArtifact)> = Vec::new();

        for library in libraries {
            if let Some(rules) = &library.rules
                && !self.check_rules(rules)
            {
                continue;
            }
            let Some(artifact) = &library.downloads.artifact else {
                continue;
            };

            let coordinate = MavenCoordinate::create(&library.name);
            let key = match coordinate.specifier {
                Some(specifier) => format!("{}:{}:{}", coordinate.group_id, coordinate.artifact_id, specifier),
                None => format!("{}:{}", coordinate.group_id, coordinate.artifact_id),
            };
            let version = coordinate.version_id();

            match positions.get(&key) {
                Some(&position) => {
                    if compare_versions(&version, &kept[position].0) != Ordering::Less {
                        kept[position] = (version, artifact.clone());
                    }
                },
                None => {
                    positions.insert(key, kept.len());
                    kept.push((version, artifact.clone()));
                },
            }
        }

        kept.into_iter().map(|(_, artifact)| artifact).collect()
    }
}

fn compare_versions(left: &[isize], right: &[isize]) -> Ordering {
    left.iter().zip(right).map(|(l, r)| l.cmp(r)).find(|o| *o != Ordering::Equal).unwrap_or(left.len().cmp(&right.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }

    fn current_os() -> &'static str {
        match std::env::consts::OS {
            "macos" => "osx",
            other => other,
        }
    }

    fn other_os() -> &'static str {
        if std::env::consts::OS == "linux" { "windows" } else { "linux" }
    }

    #[test]
    fn no_rules_means_not_allowed() {
        assert!(!RuleContext::default().check_rules(&[]));
    }

    #[test]
    fn os_rule_matches_current_os() {
        let context = RuleContext::default();
        assert!(context.check_rules(&rules(&format!(r#"[{{"action":"allow","os":{{"name":"{}"}}}}]"#, current_os()))));
        assert!(!context.check_rules(&rules(&format!(r#"[{{"action":"allow","os":{{"name":"{}"}}}}]"#, other_os()))));
    }

    #[test]
    fn disallow_overrides_allow() {
        let context = RuleContext::default();
        let json = format!(r#"[{{"action":"allow"}},{{"action":"disallow","os":{{"name":"{}"}}}}]"#, current_os());
        assert!(!context.check_rules(&rules(&json)));
        let json = format!(r#"[{{"action":"allow"}},{{"action":"disallow","os":{{"name":"{}"}}}}]"#, other_os());
        assert!(context.check_rules(&rules(&json)));
    }

    #[test]
    fn quick_play_feature_follows_context() {
        let server = RuleContext { quick_play_multiplayer: true, ..Default::default() };
        let world = RuleContext { quick_play_singleplayer: true, ..Default::default() };
        for (feature, wanted, other) in [("multiplayer", server, world), ("singleplayer", world, server)] {
            let rule = rules(&format!(r#"[{{"action":"allow","features":{{"is_quick_play_{feature}":true}}}}]"#));
            assert!(wanted.check_rules(&rule), "{feature}");
            assert!(!other.check_rules(&rule), "{feature}");
            assert!(!RuleContext::default().check_rules(&rule), "{feature}");
        }
    }

    #[test]
    fn unsupported_features_are_off() {
        let context = RuleContext { quick_play_multiplayer: true, quick_play_singleplayer: true };
        for feature in ["is_demo_user", "has_custom_resolution", "has_quick_plays_support", "is_quick_play_realms"] {
            let rule = rules(&format!(r#"[{{"action":"allow","features":{{"{feature}":true}}}}]"#));
            assert!(!context.check_rules(&rule), "{feature}");
        }
    }

    fn library(name: &str) -> GameLibrary {
        let path = MavenCoordinate::create(name).artifact_path();
        serde_json::from_value(serde_json::json!({
            "name": name,
            "downloads": { "artifact": { "path": path, "url": format!("https://example.invalid/{path}"), "sha1": "00", "size": 100 } }
        }))
        .unwrap()
    }

    #[test]
    fn dedup_keeps_newest_version() {
        let libraries = [library("org.ow2.asm:asm:9.6"), library("org.ow2.asm:asm:9.10.1"), library("org.ow2.asm:asm:9.9")];
        let artifacts = RuleContext::default().collect_artifacts(&libraries);
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].path.as_str(), "org/ow2/asm/asm/9.10.1/asm-9.10.1.jar");
    }

    #[test]
    fn classifier_is_a_different_library() {
        let libraries = [library("org.lwjgl:lwjgl:3.3.3"), library("org.lwjgl:lwjgl:3.3.3:natives-windows")];
        assert_eq!(RuleContext::default().collect_artifacts(&libraries).len(), 2);
    }

    #[test]
    fn libraries_for_other_systems_are_left_out() {
        let mut foreign = library("ca.weblite:java-objc-bridge:1.1");
        foreign.rules = Some(rules(&format!(r#"[{{"action":"allow","os":{{"name":"{}"}}}}]"#, other_os())).into());
        let artifacts = RuleContext::default().collect_artifacts(&[foreign, library("com.google.guava:guava:33.0")]);
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].path.as_str(), "com/google/guava/guava/33.0/guava-33.0.jar");
    }

    #[test]
    fn order_follows_the_version_file() {
        let libraries = [library("b:b:1"), library("a:a:1"), library("c:c:1")];
        let paths: Vec<_> =
            RuleContext::default().collect_artifacts(&libraries).iter().map(|a| a.path.to_string()).collect();
        assert_eq!(paths, ["b/b/1/b-1.jar", "a/a/1/a-1.jar", "c/c/1/c-1.jar"]);
    }
}
