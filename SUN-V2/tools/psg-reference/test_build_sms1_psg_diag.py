import importlib.util
from pathlib import Path
import unittest

MODULE_PATH = Path(__file__).with_name("build_sms1_psg_diag.py")
SPEC = importlib.util.spec_from_file_location("build_sms1_psg_diag", MODULE_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("could not load ROM builder module")
BUILDER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BUILDER)


def execute_rom_subset(rom, max_steps=10_000_000):
    """Execute the emitted ROM's used Z80 subset and return observed OUT writes."""
    memory = bytearray(0x10000)
    memory[:len(rom)] = rom
    pc = 0
    sp = 0
    a = b = c = d = e = 0
    zero = False
    tstates = None
    writes = []
    steps = 0

    def read16(address):
        return memory[address] | (memory[(address + 1) & 0xFFFF] << 8)

    def push(value):
        nonlocal sp
        sp = (sp - 1) & 0xFFFF
        memory[sp] = (value >> 8) & 0xFF
        sp = (sp - 1) & 0xFFFF
        memory[sp] = value & 0xFF

    def pop():
        nonlocal sp
        low = memory[sp]
        sp = (sp + 1) & 0xFFFF
        high = memory[sp]
        sp = (sp + 1) & 0xFFFF
        return low | (high << 8)

    while steps < max_steps:
        if pc == BUILDER.TEST_ENTRY and tstates is None:
            tstates = 0
        opcode_pc = pc
        opcode = memory[pc]
        pc = (pc + 1) & 0xFFFF
        steps += 1

        if opcode == 0x00:  # NOP
            if tstates is not None:
                tstates += 4
        elif opcode == 0xF3:  # DI
            if tstates is not None:
                tstates += 4
        elif opcode == 0xC3:  # JP nn
            pc = read16(pc)
            if tstates is not None:
                tstates += 10
        elif opcode == 0x31:  # LD SP,nn
            sp = read16(pc)
            pc = (pc + 2) & 0xFFFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x01:  # LD BC,nn
            value = read16(pc)
            pc = (pc + 2) & 0xFFFF
            b, c = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x11:  # LD DE,nn
            value = read16(pc)
            pc = (pc + 2) & 0xFFFF
            d, e = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 10
        elif opcode == 0x3E:  # LD A,n
            a = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if tstates is not None:
                tstates += 7
        elif opcode == 0xED:  # ED-prefixed I/O
            sub = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if sub != 0x79:
                raise AssertionError(f"unsupported ED opcode {sub:02X} at {opcode_pc:04X}")
            writes.append({
                "port16": (b << 8) | c,
                "data": a,
                "rom_offset": opcode_pc,
                "out_instruction_start_tstate": tstates,
                "out_instruction_end_tstate": None if tstates is None else tstates + 12,
            })
            if tstates is not None:
                tstates += 12
        elif opcode == 0xCD:  # CALL nn
            target = read16(pc)
            pc = (pc + 2) & 0xFFFF
            push(pc)
            pc = target
            if tstates is not None:
                tstates += 17
        elif opcode == 0x1B:  # DEC DE (flags unchanged)
            value = (((d << 8) | e) - 1) & 0xFFFF
            d, e = (value >> 8) & 0xFF, value & 0xFF
            if tstates is not None:
                tstates += 6
        elif opcode == 0x7A:  # LD A,D (flags unchanged)
            a = d
            if tstates is not None:
                tstates += 4
        elif opcode == 0xB3:  # OR E
            a = (a | e) & 0xFF
            zero = a == 0
            if tstates is not None:
                tstates += 4
        elif opcode == 0x20:  # JR NZ,e
            displacement = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if not zero:
                if displacement & 0x80:
                    displacement -= 0x100
                pc = (pc + displacement) & 0xFFFF
                if tstates is not None:
                    tstates += 12
            elif tstates is not None:
                tstates += 7
        elif opcode == 0xC9:  # RET
            pc = pop()
            if tstates is not None:
                tstates += 10
        elif opcode == 0x76:  # HALT
            break
        elif opcode == 0x18:  # JR e
            displacement = memory[pc]
            pc = (pc + 1) & 0xFFFF
            if displacement & 0x80:
                displacement -= 0x100
            pc = (pc + displacement) & 0xFFFF
            if tstates is not None:
                tstates += 12
        else:
            raise AssertionError(f"unsupported opcode {opcode:02X} at {opcode_pc:04X}")
    else:
        raise AssertionError(f"ROM execution exceeded {max_steps} instructions")
    return writes


