use std::hint::black_box;
use std::time::Instant;

use sun_sms_vdp::{
    CRAM_BYTES, DisplayHeight, SmsVdp, SmsVdpInitialState, VDP_MODE4_STATIC_FRAME_LINES,
    VRAM_BYTES, VdpMode4StaticFrame, VdpRgbStaticFrame, VdpSpriteScanline,
};

const FRAMES_PER_SAMPLE: usize = 16;
const WARMUP_RUNS: usize = 3;
const SAMPLES: usize = 101;
const TARGET_FPS: f64 = 800.0;
const DIGEST_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const DIGEST_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy)]
enum OutputMode {
    Sprites,
    Indexed,
    Rgb8,
}

impl OutputMode {
    fn label(self) -> &'static str {
        match self {
            Self::Sprites => "sprites",
            Self::Indexed => "indexed",
            Self::Rgb8 => "rgb8",
        }
    }
}

struct Stats {
    p50_ns_per_frame: f64,
    p95_ns_per_frame: f64,
    p99_ns_per_frame: f64,
    mean_ns_per_frame: f64,
    digest: u64,
}

fn mix(digest: u64, value: u8) -> u64 {
    (digest ^ u64::from(value)).wrapping_mul(DIGEST_PRIME)
}

fn digest_sprites(frame: &VdpSpriteScanline) -> u64 {
    let mut digest = DIGEST_OFFSET;
    for x in 0..256 {
        digest = mix(digest, frame.palette_indices[x]);
        digest = mix(digest, u8::from(frame.opaque[x]));
        digest = mix(digest, frame.sprite_indices[x]);
    }
    digest = mix(digest, u8::from(frame.collision));
    digest = mix(digest, u8::from(frame.overflow));
    mix(digest, frame.sprites_on_line)
}

fn digest_indexed(frame: &VdpMode4StaticFrame) -> u64 {
    let mut digest = DIGEST_OFFSET;
    for line in frame.scanlines() {
        for x in 0..256 {
            digest = mix(digest, line.palette_indices[x]);
            digest = mix(digest, u8::from(line.backdrop[x]));
            digest = mix(digest, line.sprite_indices[x]);
        }
        digest = mix(digest, u8::from(line.sprite_collision));
        digest = mix(digest, u8::from(line.sprite_overflow));
        digest = mix(digest, line.sprites_on_line);
    }
    digest
}

fn digest_rgb8(frame: &VdpRgbStaticFrame) -> u64 {
    let mut digest = DIGEST_OFFSET;
    for line in frame.scanlines() {
        for x in 0..256 {
            let pixel = line.pixels[x];
            digest = mix(digest, pixel.red);
            digest = mix(digest, pixel.green);
            digest = mix(digest, pixel.blue);
            digest = mix(digest, line.sprite_indices[x]);
        }
        digest = mix(digest, u8::from(line.sprite_collision));
        digest = mix(digest, u8::from(line.sprite_overflow));
        digest = mix(digest, line.sprites_on_line);
    }
    digest
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = ((sorted.len() - 1) as f64 * fraction).ceil() as usize;
    sorted[index]
}

fn make_vdp() -> SmsVdp {
    let mut registers = [0; 11];
    registers[0] = 0x06; // SMS1 Mode 4.
    registers[1] = 0x40; // Display enabled, 192-line mode, 8x8 sprites.
    registers[2] = 0xFF; // Name table at $3800.
    registers[3] = 0xFF;
    registers[4] = 0x07;
    registers[5] = 0xFF; // SAT at $3F00, X/pattern table at $3F80.
    registers[6] = 0x04; // Sprite pattern base at $2000.
    registers[7] = 0x03;
    registers[8] = 0;
    registers[9] = 0;

    let mut vram = Box::new([0; VRAM_BYTES]);

    // A deterministic tiled background, so the measured frame includes both
    // background fetch/composition and sprite evaluation/composition.
    for tile in 0..64usize {
        for row in 0..8usize {
            for plane in 0..4usize {
                let pattern = (tile * 32) + (row * 4) + plane;
                vram[pattern] = match plane {
                    0 => 0b1010_1010 ^ (tile as u8).rotate_left(row as u32),
                    1 => 0b1100_1100 ^ (tile as u8).rotate_right(row as u32),
                    2 => 0b1111_0000 ^ (row as u8).wrapping_mul(3),
                    _ => 0b1000_0001 ^ (tile as u8).wrapping_mul(5),
                };
            }
        }
    }

    // Name table: 28 rows x 32 entries, entirely inside $3800-$3EFF.
    const NAME_TABLE_BASE: usize = 0x3800;
    for row in 0..28usize {
        for column in 0..32usize {
            let tile = ((row * 7 + column * 3) % 64) as u16;
            let attributes = if (row + column) % 5 == 0 { 0x0800 } else { 0 };
            let word = tile | attributes | if column % 7 == 0 { 0x1000 } else { 0 };
            let address = NAME_TABLE_BASE + row * 64 + column * 2;
            let [low, high] = word.to_le_bytes();
            vram[address] = low;
            vram[address + 1] = high;
        }
    }

    // 64 SAT entries: eight horizontally distributed sprites on each of eight
    // bands. Each band is 24 lines apart, so every visible sprite row is
    // evaluated with the maximum eight sprites-per-line load.
    const SAT_BASE: usize = 0x3F00;
    for band in 0..8usize {
        let top = (band * 24) as u8;
        let stored_y = top.wrapping_sub(1);
        for slot in 0..8usize {
            let index = band * 8 + slot;
            vram[SAT_BASE + index] = stored_y;
            vram[SAT_BASE + 0x80 + index * 2] = (slot * 32) as u8;
            vram[SAT_BASE + 0x81 + index * 2] = (index % 64) as u8;
        }
    }

    // Sprite pattern table at $2000. Patterns use varying four-plane data;
    // no audio device or audio crate exists
    // in this benchmark's dependency graph.
    for tile in 0..64usize {
        for row in 0..8usize {
            for plane in 0..4usize {
                let address = 0x2000 + tile * 32 + row * 4 + plane;
                vram[address] = match plane {
                    0 => 0xFF ^ (tile as u8).rotate_left(row as u32),
                    1 => 0xAA ^ (row as u8).wrapping_mul(7),
                    2 => 0xCC ^ (tile as u8).wrapping_mul(3),
                    _ => 0xF0 ^ (row as u8).rotate_left(plane as u32),
                };
            }
        }
    }

    let mut cram = [0; CRAM_BYTES];
    for (index, value) in cram.iter_mut().enumerate() {
        *value = ((index as u8).wrapping_mul(13) ^ 0x2D) & 0x3F;
    }

    SmsVdp::new(SmsVdpInitialState {
            part_number: sun_sms_vdp::VdpPartNumber::Sms3155124,
        registers,
        vram,
        cram,
        address: 0,
        code: 0,
        read_buffer: 0,
        control_pending: false,
        first_control_byte: 0,
        frame_interrupt_pending: false,
        line_interrupt_pending: false,
        sprite_overflow: false,
        sprite_collision: false,
        line_counter: 0,
    })
    .expect("synthetic benchmark VDP state must be valid")
}

fn run_batch(vdp: &SmsVdp, mode: OutputMode, scroll: &[u8; VDP_MODE4_STATIC_FRAME_LINES]) {
    for _ in 0..FRAMES_PER_SAMPLE {
        match mode {
            OutputMode::Sprites => {
                for scanline in 0..VDP_MODE4_STATIC_FRAME_LINES as u16 {
                    let sprites = vdp
                        .render_sprites_scanline(scanline, DisplayHeight::Lines192)
                        .expect("benchmark sprite scanline must render");
                    black_box(sprites);
                }
            }
            OutputMode::Indexed => {
                let indexed = vdp
                    .render_mode4_static_frame(scroll)
                    .expect("benchmark Mode 4 frame must render");
                black_box(indexed);
            }
            OutputMode::Rgb8 => {
                let indexed = vdp
                    .render_mode4_static_frame(scroll)
                    .expect("benchmark Mode 4 frame must render");
                let rgb = indexed.convert_to_rgb8(vdp.cram());
                black_box(rgb);
            }
        }
    }
}

fn digest_frame(
    vdp: &SmsVdp,
    mode: OutputMode,
    scroll: &[u8; VDP_MODE4_STATIC_FRAME_LINES],
) -> u64 {
    match mode {
        OutputMode::Sprites => {
            let mut digest = DIGEST_OFFSET;
            for scanline in 0..VDP_MODE4_STATIC_FRAME_LINES as u16 {
                let sprites = vdp
                    .render_sprites_scanline(scanline, DisplayHeight::Lines192)
                    .expect("benchmark sprite scanline must render");
                digest = digest.rotate_left(7) ^ digest_sprites(&sprites);
            }
            digest
        }
        OutputMode::Indexed => {
            let indexed = vdp
                .render_mode4_static_frame(scroll)
                .expect("benchmark Mode 4 frame must render");
            digest_indexed(&indexed)
        }
        OutputMode::Rgb8 => {
            let indexed = vdp
                .render_mode4_static_frame(scroll)
                .expect("benchmark Mode 4 frame must render");
            let rgb = indexed.convert_to_rgb8(vdp.cram());
            digest_rgb8(&rgb)
        }
    }
}

fn measure(mode: OutputMode) -> Stats {
    let vdp = make_vdp();
    let scroll = [0; VDP_MODE4_STATIC_FRAME_LINES];

    let expected_digest = digest_frame(&vdp, mode, &scroll);
    for _ in 0..WARMUP_RUNS {
        run_batch(&vdp, mode, &scroll);
    }

    let mut durations = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let started = Instant::now();
        run_batch(&vdp, mode, &scroll);
        let elapsed = started.elapsed();
        durations.push(elapsed.as_nanos() as f64 / FRAMES_PER_SAMPLE as f64);
    }

    assert_eq!(
        digest_frame(&vdp, mode, &scroll),
        expected_digest,
        "VDP output digest changed across benchmark samples"
    );

    durations.sort_by(f64::total_cmp);
    Stats {
        p50_ns_per_frame: percentile(&durations, 0.50),
        p95_ns_per_frame: percentile(&durations, 0.95),
        p99_ns_per_frame: percentile(&durations, 0.99),
        mean_ns_per_frame: durations.iter().sum::<f64>() / durations.len() as f64,
        digest: expected_digest,
    }
}

fn print_result(mode: OutputMode, stats: &Stats) {
    let p50_fps = 1_000_000_000.0 / stats.p50_ns_per_frame;
    let fps_at_p95_frame_time = 1_000_000_000.0 / stats.p95_ns_per_frame;
    let mean_fps = 1_000_000_000.0 / stats.mean_ns_per_frame;

    println!(
        "{},{:.2},{:.2},{:.2},{:.2},{:.2},{:.2},0x{:016X}",
        mode.label(),
        p50_fps,
        fps_at_p95_frame_time,
        stats.p50_ns_per_frame,
        stats.p95_ns_per_frame,
        stats.p99_ns_per_frame,
        mean_fps,
        stats.digest
    );

    let status = if fps_at_p95_frame_time >= TARGET_FPS {
        "PASS"
    } else {
        "BELOW_TARGET"
    };
    println!(
        "RESULT mode={} median_fps={:.2} fps_at_p95_frame_time={:.2} mean_fps={:.2} p95_frame_ns={:.2} target_fps={:.0} p95_frame_time_gate={}",
        mode.label(),
        p50_fps,
        fps_at_p95_frame_time,
        mean_fps,
        stats.p95_ns_per_frame,
        TARGET_FPS,
        status
    );
}

fn main() {
    println!("SUN V2 SMS1 VDP isolated throughput benchmark");
    println!("scope=VDP-only audio=absent frontend=absent pacing=absent");
    println!(
        "target={}fps frames_per_sample={} warmups={} samples={} display=256x192 sprites=64 max_sprites_per_line=8",
        TARGET_FPS, FRAMES_PER_SAMPLE, WARMUP_RUNS, SAMPLES
    );
    println!(
        "os={} arch={} rust={} commit={}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        option_env!("RUSTC_VERSION").unwrap_or("record rustc -V separately"),
        std::env::var("SUN_BENCH_COMMIT").unwrap_or_else(|_| "UNSET".to_owned())
    );
    println!(
        "mode,median_fps,fps_at_p95_frame_time,p50_frame_ns,p95_frame_ns,p99_frame_ns,mean_fps,digest"
    );

    print_result(OutputMode::Sprites, &measure(OutputMode::Sprites));
    print_result(OutputMode::Indexed, &measure(OutputMode::Indexed));
    print_result(OutputMode::Rgb8, &measure(OutputMode::Rgb8));
}
