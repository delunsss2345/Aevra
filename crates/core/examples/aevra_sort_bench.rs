use arke_core::{
    Entry, EntryKind,
    sort::{SortColumn, SortSpec, TypeKeys, name_cmp},
};
use std::{cmp::Ordering, hint::black_box, time::Instant};
fn cmp(a: &Entry, b: &Entry, spec: SortSpec) -> Ordering {
    if !spec.mixed {
        let o = b.is_dir_like().cmp(&a.is_dir_like());
        if o != Ordering::Equal {
            return if spec.folders_lead() { o } else { o.reverse() };
        }
    }
    let o = name_cmp(a, b);
    if spec.ascending { o } else { o.reverse() }
}
fn cmp_cached(a: &Entry, b: &Entry, spec: SortSpec, windows: bool) -> Ordering {
    if !spec.mixed {
        let o = b.is_dir_like().cmp(&a.is_dir_like());
        if o != Ordering::Equal {
            return if spec.folders_lead() { o } else { o.reverse() };
        }
    }
    let o = if windows {
        a.collation().cmp(b.collation())
    } else {
        arke_core::sort::natural_cmp(&a.shown_key(), &b.shown_key())
    };
    let o = o.then_with(|| a.name.cmp(&b.name));
    if spec.ascending { o } else { o.reverse() }
}
fn permute(entries: &mut [Entry], mut from: Vec<usize>) {
    for start in 0..from.len() {
        let mut at = start;
        while from[at] != start {
            let next = from[at];
            entries.swap(at, next);
            from[at] = at;
            at = next;
        }
        from[at] = at;
    }
}
fn run(entries: &[Entry], spec: SortSpec, variant: usize) -> (Vec<Entry>, f64) {
    let mut a = entries.to_vec();
    let t = Instant::now();
    match variant {
        0 => spec.sort(&mut a),
        1 => {
            arke_core::collate::prepare(&a);
            a.sort_unstable_by(|x, y| cmp(x, y, spec));
        }
        2 => {
            arke_core::collate::prepare(&a);
            let mut from: Vec<_> = (0..a.len()).collect();
            from.sort_unstable_by(|&i, &j| cmp(&a[i], &a[j], spec));
            permute(&mut a, from);
        }
        3 => {
            arke_core::collate::prepare(&a);
            let types = TypeKeys::for_entries(&spec, &a);
            let mut from: Vec<_> = (0..a.len()).collect();
            from.sort_unstable_by(|&i, &j| spec.compare_with(&a[i], &a[j], &types));
            permute(&mut a, from);
        }
        4 => {
            arke_core::collate::prepare(&a);
            let windows = arke_core::collate::available();
            a.sort_unstable_by(|x, y| cmp_cached(x, y, spec, windows));
        }
        5 => {
            arke_core::collate::prepare(&a);
            let windows = arke_core::collate::available();
            let mut from: Vec<_> = (0..a.len()).collect();
            from.sort_unstable_by(|&i, &j| cmp_cached(&a[i], &a[j], spec, windows));
            permute(&mut a, from);
        }
        _ => unreachable!(),
    };
    let elapsed = t.elapsed().as_secs_f64() * 1000.;
    black_box(a.first());
    (a, elapsed)
}
fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .unwrap_or("100000".to_owned())
        .parse()
        .unwrap();
    let mut rng = 0x9E3779B97F4A7C15u64;
    let mut rand = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for layout in ["sorted", "shuffled", "mixed"] {
        let mut entries: Vec<Entry> = (0..n)
            .map(|i| {
                let name = if layout == "mixed" && i % 11 == 0 {
                    format!("Ảnh báo cáo {}_{}.txt", i % 99, i)
                } else {
                    format!("file-{:06}.txt", i)
                };
                Entry::new(
                    name,
                    if layout == "mixed" && i % 13 == 0 {
                        EntryKind::Dir
                    } else {
                        EntryKind::File
                    },
                    i as u64,
                    None,
                    0,
                )
            })
            .collect();
        if layout != "sorted" {
            for i in (1..entries.len()).rev() {
                let j = rand() as usize % (i + 1);
                entries.swap(i, j)
            }
        };
        let spec = SortSpec::by(SortColumn::Name, true, false);
        let (expected, _) = run(&entries, spec, 0);
        let mut times = [vec![], vec![], vec![], vec![], vec![], vec![]];
        for round in 0..7 {
            for k in 0..6 {
                let variant = (round + k) % 6;
                let (got, ms) = run(&entries, spec, variant);
                assert!(
                    got.iter()
                        .zip(&expected)
                        .all(|(a, b)| a.name == b.name && a.kind == b.kind)
                );
                if round > 0 {
                    eprintln!(
                        "sample files={n} layout={layout} round={round} variant={variant} ms={ms:.3}"
                    );
                    times[variant].push(ms)
                }
            }
        }
        for variant in 1..times.len() {
            let wins = times[variant]
                .iter()
                .zip(&times[0])
                .filter(|(a, b)| a < b)
                .count();
            eprintln!("{n} {layout} variant {variant} wins {wins}/6");
        }
        for (v, x) in times.iter_mut().enumerate() {
            x.sort_by(f64::total_cmp);
            eprintln!(
                "{n} {layout} variant {v}: median {:.3} ms min {:.3} max {:.3}",
                (x[2] + x[3]) / 2.,
                x[0],
                x[5]
            );
        }
    }
}
