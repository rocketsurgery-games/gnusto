//! Python's model aliases and environment variables, as an `lm::Config`
//! (`__main__.resolve_llm_config`, `LLMConfig`, the `/hint` model).

use std::collections::HashMap;

use gnusto::{ModelError, ModelSetup};

fn resolve(arg: Option<&str>, env: &[(&str, &str)]) -> Result<ModelSetup, ModelError> {
    let env: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    ModelSetup::resolve(arg, &|name| env.get(name).cloned())
}

#[test]
fn the_default_is_sonnet_for_interpret_and_haiku_for_hints_with_no_temperature() {
    let s = resolve(None, &[]).unwrap();
    assert_eq!(s.config.roles["interpret"], "interpret");
    assert_eq!(s.config.roles["summarize"], "interpret");
    assert_eq!(s.config.roles["hint"], "hint");
    assert_eq!(
        s.interpret.temperature, None,
        "Anthropic models reject a temperature"
    );
    assert_eq!(s.interpret.max_tokens, 2048);
    assert!(!s.interpret.local);
    assert_eq!(s.hint.temperature, None);
    assert_eq!(s.hint.max_tokens, 512);
    assert!(!s.hint.local);
}

#[test]
fn aliases_stand_for_their_models() {
    for alias in ["sonnet", "opus", "haiku"] {
        assert!(resolve(Some(alias), &[]).is_ok(), "{alias}");
    }
    let local = resolve(Some("local"), &[]).unwrap();
    assert!(local.interpret.local);
    let local8b = resolve(Some("local8b"), &[]).unwrap();
    assert!(local8b.interpret.local);
    // The local server needs no key, nor does its `/hint` role until used.
    local.check().unwrap();
    let llms = local.llms();
    assert!(llms.interpret.local && llms.summarize.local && !llms.hint.local);
}

#[test]
fn an_openai_model_without_an_api_base_is_the_local_server_but_an_env_base_wins() {
    assert!(
        resolve(Some("openai/some-model"), &[])
            .unwrap()
            .interpret
            .local
    );
    let s = resolve(
        Some("openai/gpt-4o"),
        &[("GRUE_LLM_API_BASE", "http://example.test/v1")],
    )
    .unwrap();
    assert!(s.interpret.local);
    // Without a model argument, GRUE_LLM_MODEL is not local unless an API base is set.
    let s = resolve(None, &[("GRUE_LLM_MODEL", "openai/gpt-4o")]).unwrap();
    assert!(!s.interpret.local);
}

#[test]
fn the_environment_sets_sampling_and_the_hint_model() {
    let s = resolve(
        None,
        &[
            ("GRUE_LLM_TEMPERATURE", "0.2"),
            ("GRUE_LLM_MAX_TOKENS", "4096"),
            ("GRUE_HINT_MODEL", "gemini/gemini-2.5-flash"),
        ],
    )
    .unwrap();
    assert_eq!(
        (s.interpret.temperature, s.interpret.max_tokens),
        (Some(0.2), 4096)
    );
    // The hint model keeps its own sampling.
    assert_eq!((s.hint.temperature, s.hint.max_tokens), (Some(0.8), 512));
    // Other providers keep the default temperatures.
    let g = resolve(Some("gemini/gemini-2.5-flash"), &[]).unwrap();
    assert_eq!(g.interpret.temperature, Some(0.7));
    assert!(matches!(
        resolve(None, &[("GRUE_LLM_TEMPERATURE", "hot")]),
        Err(ModelError::Number("GRUE_LLM_TEMPERATURE", _))
    ));
}

#[test]
fn a_provider_the_port_does_not_drive_is_an_error_naming_the_choices() {
    let err = resolve(Some("mistral/large"), &[])
        .err()
        .unwrap()
        .to_string();
    assert!(
        err.contains("mistral/large") && err.contains("anthropic/<model>"),
        "{err}"
    );
    assert!(err.contains("local8b"), "{err}");
    assert!(matches!(
        resolve(Some("gpt-4o"), &[]),
        Err(ModelError::Unsupported(_))
    ));
}
