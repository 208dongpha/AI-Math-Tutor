#[path = "../../../eval/m4/harness.rs"]
mod harness;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use harness::{evaluate_scenario_file, render_markdown};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = repo_root();
    let scenario_path = root.join("eval/m4/scenarios.json");
    let json_path = root.join("eval/m4/evidence.json");
    let markdown_path = root.join("eval/m4/evidence.md");
    let evidence = evaluate_scenario_file(&scenario_path)?;
    let json = format!("{}\n", serde_json::to_string_pretty(&evidence)?);
    let markdown = render_markdown(&evidence);

    if env::args().skip(1).any(|argument| argument == "--check") {
        let existing_json = fs::read_to_string(&json_path)?;
        let existing_markdown = fs::read_to_string(&markdown_path)?;
        if existing_json != json || existing_markdown != markdown {
            return Err(std::io::Error::other(
                "eval/m4 evidence is out of date; run cargo run --locked -p tutor-core --example m4_eval",
            )
            .into());
        }
        println!(
            "eval/m4 evidence is up to date ({} scenarios)",
            evidence.scenario_count
        );
    } else {
        fs::write(&json_path, json)?;
        fs::write(&markdown_path, markdown)?;
        println!(
            "wrote {} and {} ({} scenarios)",
            json_path.display(),
            markdown_path.display(),
            evidence.scenario_count
        );
    }
    Ok(())
}
