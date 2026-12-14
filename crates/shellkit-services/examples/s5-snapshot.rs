//! S5 evidence: print the aggregated read-only snapshot as JSON.
//!
//! No service is activated and no write method is called. Run with:
//! `cargo run -p shellkit-services --example s5-snapshot`

use shellkit_services::collect;

fn main() {
    let snapshot = collect();
    match serde_json::to_string_pretty(&snapshot) {
        Ok(json) => println!("{json}"),
        Err(error) => {
            eprintln!("json serialization failed: {error}");
            std::process::exit(1);
        }
    }
}
