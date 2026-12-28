//! Times many runs natively (docs/performance.md).
//!
//!   cargo run --release -p craps --example time_batch

use std::time::Instant;

fn main() {
    let seeds: Vec<String> = (0..1000).map(|i| format!("\"time-{i}\"")).collect();
    let request = format!(
        r#"{{"settings":{{}},"rolls":200,"seeds":[{}],"curves":5}}"#,
        seeds.join(",")
    );
    for name in [
        "arnold",
        "five-count",
        "iron-cross",
        "the-111",
        "three-point-molly",
    ] {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../strategies/");
        let Ok(strategy) = std::fs::read_to_string(format!("{root}{name}.json")) else {
            return println!("no {name}");
        };
        let start = Instant::now();
        let answer = craps::batch_json(&strategy, &request);
        let taken = start.elapsed().as_secs_f64();
        let good = answer.starts_with(r#"{"ok":true"#);
        println!(
            "{name}: 1000 runs, {taken:.2} s, {} bytes, ok {good}",
            answer.len()
        );
    }
}
