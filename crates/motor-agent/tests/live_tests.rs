//! Optional tests against real providers. They are ignored by default, need the owner's own
//! key in environment variables and cost money on the provider's side. CI never runs them.
//!
//! ```bash
//! ORBIT_ENGINE_LIVE_ANTHROPIC_KEY=... \
//!     cargo test -p motor-agent --features test-support --test live_tests -- --ignored
//! ```

use std::env;
use std::sync::atomic::AtomicBool;

use motor_agent::{
    run_turn, Endpoint, Profile, ProviderKind, RetryPolicy, ToolHost, ToolOutcome, Turn, TurnEnd,
};
use motor_core::{parse_dsl, World};
use motor_tools::{tool_defs, ToolSet};
use serde_json::{json, Value};

const SCENE: &str = "scene t mode=2d\ne suelo @rect(10,1) at(0,-2) +static +col\n";
const SYSTEM: &str = "You edit a game scene written in a compact DSL, only through the tools. \
    A new entity is a line such as: e coin @rect(1,1) at(0,0)";
const REQUEST: &str = "Add one new entity called coin at position 2,0.";

struct WorldHost {
    world: World,
}

impl ToolHost for WorldHost {
    fn call(&mut self, name: &str, input: &Value) -> ToolOutcome {
        let result = match name {
            "apply_patch" => motor_tools::apply_patch(&mut self.world, input, "elementos.dsl"),
            "get_dsl_slice" => Ok(motor_tools::get_dsl_slice(&self.world, input)),
            "get_entity" => motor_tools::get_entity(&self.world, input),
            "probe_spatial" => Ok(motor_tools::probe(&self.world)),
            other => Err(format!("{other} is not available in this test")),
        };
        let (text, is_error) = match result {
            Ok(text) => (text, false),
            Err(text) => (text, true),
        };
        ToolOutcome {
            text,
            image_png: None,
            is_error,
        }
    }
}

/// Runs one real reply and returns the profile that worked.
fn edits_the_scene(endpoint: Endpoint) -> Profile {
    let mut history = Vec::new();
    match endpoint.kind {
        ProviderKind::Anthropic => motor_agent::anthropic::push_user_text(&mut history, REQUEST),
        ProviderKind::OpenAi => motor_agent::openai::push_user_text(&mut history, REQUEST),
    }
    let mut host = WorldHost {
        world: parse_dsl(SCENE).unwrap(),
    };
    let tools = tool_defs(ToolSet::Assistant { images: false });
    let turn = Turn {
        endpoint: &endpoint,
        system: SYSTEM,
        tools: &tools,
        history,
        profile: Profile::Full,
        retry: RetryPolicy::default(),
    };
    let (end, profile) = run_turn(turn, &mut host, &mut |_| {}, &AtomicBool::new(false));
    assert!(matches!(end, TurnEnd::Done), "the reply ended as {end:?}");
    assert!(
        motor_tools::get_entity(&host.world, &json!({"id": "coin"})).is_ok(),
        "the scene did not gain the entity"
    );
    profile
}

fn var(name: &str) -> Option<String> {
    env::var(name).ok().filter(|v| !v.trim().is_empty())
}

#[test]
#[ignore = "needs a real Anthropic key and costs money"]
fn live_anthropic_turn_edits_a_scene() {
    let Some(key) = var("ORBIT_ENGINE_LIVE_ANTHROPIC_KEY") else {
        eprintln!("Skipping: set ORBIT_ENGINE_LIVE_ANTHROPIC_KEY");
        return;
    };
    let profile = edits_the_scene(Endpoint {
        kind: ProviderKind::Anthropic,
        provider: "Claude".to_string(),
        base_url: motor_agent::anthropic::DEFAULT_BASE_URL.to_string(),
        model: var("ORBIT_ENGINE_LIVE_ANTHROPIC_MODEL")
            .unwrap_or_else(|| motor_agent::anthropic::DEFAULT_MODEL.to_string()),
        key: Some(key),
    });
    // The fallback profile would mean the current request shape was rejected.
    assert_eq!(profile, Profile::Full);
}

#[test]
#[ignore = "needs a real key for an OpenAI-compatible service and costs money"]
fn live_openai_turn_edits_a_scene() {
    let (Some(key), Some(base_url), Some(model)) = (
        var("ORBIT_ENGINE_LIVE_OPENAI_KEY"),
        var("ORBIT_ENGINE_LIVE_OPENAI_BASE_URL"),
        var("ORBIT_ENGINE_LIVE_OPENAI_MODEL"),
    ) else {
        eprintln!("Skipping: set ORBIT_ENGINE_LIVE_OPENAI_KEY, _BASE_URL and _MODEL");
        return;
    };
    edits_the_scene(Endpoint {
        kind: ProviderKind::OpenAi,
        provider: "OpenAI".to_string(),
        base_url,
        model,
        key: Some(key),
    });
}
