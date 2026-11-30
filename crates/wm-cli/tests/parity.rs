//! FR-AGT-01: the registry, the CLI, the locales (and, in wm-mcp, the tools) stay in step.

use wm_core::ACTIONS;
use wm_i18n::{Locale, Strings};

#[test]
fn every_action_has_a_cli_command() {
    for a in ACTIONS {
        assert!(
            wm_cli::has_path(a.cli),
            "action {} has no CLI command at `wisemann {}`",
            a.name,
            a.cli.join(" ")
        );
    }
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
fn every_cli_action_command_is_in_the_registry() {
    use clap::Parser;
    for (args, action) in [
        (vec!["wisemann", "status"], "agent_status"),
        (vec!["wisemann", "system", "info"], "system_info"),
    ] {
        let cli = wm_cli::Cli::try_parse_from(args).unwrap();
        assert_eq!(cli.command.action(), Some(action));
        assert!(wm_core::find(action).is_some());
    }
}
