//! Disposable instruction-batch CPU prototype; benchmark-only, never production.
//! It implements only the opcodes emitted by its generated ROM. Port behavior is
//! a deterministic fixture, not VDP/PSG device timing or production bus behavior.
//! WAIT, IRQ/NMI, snapshots, mapper, raster rendering and PCM are deliberately absent.

use std::{error::Error, hint::black_box, time::Instant};
use sun_chronos_coordinator::{AdvanceConstraints, AdvanceOutcome, plan_advance, validate_outcome};
use sun_chronos_time::MachineTime;
use sun_sms_runtime::{
    SMS1_NTSC_TICKS_PER_FRAME, SMS1_NTSC_TICKS_PER_TSTATE, SMS1_NTSC_TSTATES_PER_FRAME,
};

const WARMUP: usize = 3;
const SAMPLES: usize = 101;
const ROM_SIZE: usize = 0x8000;
const PSG_SETUP: [u8; 3] = [0x8A, 0x00, 0x90];
const VDP_SETUP: [(u8, u8); 7] = [
    (0, 0x04),
    (1, 0x40),
    (2, 0x0E),
    (3, 0xFF),
    (5, 0x7E),
    (6, 0x04),
    (7, 0x00),
];

#[derive(Clone, Default)]
struct FastCpu {
    pc: u16,
    a: u8,
    b: u8,
    hl: u16,
    total_tstates: u128,
    instructions: u64,
    io_reads: u64,
    io_writes: u64,
    psg_writes: [u8; 3],
    psg_write_count: usize,
    vdp_registers: [u8; 11],
    vdp_control_first: Option<u8>,
    vdp_data_reads: u64,
}

impl FastCpu {
    fn fetch(&mut self, rom: &[u8]) -> Result<u8, Box<dyn Error>> {
        let value = *rom
            .get(usize::from(self.pc))
            .ok_or("instruction fetch outside generated ROM")?;
        self.pc = self.pc.wrapping_add(1);
        Ok(value)
    }

    fn read_memory(&self, rom: &[u8], address: u16) -> u8 {
        // Fixed 16KiB benchmark window mirror only; not the SMS production mapper.
        let mapped = if address >= 0x4000 {
            0x4000 | ((address - 0x4000) & 0x3FFF)
        } else {
            address
        };
        rom[usize::from(mapped)]
    }

    fn write_port(&mut self, port: u8, value: u8) {
        self.io_writes += 1;
        match port {
            0x7F => {
                if self.psg_write_count < self.psg_writes.len() {
                    self.psg_writes[self.psg_write_count] = value;
                    self.psg_write_count += 1;
                }
            }
            0xBF => {
                if let Some(data) = self.vdp_control_first.take() {
                    if value & 0x80 != 0 {
                        if let Some(register) =
                            self.vdp_registers.get_mut(usize::from(value & 0x0F))
                        {
                            *register = data;
                        }
                    }
                } else {
                    self.vdp_control_first = Some(value);
                }
            }
            _ => {}
        }
    }

    fn read_port(&mut self, port: u8) -> u8 {
        self.io_reads += 1;
        if port == 0xBE {
            self.vdp_data_reads += 1;
            0
        } else {
            0xFF
        }
    }

    fn step(&mut self, rom: &[u8]) -> Result<u8, Box<dyn Error>> {
        let opcode = self.fetch(rom)?;
        let cycles = match opcode {
            0x06 => {
                self.b = self.fetch(rom)?;
                7
            }
            0x10 => {
                let displacement = self.fetch(rom)? as i8;
                self.b = self.b.wrapping_sub(1);
                if self.b != 0 {
                    self.pc = self.pc.wrapping_add_signed(i16::from(displacement));
                    13
                } else {
                    8
                }
            }
            0x21 => {
                let low = self.fetch(rom)?;
                let high = self.fetch(rom)?;
                self.hl = u16::from_le_bytes([low, high]);
                10
            }
            0x23 => {
                self.hl = self.hl.wrapping_add(1);
                6
            }
            0x3E => {
                self.a = self.fetch(rom)?;
                7
            }
            0x7E => {
                self.a = self.read_memory(rom, self.hl);
                7
            }
            0x04 => {
                self.b = self.b.wrapping_add(1);
                4
            }
            0xD3 => {
                let port = self.fetch(rom)?;
                self.write_port(port, self.a);
                11
            }
            0xDB => {
                let port = self.fetch(rom)?;
                self.a = self.read_port(port);
                11
            }
            0xC3 => {
                let low = self.fetch(rom)?;
                let high = self.fetch(rom)?;
                self.pc = u16::from_le_bytes([low, high]);
                10
            }
            _ => {
                return Err(format!(
                    "unsupported prototype opcode {opcode:#04X} at {:#06X}",
                    self.pc.wrapping_sub(1)
                )
                .into());
            }
        };
        self.instructions = self
            .instructions
            .checked_add(1)
            .ok_or("instruction counter overflow")?;
        Ok(cycles)
    }

    fn run_until(&mut self, rom: &[u8], horizon: u128) -> Result<u64, Box<dyn Error>> {
        let start = self.total_tstates;
        while self.total_tstates < horizon {
            let remaining = horizon - self.total_tstates;
            // Every implemented prototype opcode costs at most 11T. The normal
            // path therefore has no snapshot/copy; preserve state only in the
            // final sub-11T window where an instruction could cross the horizon.
            let before = (remaining < 11).then(|| self.clone());
            let cycles = u128::from(self.step(rom)?);
            let next = self
                .total_tstates
                .checked_add(cycles)
                .ok_or("T-state counter overflow")?;
            if next > horizon {
                if let Some(before) = before {
                    *self = before;
                }
                return Err(format!("instruction crosses CHRONOS horizon: current={}, cost={cycles}, horizon={horizon}",
                    self.total_tstates).into());
            }
            self.total_tstates = next;
        }
        if self.total_tstates != horizon {
            return Err("batch did not stop exactly at its horizon".into());
        }
        u64::try_from(self.total_tstates - start)
            .map_err(|_| "frame T-state delta exceeds u64".into())
    }

    fn digest(&self) -> u64 {
        let bytes = [
            self.pc as u8,
            (self.pc >> 8) as u8,
            self.a,
            self.b,
            self.hl as u8,
            (self.hl >> 8) as u8,
            self.vdp_registers[0],
            self.vdp_registers[1],
            self.vdp_registers[2],
            self.vdp_registers[3],
            self.vdp_registers[5],
            self.vdp_registers[6],
            self.vdp_registers[7],
            self.psg_writes[0],
            self.psg_writes[1],
            self.psg_writes[2],
        ];
        bytes
            .into_iter()
            .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
            })
    }
}

fn generated_workload_rom() -> Result<(Vec<u8>, u16), Box<dyn Error>> {
    let mut program = Vec::with_capacity(128);
    for value in PSG_SETUP {
        program.extend_from_slice(&[0x3E, value, 0xD3, 0x7F]);
    }
    for (register, value) in VDP_SETUP {
        program.extend_from_slice(&[0x3E, value, 0xD3, 0xBF, 0x3E, 0x80 | register, 0xD3, 0xBF]);
    }
    // 26T alignment delay: LD B,1 (7T); OUT ($00),A (11T, ignored port);
    // DJNZ +0 with B=1 (8T, not taken). This makes setup exactly 342T.
    program.extend_from_slice(&[0x06, 0x01, 0xD3, 0x00, 0x10, 0x00]);
    program.extend_from_slice(&[0x21, 0x00, 0x40]); // LD HL,$4000
    let loop_pc = u16::try_from(program.len())?;
    // 38T loop: LD A,(HL); INC HL; IN A,($BE); INC B; JP loop.
    program.extend_from_slice(&[
        0x7E,
        0x23,
        0xDB,
        0xBE,
        0x04,
        0xC3,
        loop_pc as u8,
        (loop_pc >> 8) as u8,
    ]);
    let mut rom = vec![0x00; ROM_SIZE];
    for (index, byte) in rom[0x4000..0x8000].iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(37).wrapping_add(0x5A);
    }
    rom[..program.len()].copy_from_slice(&program);
    Ok((rom, loop_pc))
}

fn run_frame(cpu: &mut FastCpu, rom: &[u8], now: &mut MachineTime) -> Result<u64, Box<dyn Error>> {
    let current = *now;
    let target = MachineTime::from_ticks(
        current
            .ticks()
            .checked_add(SMS1_NTSC_TICKS_PER_FRAME)
            .ok_or("CHRONOS target overflow")?,
    );
    let plan = plan_advance(current, target, AdvanceConstraints::new(target))?;
    let granted_master_ticks = plan
        .limit()
        .ticks()
        .checked_sub(current.ticks())
        .ok_or("CHRONOS plan regressed before CPU execution")?;
    if granted_master_ticks % SMS1_NTSC_TICKS_PER_TSTATE != 0 {
        return Err("safe horizon is not representable as a whole Z80 T-state".into());
    }
    let granted_tstates = granted_master_ticks / SMS1_NTSC_TICKS_PER_TSTATE;
    let cpu_horizon = cpu
        .total_tstates
        .checked_add(granted_tstates)
        .ok_or("CPU horizon overflow")?;
    let advanced = cpu.run_until(rom, cpu_horizon)?;
    if advanced != SMS1_NTSC_TSTATES_PER_FRAME {
        return Err("frame did not consume the exact SMS1 NTSC T-state budget".into());
    }
    validate_outcome(current, plan, AdvanceOutcome::Reached { at: plan.limit() })?;
    *now = plan.limit();
    Ok(advanced)
}

pub fn run() -> Result<String, Box<dyn Error>> {
    let (rom, loop_pc) = generated_workload_rom()?;
    let mut cpu = FastCpu::default();
    let mut now = MachineTime::ZERO;
    for _ in 0..WARMUP {
        run_frame(&mut cpu, &rom, &mut now)?;
    }

    if cpu.pc != loop_pc || cpu.psg_writes != PSG_SETUP {
        return Err("generated ROM did not reach the expected PSG/loop state".into());
    }
    for (register, value) in VDP_SETUP {
        if cpu.vdp_registers[usize::from(register)] != value {
            return Err(format!("VDP R{register} setup mismatch").into());
        }
    }
    if cpu.vdp_registers[0] & 0x04 == 0 || cpu.vdp_registers[1] & 0x40 == 0 {
        return Err("Mode 4/display-enable setup was not observed".into());
    }
    if cpu.vdp_data_reads == 0 {
        return Err("workload did not exercise VDP data-port reads".into());
    }

    let mut times = Vec::with_capacity(SAMPLES);
    let mut instruction_delta = 0_u64;
    let mut reads_delta = 0_u64;
    let mut writes_delta = 0_u64;
    let mut vdp_reads_delta = 0_u64;
    let mut tstates_total = 0_u64;
    let mut digest = 0_u64;
    for _ in 0..SAMPLES {
        let before = (
            cpu.instructions,
            cpu.io_reads,
            cpu.io_writes,
            cpu.vdp_data_reads,
        );
        let started = Instant::now();
        tstates_total += run_frame(&mut cpu, &rom, &mut now)?;
        times.push(u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX));
        instruction_delta += cpu.instructions - before.0;
        reads_delta += cpu.io_reads - before.1;
        writes_delta += cpu.io_writes - before.2;
        vdp_reads_delta += cpu.vdp_data_reads - before.3;
        digest = black_box(cpu.digest());
    }
    times.sort_unstable();
    let percentile = |p: usize| {
        let rank = (times.len() * p).div_ceil(100);
        times[rank.saturating_sub(1)]
    };
    let mean = (times.iter().map(|v| u128::from(*v)).sum::<u128>() / times.len() as u128) as u64;
    let p50 = percentile(50);
    let p95 = percentile(95);
    let p99 = percentile(99);
    let fps = |ns: u64| {
        if ns == 0 {
            0.0
        } else {
            1_000_000_000.0 / ns as f64
        }
    };

    Ok(format!(
        concat!(
            "Z80 batch prototype: BENCHMARK ONLY; NOT A PRODUCTION EXECUTOR\n",
            "workload=generated 32KiB ROM; VDP Mode 4/display enabled; PSG Tone 0 writes; ROM-window reads; VDP data-port reads\n",
            "scope=instruction interpreter + deterministic port fixture + CHRONOS horizon plan/validation; no production bus, authorization, device clocks, WAIT, IRQ/NMI, snapshots, renderer or PCM\n",
            "frame_master_ticks={} master_ticks_per_tstate={} frame_tstates={} warmup={} measured={}\n",
            "tstates_total={} instructions={} io_reads={} io_writes={} vdp_data_reads={} digest={:016x}\n",
            "mean_ns={} p50_ns={} p95_ns={} p99_ns={} fps_p50={:.1} fps_p95={:.1}\n",
            "p95_under_500us={}\n"
        ),
        SMS1_NTSC_TICKS_PER_FRAME,
        SMS1_NTSC_TICKS_PER_TSTATE,
        SMS1_NTSC_TSTATES_PER_FRAME,
        WARMUP,
        SAMPLES,
        tstates_total,
        instruction_delta,
        reads_delta,
        writes_delta,
        vdp_reads_delta,
        digest,
        mean,
        p50,
        p95,
        p99,
        fps(p50),
        fps(p95),
        if p95 <= 500_000 { "PASS" } else { "FAIL" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_mode4_psg_workload_reaches_each_exact_chronos_frame_horizon() {
        let (rom, _) = generated_workload_rom().unwrap();
        let mut cpu = FastCpu::default();
        let mut now = MachineTime::ZERO;
        for _ in 0..(WARMUP + 2) {
            assert_eq!(
                run_frame(&mut cpu, &rom, &mut now).unwrap(),
                SMS1_NTSC_TSTATES_PER_FRAME
            );
        }
        assert_eq!(cpu.psg_writes, PSG_SETUP);
        assert_eq!(cpu.vdp_registers[0], 0x04);
        assert_eq!(cpu.vdp_registers[1], 0x40);
        assert!(cpu.vdp_data_reads > 0);
    }

    #[test]
    fn rejects_instruction_crossing_horizon_without_mutating_cpu() {
        let (rom, _) = generated_workload_rom().unwrap();
        let mut cpu = FastCpu::default();
        assert!(cpu.run_until(&rom, 6).is_err());
        assert_eq!(cpu.total_tstates, 0);
        assert_eq!(cpu.pc, 0);
    }
}
