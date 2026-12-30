#![forbid(unsafe_code)]

//! Release benchmark for the SUN V2 YM2413 (OPLL) core.
//!
//! Measures:
//! 1. Single active melody channel cost per sample.
//! 2. All 9 active melody channels cost per sample & per 1024-sample block.
//! 3. Rhythm mode (6 melody + 5 percussion voices) cost per sample & per NTSC frame (829 samples).

use std::hint::black_box;
use std::time::Instant;

use sun_sms_ym2413::{SmsYm2413, YM2413_INPUT_CLOCK_DIVIDER, Ym2413DigitalOutput};

const WARMUP_ITERS: usize = 64;
const BLOCK_SAMPLES: usize = 1024;
const NTSC_FRAME_SAMPLES: usize = 829; // 59,736 Z80 T-states / 72

fn setup_channels(active_channels: usize, rhythm: bool) -> SmsYm2413 {
    let mut chip = SmsYm2413::new();
    let melody = if rhythm { 6 } else { active_channels.min(9) };
    for ch in 0..melody {
        let inst = ((ch % 15) + 1) as u8;
        let fnum = 0x0100 + (ch as u16) * 17;
        let block = (3 + (ch % 3)) as u8;
        chip.write_register(0x30 + ch as u8, (inst << 4) | 0x01);
        chip.write_register(0x10 + ch as u8, (fnum & 0xFF) as u8);
        chip.write_register(
            0x20 + ch as u8,
            0x10 | ((block & 0x07) << 1) | ((fnum >> 8) as u8 & 1),
        );
    }
    if rhythm {
        chip.write_register(0x16, 0x20);
        chip.write_register(0x26, 0x05);
        chip.write_register(0x17, 0x50);
        chip.write_register(0x27, 0x05);
        chip.write_register(0x18, 0xC0);
        chip.write_register(0x28, 0x01);
        chip.write_register(0x36, 0x00);
        chip.write_register(0x37, 0x00);
        chip.write_register(0x38, 0x00);
        chip.write_register(0x0E, 0x3F); // Rhythm enable + all 5 voices
    }
    chip
}

fn bench_workload(
    name: &str,
    active_channels: usize,
    rhythm: bool,
    samples_per_iter: usize,
    iters: usize,
) {
    let mut chip = setup_channels(active_channels, rhythm);
    let mut buf = vec![Ym2413DigitalOutput::default(); samples_per_iter];
    let clocks = (samples_per_iter as u128) * u128::from(YM2413_INPUT_CLOCK_DIVIDER);

    for _ in 0..WARMUP_ITERS {
        let n = chip.advance_input_clocks_into(clocks, &mut buf).unwrap();
        black_box(n);
        black_box(buf[0]);
    }

    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let start = Instant::now();
    for _ in 0..iters {
        let n = chip.advance_input_clocks_into(clocks, &mut buf).unwrap();
        black_box(n);
        for s in &buf {
            hash ^= s.mixed_sum as u64;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    let elapsed_ns = start.elapsed().as_nanos() as f64;
    let total_samples = (samples_per_iter * iters) as f64;
    let ns_per_sample = elapsed_ns / total_samples;
    let us_per_iter = (elapsed_ns / (iters as f64)) / 1000.0;
    let us_per_frame = (ns_per_sample * (NTSC_FRAME_SAMPLES as f64)) / 1000.0;
    let pct_60fps = (us_per_frame / 16_666.67) * 100.0;

    println!(
        "{name}: samples/iter={samples_per_iter} iters={iters} | ns/sample={ns_per_sample:.1} | us/iter={us_per_iter:.2} | est_us/ntsc_frame={us_per_frame:.2} ({pct_60fps:.2}% of 16.67ms) | digest={hash:016x}"
    );
}

fn main() {
    println!("SUN V2 YM2413 (OPLL) Release Benchmark");
    bench_workload("1ch_melody_block1024", 1, false, BLOCK_SAMPLES, 2000);
    bench_workload("9ch_melody_block1024", 9, false, BLOCK_SAMPLES, 2000);
    bench_workload("rhythm_6mel_5perc_block1024", 9, true, BLOCK_SAMPLES, 2000);
    bench_workload(
        "9ch_melody_ntsc_frame829",
        9,
        false,
        NTSC_FRAME_SAMPLES,
        2000,
    );
}
