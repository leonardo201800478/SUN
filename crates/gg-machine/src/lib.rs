#![forbid(unsafe_code)]

//! Sega Game Gear machine, dedicated I/O (`$00..$06`), 12-bit CRAM / 160×144 LCD
//! video adapter, shared SMS cartridge mappers, and coarse-grained runtime session.

pub mod io;
pub mod machine;
pub mod memory;
pub mod video;

pub use io::{GgRegion, GgSystemRegisters};
pub use machine::{
    GG_NOMINAL_FPS_NUM_DEN, GG_Z80_CLOCK_HZ, GgMachine, GgPerformanceCounters, GgSnapshotV1,
};
pub use memory::GgMemory;
pub use video::{GG_CRAM_BYTES, GG_LCD_HEIGHT, GG_LCD_WIDTH, GgColorRam};

use sun_audio_policy::AudioProcessingMode;
use sun_frame_pipeline::CompletedFrame;
use sun_sms_machine::{SmsControllerInput, SmsPsgCaptureSample};
use sun_sms_vdp::{SpriteLimitMode, VdpRgbScanline};

/// Output of one completed Game Gear frame step (160×144 RGB8 video + CHRONOS-captured PSG).
#[derive(Debug, Clone)]
pub struct GgFrameOutput {
    pub frame: CompletedFrame<VdpRgbScanline>,
    pub psg_samples: Vec<SmsPsgCaptureSample>,
}

/// Coarse-grained Game Gear session owned by the desktop worker thread.
pub struct GgSession {
    machine: GgMachine,
    audio_policy: AudioProcessingMode,
    sprite_limit_mode: SpriteLimitMode,
    psg_scratch: Vec<SmsPsgCaptureSample>,
}

impl GgSession {
    pub fn new(
        rom: Vec<u8>,
        region: GgRegion,
        audio_policy: AudioProcessingMode,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<Self, String> {
        Self::new_with_bios(rom, None, region, audio_policy, sprite_limit_mode)
    }

    pub fn new_with_bios(
        rom: Vec<u8>,
        bios: Option<Vec<u8>>,
        region: GgRegion,
        audio_policy: AudioProcessingMode,
        sprite_limit_mode: SpriteLimitMode,
    ) -> Result<Self, String> {
        let machine = GgMachine::new_with_bios(rom, bios, region)?;
        Ok(Self {
            machine,
            audio_policy,
            sprite_limit_mode,
            psg_scratch: Vec::with_capacity(4096),
        })
    }

    pub const fn region(&self) -> GgRegion {
        self.machine.region()
    }

    pub const fn mapper_label(&self) -> &'static str {
        self.machine.mapper_label()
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

    pub fn set_start_pressed(&mut self, pressed: bool) {
        self.machine.set_start_pressed(pressed);
    }

    pub fn system_ram(&self) -> &[u8] {
        self.machine.system_ram()
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.machine.cartridge_sram()
    }

    pub fn load_cartridge_sram(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.machine.load_cartridge_sram(bytes)
    }

    pub fn counters(&self) -> GgPerformanceCounters {
        self.machine.counters()
    }

    pub fn snapshot(&self) -> GgSnapshotV1 {
        self.machine.snapshot()
    }

    pub fn restore_snapshot(&mut self, snap: &GgSnapshotV1) -> Result<(), String> {
        self.psg_scratch.clear();
        self.machine.restore_snapshot(snap)
    }

    /// Execute one canonical Game Gear frame with configured audio policy and 160×144 RGB8 output.
    pub fn step_frame(&mut self) -> Result<GgFrameOutput, String> {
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
            .ok_or_else(|| "GG render_video=true returned no scanlines".to_owned())?;
        Ok(GgFrameOutput {
            frame: CompletedFrame::from_scanlines(frame_idx, scanlines),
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
    pub fn run_speculative_frame_without_audio(
        &mut self,
    ) -> Result<CompletedFrame<VdpRgbScanline>, String> {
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
            .ok_or_else(|| "GG speculative render returned no scanlines".to_owned())?;
        Ok(CompletedFrame::from_scanlines(frame_idx, scanlines))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal Game Gear Z80 ROM that:
    /// - Sets VDP R7 = 0 (backdrop index 16 = CRAM entry 16 -> byte offset 32..33)
    /// - Writes 12-bit color $0F0A (R=$A=170, G=$0=0, B=$F=255 -> magenta/violet) to CRAM addr $20/$21
    /// - Reads Port $00 (START + Region) and stores it in RAM $C000
    /// - Writes Port $06 = $F0 (PSG stereo left-only)
    /// - Enables display + VBlank IRQ (R1 = $E0), plays a PSG tone on $7F, loops with EI + HALT.
    fn minimal_gg_rom() -> Vec<u8> {
        let mut rom = vec![0x00; 0x8000];
        let code: &[u8] = &[
            0xF3, // DI
            0xED, 0x56, // IM 1
            0x31, 0xF0, 0xDF, // LD SP,$DFF0
            // Read Port $00 (START + Region) -> ($C000)
            0xDB, 0x00, // IN A,($00)
            0x32, 0x00, 0xC0, // LD ($C000),A
            // Write Port $06 = $F0 (PSG stereo)
            0x3E, 0xF0, // LD A,$F0
            0xD3, 0x06, // OUT ($06),A
            // Set VDP CRAM address $00 (entry 0 = background tile palette index 0)
            0x3E, 0x00, // LD A,$00
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0xC0, // LD A,$C0 (code=3 CRAM write)
            0xD3, 0xBF, // OUT ($BF),A
            // Write 12-bit color: even byte $0A (G=0, R=$A), odd byte $0F (B=$F)
            0x3E, 0x0A, // LD A,$0A
            0xD3, 0xBE, // OUT ($BE),A
            0x3E, 0x0F, // LD A,$0F
            0xD3, 0xBE, // OUT ($BE),A
            // Set VDP R7 = 0 (backdrop index 16)
            0x3E, 0x00, // LD A,$00
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x87, // LD A,$87
            0xD3, 0xBF, // OUT ($BF),A
            // Enable display + VBlank IRQ: R1 = $E0
            0x3E, 0xE0, // LD A,$E0
            0xD3, 0xBF, // OUT ($BF),A
            0x3E, 0x81, // LD A,$81
            0xD3, 0xBF, // OUT ($BF),A
            // PSG Tone 0 audible
            0x3E, 0x88, // LD A,$88
            0xD3, 0x7F, // OUT ($7F),A
            0x3E, 0x90, // LD A,$90 (vol 0 = max)
            0xD3, 0x7F, // OUT ($7F),A
            // Loop
            0xFB, // EI
            0x76, // HALT
            0x18, 0xFD, // JR -3
        ];
        rom[..code.len()].copy_from_slice(code);
        // IM1 IRQ handler at $0038: read VDP status, increment ($C001), EI, RETI
        let irq: &[u8] = &[
            0xF5, // PUSH AF
            0xDB, 0xBF, // IN A,($BF)
            0x3A, 0x01, 0xC0, // LD A,($C001)
            0x3C, // INC A
            0x32, 0x01, 0xC0, // LD ($C001),A
            0xF1, // POP AF
            0xFB, // EI
            0xED, 0x4D, // RETI
        ];
        rom[0x0038..0x0038 + irq.len()].copy_from_slice(irq);
        rom
    }

    #[test]
    fn gg_boots_renders_12bit_cram_160x144_reads_port00_and_triggers_vblank_irq() {
        let mut session = GgSession::new(
            minimal_gg_rom(),
            GgRegion::Export,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();
        session.set_start_pressed(true);

        let out1 = session.step_frame().unwrap();
        let out2 = session.step_frame().unwrap();

        // 144 visible LCD lines
        assert_eq!(out1.frame.scanlines().len(), GG_LCD_HEIGHT);
        assert_eq!(out2.frame.scanlines().len(), GG_LCD_HEIGHT);

        // Port $00: START pressed (bit 7 = 0) + Export (bit 6 = 1) => 0x40
        assert_eq!(session.system_ram()[0], 0x40);
        // VBlank IRQ executed
        assert!(session.system_ram()[1] >= 1);

        // 12-bit CRAM backdrop color (R=$A -> 0xAA, G=$0 -> 0x00, B=$F -> 0xFF)
        let px = out2.frame.scanlines()[72].pixels[80];
        assert_eq!((px.red, px.green, px.blue), (0xAA, 0x00, 0xFF));

        // PSG captured samples with Port $06 stereo mask $F0
        assert!(!out2.psg_samples.is_empty());
        assert_eq!(out2.psg_samples.last().unwrap().fm_audio_control, 0xF0);
    }

    #[test]
    fn gg_audio_disabled_skips_psg_without_altering_video_or_ram() {
        let mut enabled = GgSession::new(
            minimal_gg_rom(),
            GgRegion::Japan,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();
        let mut disabled = GgSession::new(
            minimal_gg_rom(),
            GgRegion::Japan,
            AudioProcessingMode::Disabled,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();

        let out_en = enabled.step_frame().unwrap();
        let out_dis = disabled.step_frame().unwrap();

        assert!(out_dis.psg_samples.is_empty());
        assert_eq!(disabled.counters().psg_input_clocks_advanced, 0);
        assert_eq!(enabled.system_ram(), disabled.system_ram());
        // Japan + START released => bit 7 = 1, bit 6 = 0 => 0x80
        assert_eq!(disabled.system_ram()[0], 0x80);
        assert_eq!(out_en.frame.scanlines(), out_dis.frame.scanlines());
    }

    #[test]
    fn gg_snapshot_restore_is_bit_for_bit_deterministic() {
        let mut session = GgSession::new(
            minimal_gg_rom(),
            GgRegion::Export,
            AudioProcessingMode::Enabled,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();
        session.step_frame().unwrap();
        let snap = session.snapshot();

        let first = session.step_frame().unwrap();
        session.restore_snapshot(&snap).unwrap();
        let second = session.step_frame().unwrap();

        assert_eq!(first.frame.scanlines(), second.frame.scanlines());
        assert_eq!(first.psg_samples, second.psg_samples);
    }

    #[test]
    fn gg_optional_1k_bios_executes_and_hands_off_via_port_3e() {
        // 1 KiB synthetic GG BIOS: writes $5A to RAM $C010, copies the handoff stub
        // (`OUT ($3E),A; JP $0000`) to RAM $C000 (just like the real Sega GG BIOS),
        // and jumps to RAM $C000 with A=$08 to unmap the BIOS and boot the cartridge.
        let mut bios = vec![0x00u8; 0x0400];
        let bios_code: &[u8] = &[
            0xF3, // DI
            0x3E, 0x5A, // LD A,$5A
            0x32, 0x10, 0xC0, // LD ($C010),A
            // Copy 5-byte stub to $C000: D3 3E C3 00 00
            0x3E, 0xD3, 0x32, 0x00, 0xC0, // LD ($C000),$D3
            0x3E, 0x3E, 0x32, 0x01, 0xC0, // LD ($C001),$3E
            0x3E, 0xC3, 0x32, 0x02, 0xC0, // LD ($C002),$C3
            0x3E, 0x00, 0x32, 0x03, 0xC0, // LD ($C003),$00
            0x3E, 0x00, 0x32, 0x04, 0xC0, // LD ($C004),$00
            0x3E, 0x08, // LD A,$08 (disable BIOS bit 3)
            0xC3, 0x00, 0xC0, // JP $C000
        ];
        bios[..bios_code.len()].copy_from_slice(bios_code);

        // Cartridge at $0000 writes $A5 to RAM $C011 and halts.
        let mut rom = vec![0x00u8; 0x8000];
        let cart_code: &[u8] = &[
            0x3E, 0xA5, // LD A,$A5
            0x32, 0x11, 0xC0, // LD ($C011),A
            0x18, 0xFE, // JR $
        ];
        rom[..cart_code.len()].copy_from_slice(cart_code);

        let mut session = GgSession::new_with_bios(
            rom,
            Some(bios),
            GgRegion::Export,
            AudioProcessingMode::Disabled,
            SpriteLimitMode::HardwareLimit,
        )
        .unwrap();
        session.step_frame().unwrap();

        assert_eq!(session.system_ram()[0x10], 0x5A, "BIOS code must run first");
        assert_eq!(
            session.system_ram()[0x11],
            0xA5,
            "Cartridge code must run after OUT ($3E),$08"
        );
        assert!(!session.snapshot().bios_enabled);
    }
}
