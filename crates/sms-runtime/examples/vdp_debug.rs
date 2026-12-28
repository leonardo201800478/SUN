//! Temporary lead-only debug probe (not part of the deliverable).

use std::env;

use sun_sms_runtime::{SMS1_NTSC_JAPAN, SmsRuntime, SmsRuntimeBootMode, SmsRuntimeMedia};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rom_path = env::args().nth(1).expect("rom path");
    let frames: u64 = env::args()
        .nth(2)
        .map(|v| v.parse().unwrap())
        .unwrap_or(5);
    let media = SmsRuntimeMedia::read_file(&rom_path)?;
    let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
        media,
        SMS1_NTSC_JAPAN,
        0x4B45_4E53,
        SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
    )?;
    println!("initial vdp: {:?}", runtime.debug_vdp_snapshot().registers);
    println!("initial cpu: {:?}", runtime.debug_cpu_registers());
    let mut capture = vec![
        sun_sms_runtime::SmsPsgCaptureSample {
            at: sun_chronos_time::MachineTime::ZERO,
            output: sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        };
        64
    ];
    let mut samples = Vec::new();
    for frame in 0..frames {
        let result = runtime.run_software_modeled_frame_with_psg_capture_and_software_wait(
            0,
            &mut capture,
            &mut samples,
        );
        let vdp = runtime.debug_vdp_snapshot();
        let cpu = runtime.debug_cpu_registers();
        println!(
            "frame {frame} result={:?} registers={:?} address={:04X} code={} cram0..8={:?} frame_irq={} line_irq={} vram_nonzero={}",
            result.map(|_| "ok"),
            vdp.registers,
            vdp.address,
            vdp.code,
            &vdp.cram[..8],
            vdp.frame_interrupt_pending,
            vdp.line_interrupt_pending,
            vdp.vram.iter().filter(|b| **b != 0).count(),
        );
        println!("  cpu pc={:04X} a={:02X} bc={:04X} de={:04X} hl={:04X} sp={:04X} i={:02X} r={:02X}",
            cpu.pc, cpu.a, cpu.bc, cpu.de, cpu.hl, cpu.sp, cpu.i, cpu.r);
    }
    Ok(())
}
