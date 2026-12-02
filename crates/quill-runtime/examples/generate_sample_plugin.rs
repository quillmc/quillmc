use std::fs;
use std::path::Path;

fn main() {
    let plugins_dir = Path::new("plugins");
    fs::create_dir_all(plugins_dir).expect("create plugins dir");

    // 1. AntiGrief plugin (WASM)
    let wat_antigrief = r#"
        (module
            (import "env" "quill_log" (func $log (param i32)))
            (func (export "quill_on_enable")
                i32.const 100
                call $log
            )
            (func (export "quill_on_block_break") (param i64 i64 i32 i32 i32) (result i32)
                ;; If y < 10 (e.g. bedrock level protection), cancel break (return 1)
                local.get 3
                i32.const 10
                i32.lt_s
            )
            (func (export "quill_on_tick") (param i64)
                ;; Heartbeat tick handler
            )
        )
    "#;

    let wasm_bytes = wat::parse_str(wat_antigrief).expect("compile wat");
    fs::write(plugins_dir.join("antigrief.wasm"), wasm_bytes).expect("write antigrief.wasm");

    let toml_antigrief = r#"name = "AntiGrief"
version = "1.0.0"
author = "Krisz"
description = "Bedrock protection plugin for Quill"
depends = []
soft_depends = ["Economy"]
"#;
    fs::write(plugins_dir.join("antigrief.toml"), toml_antigrief).expect("write antigrief.toml");

    // 2. Economy plugin (WASM)
    let wat_economy = r#"
        (module
            (import "env" "quill_log" (func $log (param i32)))
            (func (export "quill_on_enable")
                i32.const 200
                call $log
            )
        )
    "#;
    let wasm_econ = wat::parse_str(wat_economy).expect("compile wat");
    fs::write(plugins_dir.join("economy.wasm"), wasm_econ).expect("write economy.wasm");

    let toml_economy = r#"name = "Economy"
version = "1.0.0"
author = "Quill Devs"
description = "Core economy services"
depends = []
soft_depends = []
"#;
    fs::write(plugins_dir.join("economy.toml"), toml_economy).expect("write economy.toml");

    println!("Generated sample WASM plugins in ./plugins/");
}
