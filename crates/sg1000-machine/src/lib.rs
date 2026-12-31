#![forbid(unsafe_code)]

//! Sega SG-1000 machine, memory mappers, and coarse-grained runtime session.
//!
//! Built as a dedicated machine crate sharing `sun-z80-core`, `sun-z80-chronos-bridge`,
//! `sun-chronos-coordinator`, `sun-sms-vdp` (TMS9918A Modes 0/1/2/3), `sun-sms-psg` (SN76489),
//! and `sun-audio-policy` (ADR-0014).

pub mod machine;
pub mod memory;

pub use machine::{
    Sg1000Machine, Sg1000PerformanceCounters, Sg1000SnapshotV1, Sg1000VideoStandard,
};
pub use memory::{
    SG1000_EXTENDED_RAM_BYTES, SG1000_OTHELLO_RAM_BYTES, SG1000_SYSTEM_RAM_BYTES, Sg1000MapperKind,
    Sg1000Memory, Sg1000MemorySnapshot, detect_sg1000_mapper,
};

use sun_audio_policy::AudioProcessingMode;
use sun_sms_machine::{SmsControllerInput, SmsPsgCaptureSample};
use sun_sms_runtime::SmsRuntimeFrame;
use sun_sms_vdp::SpriteLimitMode;

/// Output of one completed SG-1000 frame step (RGB8 video + CHRONOS-captured PSG samples).
#[derive(Debug, Clone)]
pub struct Sg1000FrameOutput {
    pub frame: SmsRuntimeFrame,
    pub psg_samples: Vec<SmsPsgCaptureSample>,
}

/// Coarse-grained SG-1000 session owned by the desktop worker thread.
pub struct Sg1000Session {
    machine: Sg1000Machine,
    audio_policy: AudioProcessingMode,
    sprite_limit_mode: SpriteLimitMode,
    psg_scratch: Vec<SmsPsgCaptureSample>,
}

impl Sg1000Session {
    pub fn new(
        rom: Vec<u8>,
        standard: Sg1000VideoStandard,
        audio_policy: AudioProcessingMode,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<Self, String> {
        let machine = Sg1000Machine::new(rom, standard)?;
        Ok(Self {
            machine,
            audio_policy,
            sprite_limit_mode,
            psg_scratch: Vec::with_capacity(4096),
        })
    }

    pub const fn standard(&self) -> Sg1000VideoStandard {
        self.machine.standard()
    }

    pub const fn mapper(&self) -> Sg1000MapperKind {
        self.machine.mapper()
    }

    pub const fn audio_policy(&self) -> AudioProcessingMode {
        self.audio_policy
    }

    pub fn set_sprite_limit_mode(&mut self, mode: SpriteLimitMode) {
        self.sprite_limit_mode = mode;
    }

    pub fn set_controller_input(&mut self, input: SmsControllerInput) {
        self.machine.set_controller_input(input);
    }

    pub fn system_ram(&self) -> &[u8] {
        self.machine.system_ram()
    }

    pub fn counters(&self) -> Sg1000PerformanceCounters {
        self.machine.counters()
    }

    pub fn snapshot(&self) -> Sg1000SnapshotV1 {
        self.machine.snapshot()
    }

    pub fn restore_snapshot(&mut self, snap: &Sg1000SnapshotV1) -> Result<(), String> {
        self.psg_scratch.clear();
        self.machine.restore_snapshot(snap)
    }

    /// Execute one canonical SG-1000 frame with configured audio policy and RGB8 output.
    pub fn step_frame(&mut self) -> Result<Sg1000FrameOutput, String> {
        self.psg_scratch.clear();
        let frame_idx = self.machine.frame_index();
        let scanlines = self
            .machine
            .step_frame(
                self.audio_policy,
                self.sprite_limit_mode,
                true,
                &mut self.psg_scratch,
            )?
            .ok_or_else(|| "SG-1000 render_video=true returned no scanlines".to_owned())?;
        Ok(Sg1000FrameOutput {
            frame: SmsRuntimeFrame::from_scanlines(frame_idx, scanlines),
            psg_samples: self.psg_scratch.clone(),
        })
    }

    /// Advance one intermediate speculative Run-Ahead frame without audio or RGB8 composition.
    pub fn run_speculative_frame_skip_video_without_audio(&mut self) -> Result<bool, String> {
        let mut empty = Vec::new();
        self.machine.step_frame(
            AudioProcessingMode::Disabled,
            self.sprite_limit_mode,
            false,
            &mut empty,
        )?;
        Ok(true)
    }

    /// Execute the final speculative Run-Ahead frame without audio (ADR-0014).
    pub fn run_speculative_frame_without_audio(&mut self) -> Result<SmsRuntimeFrame, String> {
        let mut empty = Vec::new();
        let frame_idx = self.machine.frame_index();
        let scanlines = self
            .machine
            .step_frame(
                AudioProcessingMode::Disabled,
                self.sprite_limit_mode,
                true,
                &mut empty,
            )?
            .ok_or_else(|| "SG-1000 speculative render returned no scanlines".to_owned())?;
        Ok(SmsRuntimeFrame::from_scanlines(frame_idx, scanlines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal SG-1000 Z80 program that initializes TMS9918A Graphics I (Mode 1),
    /// writes backdrop color 4 (dark blue) to R7, enables display + VBlank IRQ (R1=$E0),
    /// writes a tone to SN76489 PSG ($7F), mirrors a byte in 1 KiB System RAM ($C000/$C400),
    /// and loops with EI + HALT.
    fn minimal_sg1000_rom() -> Vec<u8> {
        let mut rom = vec![0x00; 0x2000];
        let code: &[u8] = &[
            0xF3, // DI
            0x31, 0xF0, 0xDF, // LD SP,$DFF0
            // Write $A5 to $C000 and verify mirror at $C400
            0x3E, 0xA5, // LD A,$A5
            0x32, 0x00, 0xC0, // LD ($C000),A
            // VDP R7 = $04 (backdrop color 4 = dark blue)
            0x3E, 0x04, // LD A,$04
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x87, // LD A,$87 (reg 7)
            0xD3, 0xBF, // OUT ($BF),A
            // VDP R1 = $E0 (16K + display on + frame IRQ enable)
            0x3E, 0xE0, // LD A,$E0
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x81, // LD A,$81 (reg 1)
            0xD3, 0xBF, // OUT ($BF),A
            // PSG Tone 0 frequency & volume 0 (audible)
            0x3E, 0x8F, // LD A,$8F (latch tone 0 low)
            0xD3, 0x7F, // OUT ($7F),A
            0x3E, 0x0A, // LD A,$0A (tone 0 high)
            0xD3, 0x7F, // OUT ($7F),A
            0x3E, 0x90, // LD A,$90 (tone 0 vol = 0)
            0xD3, 0x7F, // OUT ($7F),A
            0xED, 0x56, // IM 1
            0xFB, // EI
            0x76, // HALT
            0x18, 0xFD, // JR -3 (loop HALT)
        ];
        rom[..code.len()].copy_from_slice(code);
        // IM1 ISR at $0038: read VDP status ($BF), increment RAM[$C001], EI, RETI
        let isr: &[u8] = &[
            0xDB, 0xBF, // IN A,($BF)
            0x21, 0x01, 0xC0, // LD HL,$C001
            0x34, // INC (HL)
            0xFB, // EI
            0xED, 0x4D, // RETI
        ];
        rom[0x0038..0x0038 + isr.len()].copy_from_slice(isr);
        rom
    }

    #[test]
    fn sg1000_boots_renders_tms9918a_triggers_vblank_irq_and_captures_psg() {
        let mut session = Sg1000Session::new(
            minimal_sg1000_rom(),
            Sg1000VideoStandard::Ntsc60,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::default(),
        )
        .unwrap();

        let out1 = session.step_frame().unwrap();
        let out2 = session.step_frame().unwrap();

        assert_eq!(out1.frame.scanlines().len(), 192);
        assert_eq!(out2.frame.scanlines().len(), 192);
        // Backdrop color 4 in TMS9918A palette is dark blue (blue > red).
        let px = out2.frame.scanlines()[10].pixels[10];
        assert!(
            px.blue > px.red,
            "expected TMS9918A blue backdrop, got {px:?}"
        );
        // System RAM $C000 written and VBlank ISR incremented $C001.
        assert_eq!(session.system_ram()[0], 0xA5);
        assert!(
            session.system_ram()[1] >= 1,
            "expected VBlank ISR counter >= 1, got {}",
            session.system_ram()[1]
        );
        assert!(!out1.psg_samples.is_empty());
        assert_eq!(session.counters().frames_completed, 2);
    }

    #[test]
    fn sg1000_audio_disabled_skips_psg_without_altering_video_or_ram() {
        let rom = minimal_sg1000_rom();
        let mut enabled = Sg1000Session::new(
            rom.clone(),
            Sg1000VideoStandard::Ntsc60,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::default(),
        )
        .unwrap();
        let mut disabled = Sg1000Session::new(
            rom,
            Sg1000VideoStandard::Ntsc60,
            AudioProcessingMode::Disabled,
            SpriteLimitMode::default(),
        )
        .unwrap();

        let f_en = enabled.step_frame().unwrap();
        let f_dis = disabled.step_frame().unwrap();

        assert!(f_dis.psg_samples.is_empty());
        assert_eq!(disabled.counters().psg_input_clocks_advanced, 0);
        assert_eq!(disabled.system_ram(), enabled.system_ram());
        assert_eq!(f_dis.frame.scanlines(), f_en.frame.scanlines());
    }

    #[test]
    fn sg1000_snapshot_restore_is_bit_for_bit_deterministic() {
        let mut s1 = Sg1000Session::new(
            minimal_sg1000_rom(),
            Sg1000VideoStandard::Ntsc60,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::default(),
        )
        .unwrap();
        let _ = s1.step_frame().unwrap();
        let snap = s1.snapshot();
        let f_orig = s1.step_frame().unwrap();

        s1.restore_snapshot(&snap).unwrap();
        let f_replay = s1.step_frame().unwrap();

        assert_eq!(f_orig.frame.scanlines(), f_replay.frame.scanlines());
        assert_eq!(f_orig.psg_samples, f_replay.psg_samples);
        assert_eq!(s1.system_ram()[0], 0xA5);
    }

    #[test]
    fn sg1000_memory_mappers_handle_ram_mirroring_and_cart_ram() {
        let rom = vec![0x11; 0x8000];
        let mut std_mem = Sg1000Memory::with_mapper(rom.clone(), Sg1000MapperKind::Standard);
        std_mem.write(0xC005, 0x77);
        assert_eq!(std_mem.read(0xC405), 0x77);
        assert_eq!(std_mem.read(0xFC05), 0x77);

        let mut castle = Sg1000Memory::with_mapper(rom.clone(), Sg1000MapperKind::CastleRam8k);
        castle.write(0x8123, 0x42);
        assert_eq!(castle.read(0x8123), 0x42);
        assert_eq!(castle.read(0xA123), 0x42);

        let mut othello = Sg1000Memory::with_mapper(rom.clone(), Sg1000MapperKind::OthelloRam2k);
        othello.write(0x8010, 0x99);
        assert_eq!(othello.read(0x8810), 0x99);

        let mut tw_a = Sg1000Memory::with_mapper(rom, Sg1000MapperKind::TaiwanRam2000);
        tw_a.write(0x2100, 0x55);
        assert_eq!(tw_a.read(0x2100), 0x55);
    }
}
