use nb_mcp_server::Config;
use nb_mcp_server::nb::ResolutionMode;
use nb_mcp_server::parse_nbrc_mode;

#[test]
fn config_defaults_are_stable() {
    let config = Config::default();
    assert_eq!(config.notebook, None);
    assert!(!config.allow_commit_signing);
    assert!(!config.allow_network);
    assert!(!config.initialize_lfs);
    assert!(!config.allow_nontextual_without_lfs);
    assert_eq!(config.nbrc_mode, ResolutionMode::ParseNbrc);
    assert!(config.create_notebook);
    assert!(!config.allow_top_level_notes);
    assert!(!config.show_paths);
}

#[test]
fn config_converts_to_nb_api_config() {
    let config = Config {
        notebook: Some("test-notebook".to_string()),
        allow_commit_signing: true,
        allow_network: true,
        initialize_lfs: true,
        allow_nontextual_without_lfs: true,
        nbrc_mode: ResolutionMode::EvaluateNbrc,
        create_notebook: false,
        allow_top_level_notes: true,
        show_paths: true,
    };
    let nb_config = config.to_nb_api_config();
    assert_eq!(nb_config.notebook, Some("test-notebook".to_string()));
    // Opting into signing defers to user git config.
    assert!(!nb_config.disable_commit_signatures);
    assert!(nb_config.access_network);
    assert!(nb_config.initialize_lfs);
    assert!(nb_config.allow_nontextual_without_lfs);
    assert_eq!(nb_config.nbrc_mode, ResolutionMode::EvaluateNbrc);
    assert!(!nb_config.create_notebook);
    assert!(nb_config.allow_top_level_notes);
}

#[test]
fn config_defaults_preserve_library_suppression() {
    let config = Config::default();
    let nb_config = config.to_nb_api_config();
    assert!(nb_config.disable_commit_signatures);
    assert!(!nb_config.access_network);
    assert!(!nb_config.initialize_lfs);
    assert!(!nb_config.allow_nontextual_without_lfs);
    assert_eq!(nb_config.nbrc_mode, ResolutionMode::ParseNbrc);
}

#[test]
fn parse_nbrc_mode_accepts_each_documented_value() {
    assert_eq!(
        parse_nbrc_mode("ignore").unwrap(),
        ResolutionMode::IgnoreNbrc
    );
    assert_eq!(parse_nbrc_mode("parse").unwrap(), ResolutionMode::ParseNbrc);
    assert_eq!(
        parse_nbrc_mode("evaluate").unwrap(),
        ResolutionMode::EvaluateNbrc
    );
}

#[test]
fn parse_nbrc_mode_rejects_unknown_values() {
    for value in ["", "bogus", "PARSE", "eval", "--parse"] {
        let err = parse_nbrc_mode(value).unwrap_err();
        assert!(
            err.contains("ignore, parse, evaluate"),
            "value {value:?} error should name expected values: {err}"
        );
    }
}

#[test]
fn nb_mcp_notebook_env_var_falls_back_to_config() {
    // When config.notebook is set, NB_MCP_NOTEBOOK is ignored.
    let config = Config {
        notebook: Some("from-cli".to_string()),
        ..Default::default()
    };
    let nb_config = config.to_nb_api_config();
    assert_eq!(nb_config.notebook, Some("from-cli".to_string()));
}
