//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! A scenario is a Luau script that requires `keyring` and prints what it saw; the step after it compares the lines.
//! Every script runs in a neoc of its own, with nothing of the machine's credential store in reach: `NEOC_KEYRING`
//! is whatever the scenario's Given says (unset by default, never inherited), and the Secret Service's session bus
//! is an address nothing listens on, so even a script that asks for `store()` cannot find a store on Linux. Nothing
//! reads or writes a real credential; the scenarios that call `store()` set `NEOC_KEYRING=mock`.

use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use neoc_module_spec::{Spec, config, library, neoc, scratch};

/// What a scenario has so far: the environment its script runs in, the script and what it printed.
#[derive(Default)]
struct Scenario {
    /// Environment variables the script's neoc sees, beyond the ones every scenario sets.
    env: Vec<(String, String)>,
    /// A step said this scenario is about a Linux machine; elsewhere its script is not run.
    linux_only: bool,
    output: Option<Output>,
}

impl Scenario {
    /// Whether this scenario applies to the machine running the spec.
    fn applies(&self) -> bool {
        !self.linux_only || cfg!(target_os = "linux")
    }

    fn printed(&self) -> String {
        let output = self.output.as_ref().expect("a When step ran the script");
        assert!(
            output.status.success(),
            "neoc failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        String::from_utf8(output.stdout.clone())
            .expect("UTF-8 output")
            .replace("\r\n", "\n")
    }
}

/// The address of a session bus nothing listens on: the Secret Service cannot be reached through it.
fn no_bus() -> String {
    format!("unix:path={}/no-session-bus", scratch("bus").display())
}

/// Runs `script` under neoc with the module installed and granted, as the kit's `run_script` does, in the
/// environment `scenario` describes.
fn run(scenario: &Scenario, script: &str) -> Output {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let file = scratch("scripts").join(format!(
        "scenario{}.luau",
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let module = &config().module;
    std::fs::write(
        &file,
        format!("local keyring = require(\"{module}\")\n{script}\n"),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let library = library();
    let ext = library.extension().unwrap_or_default().to_string_lossy();
    let mut command = Command::new(neoc());
    command
        .args(["run", "--no-prompt", "--allow", module])
        .env(
            "LUA_CPATH",
            format!(
                "{}/neoc-?.{ext}",
                library
                    .parent()
                    .unwrap_or(std::path::Path::new("."))
                    .display()
            ),
        )
        .env_remove("NEOC_KEYRING")
        .env_remove("XDG_RUNTIME_DIR")
        .env("DBUS_SESSION_BUS_ADDRESS", no_bus());
    for (name, value) in &scenario.env {
        command.env(name, value);
    }
    command
        .arg(&file)
        .output()
        .unwrap_or_else(|e| panic!("cannot run NEOC {}: {e}", neoc().display()))
}

/// The text of a step's doc string, or the one line of its argument.
fn doc_string(step: &Step) -> String {
    step.docstring
        .as_ref()
        .expect("the step has a doc string")
        .trim()
        .to_owned()
}

#[given(regex = r#"^the environment variable (\w+) is "(.*)"$"#)]
fn environment(world: &mut Spec, name: String, value: String) {
    world.state::<Scenario>().env.push((name, value));
}

#[given(regex = r"^this is a Linux machine where no Secret Service can be reached$")]
fn linux_without_a_service(world: &mut Spec) {
    world.state::<Scenario>().linux_only = true;
}

#[when(regex = r"^this script runs:$")]
fn script_runs(world: &mut Spec, step: &Step) {
    let script = doc_string(step);
    let scenario = world.state::<Scenario>();
    if scenario.applies() {
        scenario.output = Some(run(scenario, &script));
    }
}

#[then(regex = r"^it prints:$")]
fn prints(world: &mut Spec, step: &Step) {
    let scenario = world.state::<Scenario>();
    if !scenario.applies() {
        return;
    }
    let want = doc_string(step);
    let got = scenario.printed();
    assert_eq!(got.trim_end(), want, "the script printed:\n{got}");
}

#[then(regex = r#"^it prints a line containing "(.+)"$"#)]
fn prints_containing(world: &mut Spec, words: String) {
    let scenario = world.state::<Scenario>();
    if !scenario.applies() {
        return;
    }
    let got = scenario.printed();
    assert!(got.contains(&words), "{words:?} is not in:\n{got}");
}

#[then(regex = r#"^it does not print "(.+)"$"#)]
fn does_not_print(world: &mut Spec, words: String) {
    let scenario = world.state::<Scenario>();
    if !scenario.applies() {
        return;
    }
    let got = scenario.printed();
    assert!(!got.contains(&words), "{words:?} is in:\n{got}");
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
