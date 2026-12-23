//! Run with cargo bench --bench import. Input generation is outside timed sections.
use serde_explain::{from_slice, Stream};
use std::{hint::black_box, time::Instant};

fn measure(name: &str, mut f: impl FnMut() -> usize, expected: usize) {
    assert_eq!(f(), expected);
    let mut samples = [0u128; 11];
    for slot in &mut samples {
        let start = Instant::now();
        assert_eq!(black_box(f()), expected);
        *slot = start.elapsed().as_micros();
    }
    samples.sort_unstable();
    println!("{name} median={} us min={} us", samples[5], samples[0]);
}

fn main() {
    for percent in [0, 1, 10, 50] {
        let values = (0..100_000)
            .map(|i| if i % 100 < percent { "false" } else { "123" })
            .collect::<Vec<_>>();
        let input = format!("[{}]", values.join(","));
        measure(
            &format!("batch {percent}% invalid"),
            || {
                from_slice::<u32>(black_box(input.as_bytes()))
                    .unwrap()
                    .valid()
                    .len()
            },
            100_000 - percent * 1000,
        );
    }
    let lines = "123\n".repeat(1_000_000);
    measure(
        "JSONL 1M",
        || {
            Stream::<u32>::new()
                .json_lines(black_box(lines.as_bytes()), |_| {})
                .unwrap()
                .accepted
        },
        1_000_000,
    );
}
