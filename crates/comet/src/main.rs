//! comet look DRIVERS REPORT        which drivers a phone needs, and what is missing
//! comet lay DRIVERS REPORT FOLDER  what they lay at /oem
//! comet pack FOLDER KEY OUT        one driver as a signed file
use comet::*;
use std::path::Path;
fn main() { if let Err(e) = go() { eprintln!("{e}"); std::process::exit(1) } }
fn go() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect(); let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect(); let io = |e: std::io::Error| e.to_string();
    match a.as_slice() {
        ["look", d, r] | ["lay", d, r, _] => {
            let c = choose(&all(Path::new(d))?, &Report::parse(&std::fs::read_to_string(r).map_err(io)?))?;
            for (p, f) in &c.parts { match f { Fit::No => println!("  -  {:<9} {}", p.name, p.words), Fit::Yes(l) => println!("  ok {:<9} {} ({})", p.name, p.words, l.join(", ")), Fit::Lacks(l) => println!("  !! {:<9} {}: {}", p.name, p.words, l.join("; ")) } }
            if a[0] == "lay" { for (n, b) in &c.lay { let p = Path::new(a[3]).join(n); std::fs::create_dir_all(p.parent().unwrap()).map_err(io)?; std::fs::write(p, b).map_err(io)?; } println!("{} files in {}", c.lay.len(), a[3]); } Ok(())
        }
        ["pack", d, k, o] => { let s = Source::open(Path::new(d))?; let m = apkg::Manifest { id: format!("it.astraos.comet.{}", s.comet.name.to_lowercase()), name: s.comet.name.clone(), version: s.comet.version.clone(), about: s.comet.what.clone(), category: "driver".into(), ..Default::default() }; let f: Vec<_> = s.files.into_iter().filter(|f| !f.0.contains("/res/")).collect(); let to = Path::new(o).join(format!("{}.comet", m.name)); apkg::pack(&m, &f, &apkg::key(Path::new(k)).map_err(io)?, &to).map_err(io)?; println!("{}", to.display()); Ok(()) }
        _ => Err("comet look DRIVERS REPORT | lay DRIVERS REPORT FOLDER | pack FOLDER KEY OUT".into()),
    }
}
