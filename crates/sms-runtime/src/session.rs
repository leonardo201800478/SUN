//! Explicit SMS media-to-runtime composition.
//!
//! This module does not implement BIOS boot, reset defaults, physical mapper
//! identification, physical clock selection, or console I/O. The high-level
//! media path classifies software mapper behavior with the V1 algorithm and
//! admits only the implemented Sega Standard mapping; explicit low-level
//! session configuration continues to require caller-supplied mapping state.

use core::fmt;

use sun_chronos_coordinator::TemporalIdentity;
use sun_chronos_time::{ClockDomain, ClockError, ClockRatio, MachineTime};
use sun_device_contracts::{DeviceIdentity, DeviceRevision};
use sun_sms_firmware::{
    FirmwareImage, SmsFirmwareCatalogEntry, SmsFirmwareMapping, SmsFirmwareModel,
};
use sun_sms_machine::{
    DeviceModelIdentity, SmsMachine, SmsMachineContext, SmsMachineContextAuthority,
    SmsSoftwareProfile, SmsVdpRasterCursor, VdpRasterDispatchError, SMS1_NTSC_JAPAN,
};
use sun_sms_memory::{
    BIOS_POWER_ON_CONTROL, BiosMappingKind, BiosRom, Cartridge, CartridgeError, CartridgeSramSize,
    FirmwareMappingError, MemoryControl, SYSTEM_RAM_BYTES, SegaMapperRevision, SmsMapperDetection,
    SmsMemory, SmsSoftwareMapper,
};
use sun_sms_psg::{PsgError, SmsPsg, SmsPsgSnapshotV1};
use sun_sms_vdp::{SmsVdp, SmsVdpInitialState, VdpError};
use sun_z80_core::{Z80ArchitecturalState, Z80InterruptMode, Z80Registers};

pub const SMS1_NTSC_TICKS_PER_TSTATE: u128 = 3;
pub const SMS1_NTSC_TICKS_PER_PIXEL: u128 = 2;
pub const SMS1_NTSC_TSTATES_PER_LINE: u128 = 228;
pub const SMS1_NTSC_PIXELS_PER_LINE: u128 = 342;
pub const SMS1_NTSC_TICKS_PER_LINE: u128 = 684;
pub const SMS1_NTSC_LINES_PER_FRAME: u128 = 262;
pub const SMS1_PAL_LINES_PER_FRAME: u128 = 313;
pub const SMS1_NTSC_TSTATES_PER_FRAME: u64 = 59_736;
pub const SMS1_PAL_TSTATES_PER_FRAME: u64 = 71_364;
pub const SMS1_NTSC_TICKS_PER_FRAME: u128 = 179_208;
pub const SMS1_PAL_TICKS_PER_FRAME: u128 = 214_092;

use crate::{SmsRuntime, SmsRuntimeMedia};

/// Explicit firmware policy for one SMS software-compatibility session.
#[derive(Debug, Default)]
pub enum SmsRuntimeBootMode {
    /// Start a cartridge through the explicit compatibility firmware-bypass state.
    /// This is a software-compatibility profile, not a claim about Mark III power-on.
    #[default]
    ExplicitCompatibilityFirmwareBypass,
    /// Backward-compatible spelling for the explicit compatibility bypass.
    DirectCartridge,
    /// Map a previously content-validated Master System firmware image.
    WithBios(FirmwareImage),
    /// Map a catalog-identified BIOS using its explicit mapping contract.
    WithCatalogBios {
        entry: SmsFirmwareCatalogEntry,
        image: FirmwareImage,
    },
}

/// Explicit cartridge mapping selected by the session owner.
///
/// There is intentionally no Auto/header/extension-based variant. The Sega
/// mapper's initial banks, control byte and revision are all caller-supplied.
/// This selects only the initial memory mapping; CPU mapper-register writes
/// remain subject to the machine's existing fail-closed admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmsCartridgeMapping {
    /// Unbanked linear image mapped into the cartridge address window.
    Linear,
    /// Sega mapper with explicit initial register state and revision.
    SegaMapper {
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
    },
    /// Sega mapper with explicit initial register state, revision, and cartridge SRAM capacity.
    SegaMapperWithSram {
        initial_banks: [u8; 3],
        initial_control: u8,
        revision: SegaMapperRevision,
        sram_size: CartridgeSramSize,
    },
    /// Codemasters mapper ($0000/$4000/$8000 slots + optional 8 KiB RAM at $A000-$BFFF).
    Codemasters,
    /// Korean mapper (fixed slots 0-1, switchable slot 2 via $A000).
    Korean,
    /// MSX / Zemina 8 KiB mapper ($0000-$0003).
    Msx,
    /// Nemesis (MSX 8 KiB variant with last bank at $0000-$1FFF).
    Nemesis,
    /// Janggun 8 KiB mapper ($4000/$6000/$8000/$A000 + $FFFE/$FFFF).
    Janggun,
    /// 4 PAK All Action mapper ($3FFE/$7FFF/$BFFF).
    FourPak,
    /// Korean multi-cartridge mapper family (11 Gearsystem variants).
    KoreanMultiCart(sun_sms_memory::KoreanMultiCartVariant),
}

/// Complete explicit input required to compose one SMS runtime session.
///
/// No Default implementation is provided. In particular, callers must supply
/// the immutable machine context, clock domain, complete Z80 architectural
/// state, cartridge mapping, memory-control value, initial system RAM, VDP and
/// PSG device states, the first VDP raster cursor and sprite-line policy. These
/// are not inferred from the ROM header, filename, region guess, or host environment.
pub struct SmsRuntimeSessionConfig {
    pub machine_context: SmsMachineContext,
    pub clock_domain: ClockDomain,
    pub z80_registers: Z80Registers,
    pub z80_architectural_state: Z80ArchitecturalState,
    pub cartridge_mapping: SmsCartridgeMapping,
    pub memory_control: MemoryControl,
    pub initial_system_ram: [u8; SYSTEM_RAM_BYTES],
    pub vdp_initial_state: SmsVdpInitialState,
    pub psg_initial_state: SmsPsgSnapshotV1,
    pub raster_cursor: SmsVdpRasterCursor,
    pub sprite_limit_mode: crate::SpriteLimitMode,
}

/// Failure while composing a runtime from immutable media and explicit state.
#[derive(Debug)]
pub enum SmsRuntimeSessionError {
    Cartridge(CartridgeError),
    Vdp(VdpError),
    Psg(PsgError),
    Raster(VdpRasterDispatchError),
    SoftwareRaster(crate::SmsRuntimeSoftwareFrameError),
    Clock(ClockError),
    Context(sun_sms_machine::ContextError),
    UnsupportedSoftwareProfile(&'static str),
    UnsupportedMapper(SmsMapperDetection),
    FirmwareModelMismatch(SmsFirmwareModel),
    FirmwareMapping(FirmwareMappingError),
    FirmwareBuild(BiosBuildError),
    MissingCartridge,
}

impl fmt::Display for SmsRuntimeSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SmsRuntimeSessionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Cartridge(error) => Some(error),
            Self::Vdp(error) => Some(error),
            Self::Psg(error) => Some(error),
            Self::Raster(error) => Some(error),
            Self::SoftwareRaster(error) => Some(error),
            Self::Clock(error) => Some(error),
            Self::Context(error) => Some(error),
            Self::FirmwareMapping(error) => Some(error),
            Self::FirmwareBuild(error) => Some(error),
            Self::MissingCartridge => None,
            Self::UnsupportedSoftwareProfile(_)
            | Self::UnsupportedMapper(_)
            | Self::FirmwareModelMismatch(_) => None,
        }
    }
}

/// Convert an already validated catalogue image into its complete BIOS/OS-ROM mapping.
///
/// The BIOS remains one immutable image; internal games are never split into cartridges.
pub fn build_bios_rom(
    entry: &SmsFirmwareCatalogEntry,
    image: FirmwareImage,
) -> Result<BiosRom, BiosBuildError> {
    if image.descriptor() != &entry.descriptor {
        return Err(BiosBuildError::DescriptorMismatch(entry.descriptor.id()));
    }
    let mapping = match entry.mapping {
        SmsFirmwareMapping::ConventionalBios8KiB => BiosMappingKind::Linear8KiB,
        SmsFirmwareMapping::InternalRomSlot2 | SmsFirmwareMapping::InternalRomSlots1And2 => {
            BiosMappingKind::SegaInternal {
                initial_banks: [0, 1, 2],
                initial_control: 0,
                revision: SegaMapperRevision::Standard,
            }
        }
        SmsFirmwareMapping::Unresolved => {
            return Err(BiosBuildError::MappingUnresolved(entry.descriptor.id()));
        }
    };
    BiosRom::new(image.into_bytes(), mapping).map_err(BiosBuildError::InvalidImage)
}

#[derive(Debug)]
pub enum BiosBuildError {
    MappingUnresolved(&'static str),
    DescriptorMismatch(&'static str),
    InvalidImage(CartridgeError),
}
impl fmt::Display for BiosBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BiosBuildError {}

impl SmsRuntime {
    /// Compose the first supported SMS session using the default direct-cartridge path.
    ///
    /// The profile is explicit and must be exactly SMS1_NTSC_JAPAN. The owner ID
    /// is supplied by the session owner and must be unique for the active runtime
    /// lineage. This constructor enables the admitted NTSC software raster schedule.
    /// Compatibility reset values remain software-model choices, not universal
    /// physical power-on state claims.
    pub fn from_media_for_profile(
        media: SmsRuntimeMedia,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
    ) -> Result<Self, SmsRuntimeSessionError> {
        Self::from_optional_media_for_profile_with_boot_mode(
            Some(media),
            profile,
            z80_owner,
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
        )
    }

    /// Compose an SMS1 profile session with an explicit firmware policy.
    ///
    /// ExplicitCompatibilityFirmwareBypass is the default. It initializes the
    /// compatibility stack, memory-control mirror and input latch. WithBios accepts
    /// only an already validated conventional 8 KiB Master System image.
    pub fn from_media_for_profile_with_boot_mode(
        media: SmsRuntimeMedia,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
        boot_mode: SmsRuntimeBootMode,
    ) -> Result<Self, SmsRuntimeSessionError> {
        Self::from_optional_media_for_profile_with_boot_mode(
            Some(media),
            profile,
            z80_owner,
            boot_mode,
        )
    }

    /// Compose an SMS1 profile session with an explicit cartridge SRAM capacity.
    ///
    /// Capacity is supplied explicitly by the caller and is never inferred from
    /// ROM size, title, header, or mapper family.
    pub fn from_media_for_profile_with_sram(
        media: SmsRuntimeMedia,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
        sram_size: CartridgeSramSize,
    ) -> Result<Self, SmsRuntimeSessionError> {
        Self::from_optional_media_for_profile_with_boot_mode_and_sram(
            Some(media),
            profile,
            z80_owner,
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
            Some(sram_size),
        )
    }

    /// Compose an SMS1 profile session with explicit firmware policy and optional cartridge SRAM.
    pub fn from_media_for_profile_with_boot_mode_and_sram(
        media: SmsRuntimeMedia,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
        boot_mode: SmsRuntimeBootMode,
        cartridge_sram: Option<CartridgeSramSize>,
    ) -> Result<Self, SmsRuntimeSessionError> {
        Self::from_optional_media_for_profile_with_boot_mode_and_sram(
            Some(media),
            profile,
            z80_owner,
            boot_mode,
            cartridge_sram,
        )
    }

    /// Compose a BIOS session with an optional external cartridge.
    /// None models an empty cartridge slot; it does not extract or synthesize
    /// any built-in firmware game.
    pub fn from_optional_media_for_profile_with_boot_mode(
        media: Option<SmsRuntimeMedia>,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
        boot_mode: SmsRuntimeBootMode,
    ) -> Result<Self, SmsRuntimeSessionError> {
        Self::from_optional_media_for_profile_with_boot_mode_and_sram(
            media, profile, z80_owner, boot_mode, None,
        )
    }

    /// Compose a BIOS or direct-cartridge session with optional external cartridge
    /// and explicitly declared cartridge SRAM capacity.
    pub fn from_optional_media_for_profile_with_boot_mode_and_sram(
        media: Option<SmsRuntimeMedia>,
        profile: SmsSoftwareProfile,
        z80_owner: u64,
        boot_mode: SmsRuntimeBootMode,
        cartridge_sram: Option<CartridgeSramSize>,
    ) -> Result<Self, SmsRuntimeSessionError> {
        let detected_mapper = media.as_ref().map(|item| item.mapper_detection().mapper());

        let profile_identity = profile.profile_identity().ok_or(
            SmsRuntimeSessionError::UnsupportedSoftwareProfile(profile.id()),
        )?;
        let device_model = DeviceModelIdentity::new(
            profile.id(),
            profile.revision(),
            profile.contract_revision(),
        )
        .map_err(SmsRuntimeSessionError::Context)?;
        let hardware =
            DeviceIdentity::new("sms-physical-identity-unresolved", DeviceRevision::Unknown)
                .ok_or(SmsRuntimeSessionError::UnsupportedSoftwareProfile(
                    profile.id(),
                ))?;
        let mut authority =
            SmsMachineContextAuthority::new(z80_owner).map_err(SmsRuntimeSessionError::Context)?;
        let context = authority
            .next_context(profile_identity, device_model, hardware)
            .map_err(SmsRuntimeSessionError::Context)?;

        // ClockRatio is local Z80 T-states per common CHRONOS tick.
        // 1/3 therefore makes every Z80 T-state exactly three integer ticks.
        let clock = ClockDomain::new(
            ClockRatio::new(1, SMS1_NTSC_TICKS_PER_TSTATE as u64)
                .map_err(SmsRuntimeSessionError::Clock)?,
            MachineTime::ZERO,
        );
        let raster_cursor = SmsVdpRasterCursor::new(
            TemporalIdentity {
                owner: z80_owner,
                id: 1,
                generation: 1,
            },
            profile.video_region(),
            profile.display_height(),
            0,
            0,
        )
        .map_err(SmsRuntimeSessionError::Raster)?;

        let cartridge = media
            .map(|media| {
                let mapper = detected_mapper.unwrap_or(SmsSoftwareMapper::SegaStandard);
                let image = media.into_image();
                match (mapper, cartridge_sram) {
                    (SmsSoftwareMapper::Codemasters, _) => Cartridge::new_codemasters_image(image),
                    (SmsSoftwareMapper::Korean, _) => Cartridge::new_korean_image(image),
                    (SmsSoftwareMapper::Msx, _) => Cartridge::new_msx_image(image),
                    (SmsSoftwareMapper::Nemesis, _) => Cartridge::new_nemesis_image(image),
                    (SmsSoftwareMapper::Janggun, _) => Cartridge::new_janggun_image(image),
                    (SmsSoftwareMapper::FourPak, _) => Cartridge::new_fourpak_image(image),
                    (SmsSoftwareMapper::KoreanMultiCart(variant), _) => {
                        Cartridge::new_korean_multicart_image(image, variant)
                    }
                    (SmsSoftwareMapper::SegaExtended, Some(sram_size)) => {
                        Cartridge::new_sega_image_with_sram(
                            image,
                            [0, 1, 2],
                            0,
                            SegaMapperRevision::Extended,
                            sram_size,
                        )
                    }
                    (SmsSoftwareMapper::SegaExtended, None) => {
                        Cartridge::new_sega_image(image, [0, 1, 2], 0, SegaMapperRevision::Extended)
                    }
                    (SmsSoftwareMapper::SegaStandard, Some(sram_size)) => {
                        Cartridge::new_sega_image_with_sram(
                            image,
                            [0, 1, 2],
                            0,
                            SegaMapperRevision::Standard,
                            sram_size,
                        )
                    }
                    (SmsSoftwareMapper::SegaStandard, None) => {
                        Cartridge::new_sega_image(image, [0, 1, 2], 0, SegaMapperRevision::Standard)
                    }
                }
                .map_err(SmsRuntimeSessionError::Cartridge)
            })
            .transpose()?;
        let mut initial_system_ram = [0; SYSTEM_RAM_BYTES];
        let mut z80_registers = Z80Registers::default();
        let mut z80_architectural_state = Z80ArchitecturalState::default();
        let (bios, memory_control) = match boot_mode {
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass
            | SmsRuntimeBootMode::DirectCartridge => {
                if cartridge.is_none() {
                    return Err(SmsRuntimeSessionError::MissingCartridge);
                }
                // OBSERVATION: compatibility bypass state for SMS1 software.
                // Real SMS BIOS initializes SP=$DFF0, ($C000)=$AB, and IM 1 before
                // jumping to the cartridge; this is not a physical power-on claim.
                z80_registers.sp = 0xDFF0;
                z80_architectural_state.interrupt_mode = Z80InterruptMode::Mode1;
                initial_system_ram[0] = 0xAB; // $C000 mirrors the $3E latch.
                (None, MemoryControl::from_port_value(0xAB))
            }
            SmsRuntimeBootMode::WithBios(firmware) => {
                let model = firmware.descriptor().model();
                if model != SmsFirmwareModel::MasterSystem {
                    return Err(SmsRuntimeSessionError::FirmwareModelMismatch(model));
                }
                let bios = BiosRom::new(firmware.into_bytes(), BiosMappingKind::Linear8KiB)
                    .map_err(|error| {
                        SmsRuntimeSessionError::FirmwareBuild(BiosBuildError::InvalidImage(error))
                    })?;
                (
                    Some(bios),
                    MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
                )
            }
            SmsRuntimeBootMode::WithCatalogBios { entry, image } => {
                let model = image.descriptor().model();
                if model != SmsFirmwareModel::MasterSystem {
                    return Err(SmsRuntimeSessionError::FirmwareModelMismatch(model));
                }
                let entry_model = entry.descriptor.model();
                if entry_model != SmsFirmwareModel::MasterSystem {
                    return Err(SmsRuntimeSessionError::FirmwareModelMismatch(entry_model));
                }
                let bios =
                    build_bios_rom(&entry, image).map_err(SmsRuntimeSessionError::FirmwareBuild)?;
                (
                    Some(bios),
                    MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
                )
            }
        };
        let memory =
            SmsMemory::with_bios_and_cartridge(bios, cartridge, memory_control, initial_system_ram);

        let vdp = SmsVdp::new(SmsVdpInitialState {
            part_number: profile.vdp_part_number(),
            registers: [0; sun_sms_vdp::REGISTER_COUNT],
            vram: Box::new([0; sun_sms_vdp::VRAM_BYTES]),
            cram: [0; sun_sms_vdp::CRAM_BYTES],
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
        .map_err(SmsRuntimeSessionError::Vdp)?;
        let psg = SmsPsg::new(SmsPsgSnapshotV1 {
            tone_periods: [1; 3],
            attenuation: [15; 4],
            noise_control: 0,
            latched_register: 0,
            input_divider_phase: 0,
            tone_counters: [1; 3],
            tone_outputs: [false; 3],
            noise_counter: 1,
            noise_counter_output: false,
            lfsr: 0x8000,
            noise_clock_model: sun_sms_psg::NoiseClockModel::SmsPowerCounterObservation,
            tone_counter_write_policy: sun_sms_psg::ToneCounterWritePolicy::PreserveCurrentCounter,
            noise_divider_write_policy: sun_sms_psg::NoiseDividerWritePolicy::PreserveCurrentPhase,
            tone2_noise_clock_policy:
                sun_sms_psg::Tone2NoiseClockPolicy::SmsCompatibilityClampToOne,
        })
        .map_err(SmsRuntimeSessionError::Psg)?;
        let mut machine = SmsMachine::new_with_architectural_state(
            context,
            clock,
            z80_registers,
            z80_architectural_state,
            memory,
            vdp,
            psg,
        );
        machine.set_export_th_readback(!profile.is_japanese_th());
        let mut runtime = Self::new_with_context_authority(machine, raster_cursor, authority)
            .map_err(SmsRuntimeSessionError::Raster)?;
        // Autonomous raster cadence is currently admitted only for the
        // SMS1 Japan/NTSC software-compatibility profile. Other declared
        // regional profiles still compose with their own identity, but leave
        // raster scheduling to an explicitly supplied boundary stream.
        if profile.id() == SMS1_NTSC_JAPAN.id() {
            runtime
                .enable_software_modeled_raster()
                .map_err(SmsRuntimeSessionError::SoftwareRaster)?;
        }
        Ok(runtime)
    }

    /// Consume loaded media and compose memory, machine and runtime from explicit state.
    ///
    /// This is a composition constructor, not a boot/reset routine. It does not
    /// choose a BIOS, CPU reset state, mapper, memory-control value, RAM contents,
    /// VDP/PSG state, clock ratio, region, display height, raster phase or physical
    /// hardware profile. The caller supplies each one in config.
    ///
    /// A successful result means only that the supplied components were
    /// structurally composable. Standard Sega mapper writes and canonical VDP
    /// data/control ports are admitted only under the explicit SMS1 NTSC Japan
    /// software profile and their operation preconditions. All other I/O, mapper
    /// operations and unresolved PSG modes retain their fail-closed machine gates.
    /// This explicit-state constructor leaves autonomous raster disabled until the
    /// caller opts into the admitted software-modeled schedule. Composition is not
    /// evidence that a ROM has booted or that gameplay is available.
    pub fn from_media_with_explicit_state(
        media: SmsRuntimeMedia,
        config: SmsRuntimeSessionConfig,
    ) -> Result<Self, SmsRuntimeSessionError> {
        let vdp = SmsVdp::new(config.vdp_initial_state).map_err(SmsRuntimeSessionError::Vdp)?;
        let psg = SmsPsg::new(config.psg_initial_state).map_err(SmsRuntimeSessionError::Psg)?;

        let image = media.into_image();
        let cartridge =
            match config.cartridge_mapping {
                SmsCartridgeMapping::Linear => {
                    Cartridge::new_linear_image(image).map_err(SmsRuntimeSessionError::Cartridge)?
                }
                SmsCartridgeMapping::SegaMapper {
                    initial_banks,
                    initial_control,
                    revision,
                } => Cartridge::new_sega_image(image, initial_banks, initial_control, revision)
                    .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::SegaMapperWithSram {
                    initial_banks,
                    initial_control,
                    revision,
                    sram_size,
                } => Cartridge::new_sega_image_with_sram(
                    image,
                    initial_banks,
                    initial_control,
                    revision,
                    sram_size,
                )
                .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::Codemasters => Cartridge::new_codemasters_image(image)
                    .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::Korean => {
                    Cartridge::new_korean_image(image).map_err(SmsRuntimeSessionError::Cartridge)?
                }
                SmsCartridgeMapping::Msx => {
                    Cartridge::new_msx_image(image).map_err(SmsRuntimeSessionError::Cartridge)?
                }
                SmsCartridgeMapping::Nemesis => Cartridge::new_nemesis_image(image)
                    .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::Janggun => Cartridge::new_janggun_image(image)
                    .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::FourPak => Cartridge::new_fourpak_image(image)
                    .map_err(SmsRuntimeSessionError::Cartridge)?,
                SmsCartridgeMapping::KoreanMultiCart(variant) => {
                    Cartridge::new_korean_multicart_image(image, variant)
                        .map_err(SmsRuntimeSessionError::Cartridge)?
                }
            };

        let memory = SmsMemory::new(cartridge, config.memory_control, config.initial_system_ram);
        let machine = SmsMachine::new_with_architectural_state(
            config.machine_context,
            config.clock_domain,
            config.z80_registers,
            config.z80_architectural_state,
            memory,
            vdp,
            psg,
        );

        let mut runtime =
            Self::new(machine, config.raster_cursor).map_err(SmsRuntimeSessionError::Raster)?;
        runtime.set_sprite_limit_mode(config.sprite_limit_mode);
        Ok(runtime)
    }

    pub fn cartridge_sram_size(&self) -> Option<CartridgeSramSize> {
        self.machine.cartridge_sram_size()
    }

    pub fn cartridge_sram(&self) -> Option<&[u8]> {
        self.machine.cartridge_sram()
    }

    pub fn load_cartridge_sram(&mut self, contents: &[u8]) -> Result<(), CartridgeError> {
        self.machine.load_cartridge_sram(contents)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SmsCartridgeMapping, SmsRuntimeBootMode, SmsRuntimeSessionConfig, SmsRuntimeSessionError,
    };
    use crate::{SmsRuntime, SmsRuntimeMedia};
    use sun_chronos_coordinator::TemporalIdentity;
    use sun_chronos_time::{ClockDomain, ClockRatio, MachineTime};
    use sun_device_contracts::{DeviceIdentity, DeviceRevision, ProfileIdentity};
    use sun_sms_machine::SMS1_NTSC_JAPAN;
    use sun_sms_machine::{DeviceModelIdentity, SmsMachineContextAuthority, SmsVdpRasterCursor};
    use sun_sms_memory::{
        CartridgeError, MemoryControl, SMS_HEADER_MAGIC, SYSTEM_RAM_BYTES, SegaMapperRevision,
        SmsSoftwareMapper,
    };
    use sun_sms_psg::{
        NoiseClockModel, NoiseDividerWritePolicy, SmsPsgSnapshotV1, Tone2NoiseClockPolicy,
        ToneCounterWritePolicy,
    };
    use sun_sms_vdp::{
        CRAM_BYTES, DisplayHeight, REGISTER_COUNT, SmsVdpInitialState, VRAM_BYTES, VdpPartNumber,
        VdpRegion,
    };
    use sun_z80_core::{Z80ArchitecturalState, Z80InterruptMode, Z80Registers};

    fn codemasters_test_rom() -> Vec<u8> {
        let mut bytes = vec![0; 0x8000];
        bytes[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
        let header = &mut bytes[0x7FE0..0x7FF0];
        header[0] = 2;
        header[1] = 0x01;
        header[2] = 0x01;
        header[3] = 0x24;
        header[4] = 0x12;
        header[5] = 0x34;
        let checksum = 0x1234_u16;
        header[6..8].copy_from_slice(&checksum.to_le_bytes());
        header[8..10].copy_from_slice(&checksum.wrapping_neg().to_le_bytes());
        bytes
    }

    #[test]
    fn codemasters_mapper_is_detected_and_composed_into_runtime() {
        let media = SmsRuntimeMedia::from_bytes("codemasters.sms", codemasters_test_rom()).unwrap();
        assert_eq!(
            media.mapper_detection().mapper(),
            SmsSoftwareMapper::Codemasters
        );
        let runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 97).unwrap();
        assert_eq!(
            runtime.machine().memory().cartridge().mapper_kind(),
            sun_sms_memory::MapperKind::Codemasters
        );
    }

    #[test]
    fn extended_sega_mapper_is_detected_and_composed_into_runtime() {
        let mut bytes = vec![0xFF; 0x10_4000];
        bytes[0x7FF0..0x7FF8].copy_from_slice(SMS_HEADER_MAGIC);
        let media = SmsRuntimeMedia::from_bytes("extended-sega.sms", bytes).unwrap();
        assert_eq!(
            media.mapper_detection().mapper(),
            SmsSoftwareMapper::SegaExtended
        );
        let runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 98).unwrap();
        assert_eq!(
            runtime.machine().memory().cartridge().sega_revision(),
            Some(SegaMapperRevision::Extended)
        );
    }

    fn session_config(cartridge_mapping: SmsCartridgeMapping) -> SmsRuntimeSessionConfig {
        // Synthetic fixture identities and 1:1 clock are test-only; no hardware
        // model or physical SMS clock is asserted by this fixture.
        let mut authority = SmsMachineContextAuthority::new(7).unwrap();
        let context = authority
            .next_context(
                ProfileIdentity::new("sms1-test-profile", 1, 1).unwrap(),
                DeviceModelIdentity::new("sms1-test-model", 1, 1).unwrap(),
                DeviceIdentity::new("sms1-test-device", DeviceRevision::Exact(1)).unwrap(),
            )
            .unwrap();
        let clock = ClockDomain::new(ClockRatio::new(1, 1).unwrap(), MachineTime::ZERO);
        let raster_cursor = SmsVdpRasterCursor::new(
            TemporalIdentity {
                owner: 42,
                id: 3,
                generation: 9,
            },
            VdpRegion::Ntsc,
            DisplayHeight::Lines192,
            0,
            0,
        )
        .unwrap();

        SmsRuntimeSessionConfig {
            machine_context: context,
            clock_domain: clock,
            z80_registers: Z80Registers::default(),
            z80_architectural_state: Z80ArchitecturalState::synthetic_zeroed(),
            cartridge_mapping,
            memory_control: MemoryControl::from_port_value(0xAB),
            initial_system_ram: [0; SYSTEM_RAM_BYTES],
            vdp_initial_state: SmsVdpInitialState {
                part_number: VdpPartNumber::Sms3155124,
                registers: [0; REGISTER_COUNT],
                vram: Box::new([0; VRAM_BYTES]),
                cram: [0; CRAM_BYTES],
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
            },
            psg_initial_state: SmsPsgSnapshotV1 {
                tone_periods: [1; 3],
                attenuation: [15; 4],
                noise_control: 0,
                latched_register: 0,
                input_divider_phase: 0,
                tone_counters: [1; 3],
                tone_outputs: [false; 3],
                noise_counter: 1,
                noise_counter_output: false,
                lfsr: 0x8000,
                noise_clock_model: NoiseClockModel::SmsPowerCounterObservation,
                tone_counter_write_policy: ToneCounterWritePolicy::PreserveCurrentCounter,
                noise_divider_write_policy: NoiseDividerWritePolicy::PreserveCurrentPhase,
                tone2_noise_clock_policy: Tone2NoiseClockPolicy::BlockUnresolved,
            },
            raster_cursor,
            sprite_limit_mode: crate::SpriteLimitMode::HardwareLimit,
        }
    }

    #[test]
    fn composes_runtime_only_from_explicit_linear_media_and_state() {
        let media = SmsRuntimeMedia::from_bytes("fixture.sms", vec![0x00]).unwrap();
        let config = session_config(SmsCartridgeMapping::Linear);
        let expected_cursor = config.raster_cursor;

        let runtime = SmsRuntime::from_media_with_explicit_state(media, config).unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(runtime.raster_cursor(), Some(expected_cursor));
        assert_eq!(
            runtime.sprite_limit_mode(),
            crate::SpriteLimitMode::HardwareLimit
        );
    }

    #[test]
    fn linear_mapping_rejects_rom_larger_than_the_cartridge_window() {
        let media = SmsRuntimeMedia::from_bytes("oversized.sms", vec![0; 0xC001]).unwrap();
        let config = session_config(SmsCartridgeMapping::Linear);

        assert!(matches!(
            SmsRuntime::from_media_with_explicit_state(media, config),
            Err(SmsRuntimeSessionError::Cartridge(
                CartridgeError::LinearRomExceedsCartridgeWindow
            ))
        ));
    }

    #[test]
    fn sega_mapper_requires_explicit_initial_banks_control_and_revision() {
        let media = SmsRuntimeMedia::from_bytes("sega-mapper.sms", vec![0; 0x1_0000]).unwrap();
        let config = session_config(SmsCartridgeMapping::SegaMapper {
            initial_banks: [0, 1, 2],
            initial_control: 0,
            revision: SegaMapperRevision::Standard,
        });

        let runtime = SmsRuntime::from_media_with_explicit_state(media, config).unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn sms1_profile_runtime_executes_mapper_write_and_vdp_data_port_write() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::{SMS1_NTSC_JAPAN, WaitSampleInput};
        use sun_sms_memory::BusRead;

        let mut rom = vec![0; 8 * 0x4000];
        for (bank, bytes) in rom.chunks_mut(0x4000).enumerate() {
            bytes.fill(bank as u8);
        }
        // LD A,3; LD ($FFFE),A; LD BC,$12BE; LD A,$5A; OUT (C),A.
        rom[..12].copy_from_slice(&[
            0x3E, 0x03, 0x32, 0xFE, 0xFF, 0x01, 0xBE, 0x12, 0x3E, 0x5A, 0xED, 0x79,
        ]);
        let media = SmsRuntimeMedia::from_bytes("software-mapper-vdp.sms", rom).unwrap();
        let mut runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 7).unwrap();

        let report = runtime
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(147)),
                49,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 49);
        assert_eq!(report.end_time, MachineTime::from_ticks(147));
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(1), Some(3));
        assert_eq!(runtime.machine().memory().read(0x4000), BusRead::Driven(3));
        assert_eq!(runtime.machine().memory().read(0xFFFE), BusRead::Driven(3));
        let vdp = runtime.machine().vdp().snapshot();
        assert_eq!(vdp.vram[0], 0x5A);
        assert_eq!(vdp.address, 1);
    }
    #[test]
    fn executes_first_rom_fixture_through_chronos_and_is_chunk_invariant() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::WaitSampleInput;
        use sun_sms_memory::BusRead;

        // Small source-authored SMS ROM: LD A,$A5; LD HL,$C000; LD (HL),A; JR -2.
        // It intentionally avoids I/O, mapper writes, interrupts and VDP timing.
        let mut rom = vec![0; 0x2000];
        rom[..8].copy_from_slice(&[0x3E, 0xA5, 0x21, 0x00, 0xC0, 0x77, 0x18, 0xFE]);

        let one_shot_media = SmsRuntimeMedia::from_bytes("sun-first-rom.sms", rom.clone()).unwrap();
        let rom_sha256 = one_shot_media.sha256_hex();
        let partitioned_media = SmsRuntimeMedia::from_bytes("sun-first-rom.sms", rom).unwrap();

        assert_eq!(one_shot_media.size_bytes(), 0x2000);
        assert!(one_shot_media.header().is_none());
        assert_eq!(partitioned_media.sha256_hex(), rom_sha256);

        let mut one_shot = SmsRuntime::from_media_with_explicit_state(
            one_shot_media,
            session_config(SmsCartridgeMapping::Linear),
        )
        .unwrap();
        let mut partitioned = SmsRuntime::from_media_with_explicit_state(
            partitioned_media,
            session_config(SmsCartridgeMapping::Linear),
        )
        .unwrap();

        let one_shot_report = one_shot
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(24)),
                24,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        let first_partition = partitioned
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(12)),
                12,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        let second_partition = partitioned
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(24)),
                12,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        assert_eq!(one_shot_report.tstates_completed, 24);
        assert_eq!(one_shot_report.end_time, MachineTime::from_ticks(24));
        assert_eq!(
            first_partition.tstates_completed + second_partition.tstates_completed,
            24
        );
        assert_eq!(second_partition.end_time, MachineTime::from_ticks(24));

        for runtime in [&one_shot, &partitioned] {
            let registers = runtime.machine().bridge().cpu().registers();
            assert_eq!(registers.a, 0xA5);
            assert_eq!(registers.hl, 0xC000);
            assert_eq!(registers.pc, 0x0006);
            assert_eq!(
                runtime.machine().memory().read(0xC000),
                BusRead::Driven(0xA5)
            );
            assert_eq!(runtime.current_time(), MachineTime::from_ticks(24));
        }

        assert_eq!(
            one_shot.machine().bridge().cpu().snapshot(),
            partitioned.machine().bridge().cpu().snapshot()
        );
        assert_eq!(
            one_shot.machine().bridge().adapter().snapshot(),
            partitioned.machine().bridge().adapter().snapshot()
        );
        assert_eq!(
            one_shot.machine().psg().snapshot(),
            partitioned.machine().psg().snapshot()
        );
    }
    #[test]
    fn sms1_profile_builder_uses_explicit_compatibility_bypass_defaults() {
        use sun_sms_machine::SMS1_NTSC_JAPAN;
        use sun_sms_memory::{BusRead, MapperKind};

        let media =
            SmsRuntimeMedia::from_bytes("profile-defaults.sms", vec![0x00; 0x1_0000]).unwrap();
        let runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 77).unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(
            runtime.machine().context().profile().id(),
            "sms1-ntsc-japan"
        );
        assert_eq!(runtime.machine().bridge().clock().ratio().numerator(), 1);
        assert_eq!(runtime.machine().bridge().clock().ratio().denominator(), 3);
        assert_eq!(
            runtime.machine().memory().memory_control().port_value(),
            0xAB
        );
        assert_eq!(
            runtime.machine().memory().cartridge().mapper_kind(),
            MapperKind::Sega
        );
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(0), Some(0));
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(1), Some(1));
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(2), Some(2));
        assert_eq!(
            runtime.machine().memory().cartridge().sega_control(),
            Some(0)
        );
        assert_eq!(runtime.machine().memory().firmware_len(), None);
        assert_eq!(runtime.machine().controller_port_3f(), 0xFF);
        assert_eq!(runtime.machine().bridge().cpu().registers().sp, 0xDFF0);
        assert_eq!(
            runtime.machine().memory().read(0xC000),
            BusRead::Driven(0xAB)
        );
        assert_eq!(
            runtime.machine().memory().read(0x0000),
            BusRead::Driven(0x00)
        );
        assert_eq!(
            runtime.machine().bridge().cpu().registers(),
            Z80Registers {
                sp: 0xDFF0,
                ..Z80Registers::default()
            }
        );
    }

    #[test]
    fn sms1_profile_executes_exactly_one_ntsc_frame_and_is_partition_invariant() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::SMS1_NTSC_JAPAN;
        use sun_sms_machine::WaitSampleInput;

        let rom = vec![0x00; 0x1_0000];
        let one_shot_media = SmsRuntimeMedia::from_bytes("one-frame.sms", rom.clone()).unwrap();
        let partitioned_media = SmsRuntimeMedia::from_bytes("one-frame.sms", rom).unwrap();
        let mut one_shot =
            SmsRuntime::from_media_for_profile(one_shot_media, SMS1_NTSC_JAPAN, 78).unwrap();
        let mut partitioned =
            SmsRuntime::from_media_for_profile(partitioned_media, SMS1_NTSC_JAPAN, 78).unwrap();

        let one_shot_report = one_shot
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(super::SMS1_NTSC_TICKS_PER_FRAME)),
                super::SMS1_NTSC_TSTATES_PER_FRAME,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        let first_partition = partitioned
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(90_000)),
                30_000,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();
        let second_partition = partitioned
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(super::SMS1_NTSC_TICKS_PER_FRAME)),
                super::SMS1_NTSC_TSTATES_PER_FRAME - 30_000,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        assert_eq!(
            one_shot_report.tstates_completed,
            super::SMS1_NTSC_TSTATES_PER_FRAME
        );
        assert_eq!(
            one_shot_report.end_time,
            MachineTime::from_ticks(super::SMS1_NTSC_TICKS_PER_FRAME)
        );
        assert_eq!(
            first_partition.tstates_completed + second_partition.tstates_completed,
            super::SMS1_NTSC_TSTATES_PER_FRAME
        );
        assert_eq!(
            second_partition.end_time,
            MachineTime::from_ticks(super::SMS1_NTSC_TICKS_PER_FRAME)
        );
        assert_eq!(
            one_shot.machine().bridge().clock().total_cycles(),
            u128::from(super::SMS1_NTSC_TSTATES_PER_FRAME)
        );
        assert_eq!(
            one_shot.machine().bridge().cpu().snapshot(),
            partitioned.machine().bridge().cpu().snapshot()
        );
        assert_eq!(
            one_shot.machine().bridge().adapter().snapshot(),
            partitioned.machine().bridge().adapter().snapshot()
        );
        assert_eq!(
            one_shot.machine().psg().snapshot(),
            partitioned.machine().psg().snapshot()
        );
    }

    #[test]
    fn explicit_with_bios_maps_validated_firmware_without_embedding_rom_bytes() {
        use sun_sms_firmware::{
            BuiltInContent, FirmwareDescriptor, FirmwareImage, FirmwareMarket, SmsFirmwareModel,
        };
        use sun_sms_machine::SMS1_NTSC_JAPAN;
        use sun_sms_memory::BusRead;

        const BIOS_SHA256: [u8; 32] = [
            0xb9, 0xc2, 0xaa, 0x1a, 0x13, 0x9f, 0x44, 0xe7, 0x26, 0x6d, 0xab, 0xbe, 0xda, 0x89,
            0x73, 0x13, 0x94, 0xfd, 0x67, 0x0b, 0xe1, 0xfc, 0x27, 0x38, 0xe8, 0xb4, 0xb7, 0xb6,
            0x56, 0xdb, 0x4e, 0x64,
        ];
        let descriptor = FirmwareDescriptor::new(
            "synthetic-sms-bios",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Japan,
            "synthetic-test",
            BuiltInContent::Unknown,
            0x2000,
            BIOS_SHA256,
            "unit-test vector",
        )
        .unwrap();
        let mut bios_bytes = vec![0; 0x2000];
        bios_bytes[..3].copy_from_slice(b"abc");
        let firmware = FirmwareImage::from_bytes(bios_bytes, descriptor).unwrap();
        let media = SmsRuntimeMedia::from_bytes("with-bios.sms", vec![0x11; 0x8000]).unwrap();
        let runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
            media,
            SMS1_NTSC_JAPAN,
            80,
            super::SmsRuntimeBootMode::WithBios(firmware),
        )
        .unwrap();

        assert_eq!(runtime.machine().memory().firmware_len(), Some(0x2000));
        assert_eq!(
            runtime.machine().memory().read(0x0000),
            BusRead::Driven(b'a')
        );
        assert_eq!(
            runtime.machine().memory().read(0x0002),
            BusRead::Driven(b'c')
        );
        // The conventional 8 KiB BIOS mirrors across the full 0000..BFFF window.
        assert_eq!(
            runtime.machine().memory().read(0x2000),
            BusRead::Driven(b'a')
        );
    }

    #[test]
    fn catalogued_internal_game_firmware_keeps_all_bytes_and_owns_banks_without_cartridge() {
        use sun_sms_firmware::{
            BuiltInContent, FirmwareDescriptor, FirmwareImage, FirmwareMarket,
            SmsFirmwareBootEvidence, SmsFirmwareCatalogEntry, SmsFirmwareConsoleVariant,
            SmsFirmwareId, SmsFirmwareKind, SmsFirmwareMapping, SmsFirmwareModel,
        };
        use sun_sms_memory::{
            BIOS_POWER_ON_CONTROL, BusRead, MemoryControl, SYSTEM_RAM_BYTES, SmsMemory,
        };

        let mut export_bytes = Vec::with_capacity(8 * 0x4000);
        for bank in 0..8_u8 {
            export_bytes.extend(std::iter::repeat_n(0xB0 + bank, 0x4000));
        }
        let export_digest = [
            0x7c, 0xc9, 0x12, 0xc9, 0x0f, 0x9a, 0x71, 0x35, 0xb6, 0xbd, 0xf9, 0x4c, 0x70, 0x24,
            0xe2, 0xf7, 0x10, 0x92, 0xfa, 0xe8, 0xf9, 0x9c, 0x61, 0x14, 0x7d, 0xd4, 0x84, 0xbb,
            0x89, 0x48, 0xf0, 0x44,
        ];
        let export_descriptor = FirmwareDescriptor::new(
            "synthetic-export-internal-game",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Export,
            "synthetic-128k",
            BuiltInContent::AlexKiddInMiracleWorld,
            export_bytes.len(),
            export_digest,
            "synthetic bank-marker fixture",
        )
        .unwrap();
        let export_image = FirmwareImage::from_bytes(export_bytes, export_descriptor).unwrap();
        let export_entry = SmsFirmwareCatalogEntry {
            id: SmsFirmwareId::AlexKiddUsEuBrazil1990,
            name: "Synthetic export internal-game firmware",
            descriptor: export_descriptor,
            crc32: None,
            sha1: None,
            md5: None,
            kind: SmsFirmwareKind::BuiltInGameFirmware,
            console: SmsFirmwareConsoleVariant::Sms1AndSms2,
            mapping: SmsFirmwareMapping::InternalRomSlot2,
            boot_evidence: SmsFirmwareBootEvidence::MappingDocumentedBootUnverified,
            evidence: &["synthetic mapping fixture"],
        };
        let export_bios = super::build_bios_rom(&export_entry, export_image).unwrap();
        let mut export_memory = SmsMemory::with_bios_and_cartridge(
            Some(export_bios),
            None,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );

        assert_eq!(export_memory.read(0x0000), BusRead::Driven(0xB0));
        assert_eq!(export_memory.read(0x4000), BusRead::Driven(0xB1));
        assert_eq!(export_memory.read(0x8000), BusRead::Driven(0xB2));
        export_memory.write(0xFFFF, 7);
        assert_eq!(export_memory.read(0x8000), BusRead::Driven(0xB7));

        let mut europe_bytes = Vec::with_capacity(16 * 0x4000);
        for bank in 0..16_u8 {
            europe_bytes.extend(std::iter::repeat_n(0xC0 + bank, 0x4000));
        }
        let europe_digest = [
            0x53, 0xc7, 0xe8, 0x79, 0x53, 0xaa, 0x2d, 0x02, 0xc7, 0x70, 0x41, 0x0f, 0x89, 0xa4,
            0x05, 0x27, 0x6b, 0x13, 0x46, 0x66, 0x15, 0x2c, 0xf0, 0x45, 0x57, 0x6e, 0x2b, 0x37,
            0x12, 0x36, 0xb6, 0xcf,
        ];
        let europe_descriptor = FirmwareDescriptor::new(
            "synthetic-europe-internal-game",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Europe,
            "synthetic-256k",
            BuiltInContent::Sonic,
            europe_bytes.len(),
            europe_digest,
            "synthetic bank-marker fixture",
        )
        .unwrap();
        let europe_image = FirmwareImage::from_bytes(europe_bytes, europe_descriptor).unwrap();
        let europe_entry = SmsFirmwareCatalogEntry {
            id: SmsFirmwareId::SonicEurope,
            name: "Synthetic Europe SMS2 internal-game firmware",
            descriptor: europe_descriptor,
            crc32: None,
            sha1: None,
            md5: None,
            kind: SmsFirmwareKind::BuiltInGameFirmware,
            console: SmsFirmwareConsoleVariant::Sms2,
            mapping: SmsFirmwareMapping::InternalRomSlots1And2,
            boot_evidence: SmsFirmwareBootEvidence::MappingDocumentedBootUnverified,
            evidence: &["synthetic mapping fixture"],
        };
        let europe_bios = super::build_bios_rom(&europe_entry, europe_image).unwrap();
        let mut europe_memory = SmsMemory::with_bios_and_cartridge(
            Some(europe_bios),
            None,
            MemoryControl::from_port_value(BIOS_POWER_ON_CONTROL),
            [0; SYSTEM_RAM_BYTES],
        );

        assert_eq!(europe_memory.read(0x0000), BusRead::Driven(0xC0));
        assert_eq!(europe_memory.read(0x4000), BusRead::Driven(0xC1));
        assert_eq!(europe_memory.read(0x8000), BusRead::Driven(0xC2));
        europe_memory.write(0xFFFE, 9);
        europe_memory.write(0xFFFF, 12);
        assert_eq!(europe_memory.read(0x4000), BusRead::Driven(0xC9));
        assert_eq!(europe_memory.read(0x8000), BusRead::Driven(0xCC));
    }

    #[test]
    fn compatibility_bypass_call_uses_work_ram_stack_without_corrupting_mapper() {
        use sun_bus_core::WaitSource;
        use sun_chronos_coordinator::AdvanceConstraints;
        use sun_sms_machine::WaitSampleInput;
        use sun_sms_memory::BusRead;

        let mut rom = vec![0; 0x1_0000];
        rom[..3].copy_from_slice(&[0xCD, 0x06, 0x00]); // CALL $0006
        rom[6] = 0xC9; // RET
        let media = SmsRuntimeMedia::from_bytes("stack-mapper-isolation.sms", rom).unwrap();
        let mut runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 79).unwrap();

        let report = runtime
            .run_sms_until(
                AdvanceConstraints::new(MachineTime::from_ticks(81)),
                27,
                |_| {
                    Some(WaitSampleInput {
                        source: WaitSource::Fixture,
                        asserted: false,
                    })
                },
            )
            .unwrap();

        assert_eq!(report.tstates_completed, 27);
        assert_eq!(runtime.machine().bridge().cpu().registers().sp, 0xDFF0);
        assert_eq!(runtime.machine().bridge().cpu().registers().pc, 0x0003);
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(0), Some(0));
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(1), Some(1));
        assert_eq!(runtime.machine().memory().cartridge().sega_bank(2), Some(2));
        assert_eq!(
            runtime.machine().memory().read(0xDFEE),
            BusRead::Driven(0x03)
        );
        assert_eq!(
            runtime.machine().memory().read(0xDFEF),
            BusRead::Driven(0x00)
        );
    }

    #[test]
    fn catalogued_builtin_game_bios_composes_runtime_without_external_cartridge() {
        use sun_sms_firmware::{
            BuiltInContent, FirmwareDescriptor, FirmwareImage, FirmwareMarket,
            SmsFirmwareBootEvidence, SmsFirmwareCatalogEntry, SmsFirmwareConsoleVariant,
            SmsFirmwareId, SmsFirmwareKind, SmsFirmwareMapping, SmsFirmwareModel,
        };
        use sun_sms_memory::{BIOS_POWER_ON_CONTROL, BusRead};

        let mut bytes = Vec::with_capacity(8 * 0x4000);
        for bank in 0..8_u8 {
            bytes.extend(std::iter::repeat_n(0xB0 + bank, 0x4000));
        }
        let digest = [
            0x7c, 0xc9, 0x12, 0xc9, 0x0f, 0x9a, 0x71, 0x35, 0xb6, 0xbd, 0xf9, 0x4c, 0x70, 0x24,
            0xe2, 0xf7, 0x10, 0x92, 0xfa, 0xe8, 0xf9, 0x9c, 0x61, 0x14, 0x7d, 0xd4, 0x84, 0xbb,
            0x89, 0x48, 0xf0, 0x44,
        ];
        let descriptor = FirmwareDescriptor::new(
            "synthetic-runtime-internal-game",
            SmsFirmwareModel::MasterSystem,
            FirmwareMarket::Export,
            "synthetic-128k",
            BuiltInContent::AlexKiddInMiracleWorld,
            bytes.len(),
            digest,
            "synthetic bank-marker fixture",
        )
        .unwrap();
        let image = FirmwareImage::from_bytes(bytes, descriptor).unwrap();
        let entry = SmsFirmwareCatalogEntry {
            id: SmsFirmwareId::AlexKiddUsEuBrazil1990,
            name: "Synthetic export internal-game firmware",
            descriptor,
            crc32: None,
            sha1: None,
            md5: None,
            kind: SmsFirmwareKind::BuiltInGameFirmware,
            console: SmsFirmwareConsoleVariant::Sms1AndSms2,
            mapping: SmsFirmwareMapping::InternalRomSlot2,
            boot_evidence: SmsFirmwareBootEvidence::MappingDocumentedBootUnverified,
            evidence: &["synthetic mapping fixture"],
        };

        let runtime = SmsRuntime::from_optional_media_for_profile_with_boot_mode(
            None,
            SMS1_NTSC_JAPAN,
            83,
            SmsRuntimeBootMode::WithCatalogBios { entry, image },
        )
        .unwrap();

        assert_eq!(runtime.current_time(), MachineTime::ZERO);
        assert_eq!(
            runtime.machine().memory().memory_control().port_value(),
            BIOS_POWER_ON_CONTROL
        );
        assert_eq!(runtime.machine().memory().firmware_len(), Some(128 * 1024));
        assert!(runtime.machine().memory().cartridge_opt().is_none());
        assert_eq!(runtime.machine().bridge().cpu().registers().pc, 0);
        assert_eq!(runtime.machine().controller_port_3f(), 0xFF);
        assert_eq!(
            runtime.machine().memory().read(0x0000),
            BusRead::Driven(0xB0)
        );
        assert_eq!(
            runtime.machine().memory().read(0x4000),
            BusRead::Driven(0xB1)
        );
        assert_eq!(
            runtime.machine().memory().read(0x8000),
            BusRead::Driven(0xB2)
        );
    }
    #[test]
    fn default_profile_runtime_retains_authority_for_cpu_reset_without_media() {
        let media = SmsRuntimeMedia::from_bytes("reset-authority.sms", vec![0x00; 0x4000]).unwrap();
        let mut runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
            media,
            SMS1_NTSC_JAPAN,
            91,
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
        )
        .unwrap();

        let receipt = runtime.reset_cpu().unwrap();
        assert_eq!(receipt.owner, 91);
        assert_eq!(receipt.old_generation, 1);
        assert_eq!(receipt.new_generation, 2);
        assert_eq!(receipt.reset_hold_tstates, 3);
        assert_eq!(runtime.machine().context().generation(), 2);
        assert_eq!(runtime.current_time(), MachineTime::ZERO);
    }

    #[test]
    fn unknown_no_intro_fingerprint_does_not_block_sega_standard_runtime() {
        use sun_sms_memory::{BusRead, NoIntroDat};

        // A payload mutation makes this synthetic image absent from the pinned DAT.
        // Content identification is advisory; Sega Standard compatibility is decided
        // by the implemented mapper path, not by a whitelist of known fingerprints.
        let mut bytes = vec![0x00; 0x8000];
        bytes[0x0100] = 0x3C;
        let media = SmsRuntimeMedia::from_bytes("unlisted-homebrew-hack.sms", bytes).unwrap();

        let dat = NoIntroDat::sms_default().unwrap();
        assert!(dat.identify_image(media.image()).unwrap().is_none());

        let runtime = SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 0xA11).unwrap();
        assert_eq!(
            runtime.machine().memory().read(0x0100),
            BusRead::Driven(0x3C)
        );
    }

    #[test]
    fn from_media_for_profile_with_sram_enables_slot_two_banks_and_load_validation() {
        use sun_sms_memory::{BusRead, CartridgeError, CartridgeSramSize};

        let mut rom = vec![0x00; 0x8000];
        // LD A,$08; LD ($FFFC),A; LD A,$5A; LD ($8000),A;
        // LD A,$0C; LD ($FFFC),A; LD A,$A5; LD ($8000),A; JR -2
        let code = [
            0x3E, 0x08, 0x32, 0xFC, 0xFF, // select SRAM bank 0 in slot 2
            0x3E, 0x5A, 0x32, 0x00, 0x80, // write 0x5A to SRAM bank 0 offset 0
            0x3E, 0x0C, 0x32, 0xFC, 0xFF, // select SRAM bank 1 in slot 2
            0x3E, 0xA5, 0x32, 0x00, 0x80, // write 0xA5 to SRAM bank 1 offset 0
            0x18, 0xFE, // JR $
        ];
        rom[..code.len()].copy_from_slice(&code);
        let media = SmsRuntimeMedia::from_bytes("sram-32k.sms", rom).unwrap();

        let mut runtime = SmsRuntime::from_media_for_profile_with_sram(
            media,
            SMS1_NTSC_JAPAN,
            0x5241_4D01,
            CartridgeSramSize::KiB32,
        )
        .unwrap();
        assert_eq!(
            runtime.cartridge_sram_size(),
            Some(CartridgeSramSize::KiB32)
        );
        assert_eq!(runtime.cartridge_sram().map(<[u8]>::len), Some(0x8000));

        // Mismatched save length must be rejected atomically.
        assert_eq!(
            runtime.load_cartridge_sram(&[0xFF; 16]),
            Err(CartridgeError::InvalidSramSize {
                size: 16,
                expected: 0x8000,
            })
        );

        let mut initial_save = vec![0x00; 0x8000];
        initial_save[0x0001] = 0x77;
        runtime.load_cartridge_sram(&initial_save).unwrap();

        let mut scratch = [sun_sms_machine::SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        ); 64];
        let mut captured = Vec::new();
        let outcome = runtime
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap();
        assert!(matches!(
            outcome,
            crate::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
        ));

        let sram = runtime.cartridge_sram().unwrap();
        assert_eq!(sram[0x0000], 0x5A);
        assert_eq!(sram[0x0001], 0x77);
        assert_eq!(sram[0x4000], 0xA5);
        assert_eq!(
            runtime.machine().memory().read(0x8000),
            BusRead::Driven(0xA5)
        );
    }

    #[test]
    fn from_media_for_profile_without_sram_keeps_fffc_sram_bits_fail_closed() {
        let mut rom = vec![0x00; 0x8000];
        let code = [0x3E, 0x08, 0x32, 0xFC, 0xFF]; // LD A,$08; LD ($FFFC),A
        rom[..code.len()].copy_from_slice(&code);
        let media = SmsRuntimeMedia::from_bytes("no-sram.sms", rom).unwrap();

        let mut runtime =
            SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 0x5241_4D02).unwrap();
        assert_eq!(runtime.cartridge_sram_size(), None);
        assert_eq!(runtime.cartridge_sram(), None);

        let mut scratch = [sun_sms_machine::SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        ); 64];
        let mut captured = Vec::new();
        let outcome = runtime
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap();
        assert!(matches!(
            outcome,
            crate::SmsRuntimeSoftwareFrameCaptureOutcome::StoppedBeforeBoundary { .. }
        ));
    }

    #[test]
    fn compatibility_firmware_bypass_starts_in_im1_for_post_bios_games() {
        let media = SmsRuntimeMedia::from_bytes("im1-bypass.sms", vec![0x00; 0x8000]).unwrap();
        let runtime = SmsRuntime::from_media_for_profile_with_boot_mode(
            media,
            SMS1_NTSC_JAPAN,
            0x494D_3101,
            SmsRuntimeBootMode::ExplicitCompatibilityFirmwareBypass,
        )
        .unwrap();
        assert_eq!(
            runtime
                .machine()
                .bridge()
                .cpu()
                .snapshot()
                .architectural_state
                .interrupt_mode,
            Z80InterruptMode::Mode1
        );
    }

    #[test]
    fn all_sms1_sms2_regional_profiles_compose_with_their_own_identity() {
        use sun_sms_machine::{
            SMS1_NTSC_EXPORT, SMS1_PAL_EUROPE, SMS1_PAL_M_BRAZIL, SMS2_NTSC_EXPORT,
            SMS2_PAL_EUROPE, SMS2_PAL_M_BRAZIL,
        };

        let profiles = [
            SMS1_NTSC_JAPAN,
            SMS1_NTSC_EXPORT,
            SMS1_PAL_M_BRAZIL,
            SMS1_PAL_EUROPE,
            SMS2_NTSC_EXPORT,
            SMS2_PAL_M_BRAZIL,
            SMS2_PAL_EUROPE,
        ];
        for (idx, profile) in profiles.into_iter().enumerate() {
            let media =
                SmsRuntimeMedia::from_bytes("profile-smoke.sms", vec![0x00; 0x8000]).unwrap();
            let runtime =
                SmsRuntime::from_media_for_profile(media, profile, 0x5052_0001 + idx as u64)
                    .unwrap();

            assert_eq!(
                runtime.machine().context().profile().id(),
                profile.id(),
                "profile identity mismatch for {}",
                profile.id()
            );
        }

        // Autonomous raster execution remains admitted only for the explicitly
        // authorized SMS1 Japan/NTSC software-compatibility profile. Regional
        // identity preservation must not silently widen that hardware contract.
        let media = SmsRuntimeMedia::from_bytes("profile-smoke.sms", vec![0x18, 0xFE]).unwrap();
        let mut runtime =
            SmsRuntime::from_media_for_profile(media, SMS1_NTSC_JAPAN, 0x5052_FF01).unwrap();
        let mut scratch = [sun_sms_machine::SmsPsgCaptureSample::psg_only(
            MachineTime::ZERO,
            sun_sms_psg::PsgDigitalOutput {
                channel_logic_levels: [false; 4],
                attenuation: [15; 4],
            },
        ); 64];
        let mut captured = Vec::new();
        let outcome = runtime
            .run_software_modeled_frame_with_psg_capture_and_software_wait(
                0,
                &mut scratch,
                &mut captured,
            )
            .unwrap();
        assert!(matches!(
            outcome,
            crate::SmsRuntimeSoftwareFrameCaptureOutcome::FrameComplete { .. }
        ));
    }
}
