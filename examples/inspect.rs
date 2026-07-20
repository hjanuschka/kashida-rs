//! Prints the full kashida analysis for each word given on the command line.
//!
//! ```text
//! cargo run --example inspect -- كتب بانه بانح
//! ```

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: inspect <arabic words...>");
        std::process::exit(1);
    }
    for word in args {
        let analysis = kashida_rs::analyze_word(&word);
        println!("word: {word}");
        let chars: Vec<char> = word.chars().collect();
        for join in &analysis.joins {
            let marker = if Some(join.index) == analysis.winner {
                "  <- chosen"
            } else {
                ""
            };
            match join.priority {
                Some(p) => println!(
                    "  {} ~ {}  priority {}{}",
                    chars[join.prev_index], chars[join.index], p, marker
                ),
                None => println!(
                    "  {} ~ {}  not eligible",
                    chars[join.prev_index], chars[join.index]
                ),
            }
        }
        for e in &analysis.excluded {
            println!(
                "  {} ~ {}  excluded: {:?}",
                chars[e.prev_index], chars[e.index], e.reason
            );
        }
        match analysis.winner {
            Some(pos) => println!(
                "  => insert before char index {pos}: {}",
                kashida_rs::elongate(&word, 3)
            ),
            None => println!("  => no valid elongation point"),
        }
        println!();
    }
}
