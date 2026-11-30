//! Prints the embedding of each stdin line as a JSON array: `embed <model-dir> [--docs] < texts`. With
//! `--docs` the lines go through `embed_documents` (batches of 8, padded) instead of one query each.
use std::io::BufRead;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or_else(|| anyhow::anyhow!("usage: embed <model-dir> [--docs]"))?;
    let docs = args.next().as_deref() == Some("--docs");
    let e = ts_embed::TextEmbedder::load(std::path::Path::new(&dir))?;
    let lines: Vec<String> = std::io::stdin().lock().lines().collect::<Result<_, _>>()?;
    if docs {
        for v in e.embed_documents(&lines) {
            println!("{}", serde_json::to_string(&v.map_err(|e| anyhow::anyhow!(e.message))?)?);
        }
    } else {
        for line in &lines {
            println!("{}", serde_json::to_string(&e.embed_query(line)?)?);
        }
    }
    if std::env::var_os("TS_EMBED_HOLD").is_some() {
        // Lets a memory tool read the process after the work (the retained, not the peak, footprint).
        eprintln!("holding pid {}", std::process::id());
        std::thread::sleep(std::time::Duration::from_secs(6));
    }
    Ok(())
}
