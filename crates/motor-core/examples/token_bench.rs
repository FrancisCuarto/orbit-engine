//! Measures representation sizes (bytes) for the DSL vs. JSON on scenes of growing size.
//!
//! Run: `cargo run -p motor-core --example token_bench`
//!
//! Token figures use the ~4 bytes/token heuristic and are estimates; for exact numbers,
//! feed the printed payloads to your model's token-counting endpoint.

use motor_core::{apply_patch, parse_dsl, probe_spatial, serialize_dsl};

fn scene(n: usize) -> String {
    let mut s = String::from(
        "scene bench mode=3d\ne floor @box(200,1,20) at(0,-0.5,0) col(#2a2a35) +static +col\n\
         e player @box(1,2,1) at(-4,3,0) col(#4cc9f0) +dyn +col +ctrl_basic\n",
    );
    for i in 0..n.saturating_sub(2) {
        let x = i as f32 * 2.5;
        if i % 3 == 0 {
            s.push_str(&format!(
                "e plat{i} @box(4,0.5,2) at({x},1.5,0) col(#f72585) +col +patrol({x},1.5,0..{},1.5,0 v=2.5)\n",
                x + 3.0
            ));
        } else {
            s.push_str(&format!(
                "e coin{i} @sphere(0.4) at({x},2.5,0) col(#ffd166) +goal\n"
            ));
        }
    }
    s.push_str("on goal -> win\n");
    s
}

fn tok(bytes: usize) -> usize {
    bytes.div_ceil(4)
}

fn main() {
    println!("| Entities | DSL bytes | JSON compact bytes | JSON pretty bytes | pretty/DSL | probe_spatial bytes |");
    println!("| ---: | ---: | ---: | ---: | ---: | ---: |");
    for n in [4, 100, 1000] {
        let world = parse_dsl(&scene(n)).expect("bench scene parses");
        let dsl = serialize_dsl(&world);
        let compact = serde_json::to_string(&world).unwrap();
        let pretty = serde_json::to_string_pretty(&world).unwrap();
        let probe = probe_spatial(&world);
        println!(
            "| {n} | {} (~{} tok) | {} (~{} tok) | {} (~{} tok) | {:.1}x | {} (~{} tok) |",
            dsl.len(),
            tok(dsl.len()),
            compact.len(),
            tok(compact.len()),
            pretty.len(),
            tok(pretty.len()),
            pretty.len() as f64 / dsl.len() as f64,
            probe.len(),
            tok(probe.len()),
        );
    }

    let mut world = parse_dsl(&scene(100)).unwrap();
    let patch = "p plat0 v=4 at(4,2,0)";
    apply_patch(&mut world, patch).unwrap();
    let full = serde_json::to_string_pretty(&world).unwrap();
    println!(
        "\npatch `{patch}`: {} bytes vs full pretty-JSON rewrite of 100-entity scene: {} bytes ({:.0}x)",
        patch.len(),
        full.len(),
        full.len() as f64 / patch.len() as f64
    );
}
