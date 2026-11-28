//! Prints `package/plugin.json`, written from the entries' declarations:
//! `cargo run --quiet --example manifest > package/plugin.json` (build.sh does it).

fn main() {
    print!("{}", omigears::plugin_json());
}
