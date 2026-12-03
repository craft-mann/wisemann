//! FR-AGT-01: the registry, the CLI and the locales stay in step.

use std::collections::BTreeSet;

use wm_core::ACTIONS;
use wm_i18n::{Locale, Strings};

#[test]
fn every_agent_visible_action_has_a_cli_command() {
    for a in ACTIONS.iter().filter(|a| a.agent_visible()) {
        assert!(
            wm_cli::has_path(a.cli),
            "action {} has no CLI command at `wisemann {}`",
            a.name,
            a.cli.join(" ")
        );
    }
}

#[test]
fn every_cli_action_command_is_in_the_registry() {
    let registry: BTreeSet<Vec<String>> = ACTIONS
        .iter()
        .filter(|a| a.agent_visible())
        .map(|a| a.cli.iter().map(|s| s.to_string()).collect())
        .collect();
    let cli: BTreeSet<Vec<String>> = wm_cli::action_paths().into_iter().collect();
    assert_eq!(
        cli, registry,
        "the clap tree and the registry list different commands"
    );
}

#[test]
fn every_action_has_descriptions_in_both_languages() {
    for l in [Locale::En, Locale::Vi] {
        let s = Strings::new(l);
        for a in ACTIONS {
            assert!(
                s.has(a.description_key),
                "{} missing in {l:?}",
                a.description_key
            );
        }
    }
}

#[test]
fn commands_map_to_the_right_action_and_parameters() {
    use clap::Parser;
    let parse = |args: &[&str]| wm_cli::Cli::try_parse_from(args).unwrap().command.request();
    assert_eq!(parse(&["wisemann", "status"]).unwrap().0, "agent_status");
    let (a, p) = parse(&["wisemann", "settings", "set", "theme", "dark"]).unwrap();
    assert_eq!(
        (a, p),
        ("settings_set", serde_json::json!({"theme": "dark"}))
    );
    let (_, p) = parse(&["wisemann", "settings", "set", "network_allowed", "false"]).unwrap();
    assert_eq!(
        p,
        serde_json::json!({"network_allowed": false}),
        "JSON values keep their type"
    );
    let (a, p) = parse(&["wisemann", "document", "view", "p-1"]).unwrap();
    assert_eq!(
        (a, p),
        ("document_view", serde_json::json!({"passage": "p-1"}))
    );
    let (a, p) = parse(&["wisemann", "agent", "activity", "--limit", "5"]).unwrap();
    assert_eq!(
        (a, p),
        ("agent_activity_list", serde_json::json!({"limit": 5}))
    );
    for (args, action) in [
        (vec!["wisemann", "system", "info"], "system_info"),
        (vec!["wisemann", "settings", "get"], "settings_get"),
        (vec!["wisemann", "agent", "clients"], "agent_client_list"),
    ] {
        assert_eq!(parse(&args).unwrap().0, action);
        assert!(wm_core::find(action).is_some());
    }
}
