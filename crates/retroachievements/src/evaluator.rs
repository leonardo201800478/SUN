#![forbid(unsafe_code)]

//! Pure-Rust RetroAchievements `MemAddr` condition evaluator for SMS 8 KiB RAM.
//!
//! Zero heap allocations during per-frame evaluation (`evaluate_frame`).

use crate::api::RaAchievementDef;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OperandKind {
    Const(u32),
    Mem { size: MemSize, addr: u32 },
    Delta { size: MemSize, addr: u32 },
    Prior { size: MemSize, addr: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemSize {
    Bit0,
    Bit1,
    Bit2,
    Bit3,
    Bit4,
    Bit5,
    Bit6,
    Bit7,
    Lower4,
    Upper4,
    U8,
    U16Le,
    U24Le,
    U32Le,
    Bcd8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CondFlag {
    Standard,
    ResetIf,
    PauseIf,
    AndNext,
    OrNext,
}

#[derive(Debug, Clone)]
struct Condition {
    flag: CondFlag,
    lhs: OperandKind,
    op: CmpOp,
    rhs: OperandKind,
    required_hits: u32,
    current_hits: u32,
    lhs_prev: u32,
    lhs_prior: u32,
    rhs_prev: u32,
    rhs_prior: u32,
}

#[derive(Debug, Clone)]
struct ConditionGroup {
    conditions: Vec<Condition>,
}

#[derive(Debug, Clone)]
struct RuntimeAchievement {
    id: u32,
    title: String,
    description: String,
    points: u32,
    unlocked: bool,
    core: ConditionGroup,
    alts: Vec<ConditionGroup>,
}

/// Newly triggered achievement notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaTriggeredAchievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
}

/// Runtime evaluator holding compiled achievements for the currently loaded SMS game.
#[derive(Debug, Default)]
pub struct RaRuntimeEvaluator {
    achievements: Vec<RuntimeAchievement>,
    initialized: bool,
}

impl RaRuntimeEvaluator {
    pub fn load(defs: &[RaAchievementDef], hardcore: bool) -> Self {
        let mut achievements = Vec::with_capacity(defs.len());
        for def in defs {
            let unlocked = if hardcore {
                def.unlocked_hardcore
            } else {
                def.unlocked_softcore
            };
            if let Some((core, alts)) = parse_mem_addr(&def.mem_addr) {
                achievements.push(RuntimeAchievement {
                    id: def.id,
                    title: def.title.clone(),
                    description: def.description.clone(),
                    points: def.points,
                    unlocked,
                    core,
                    alts,
                });
            }
        }
        Self {
            achievements,
            initialized: false,
        }
    }

    pub fn clear(&mut self) {
        self.achievements.clear();
        self.initialized = false;
    }

    pub fn active_count(&self) -> usize {
        self.achievements.iter().filter(|a| !a.unlocked).count()
    }

    /// Evaluate all locked achievements against the current 8 KiB SMS System RAM.
    /// The first frame seeds delta/prior values without firing false triggers.
    pub fn evaluate_frame(&mut self, ram: &[u8; 8192], out: &mut Vec<RaTriggeredAchievement>) {
        out.clear();
        if self.achievements.is_empty() {
            return;
        }
        let seed_only = !self.initialized;
        self.initialized = true;

        for ach in &mut self.achievements {
            if ach.unlocked {
                continue;
            }
            let triggered = evaluate_achievement(ach, ram, seed_only);
            if triggered && !seed_only {
                ach.unlocked = true;
                out.push(RaTriggeredAchievement {
                    id: ach.id,
                    title: ach.title.clone(),
                    description: ach.description.clone(),
                    points: ach.points,
                });
            }
        }
    }
}

fn evaluate_achievement(ach: &mut RuntimeAchievement, ram: &[u8; 8192], seed_only: bool) -> bool {
    let (core_ok, core_reset, core_paused) = evaluate_group(&mut ach.core, ram, seed_only);
    let mut any_reset = core_reset;
    let mut alts_ok = ach.alts.is_empty();

    for alt in &mut ach.alts {
        let (ok, reset, paused) = evaluate_group(alt, ram, seed_only);
        if reset {
            any_reset = true;
        }
        if ok && !paused {
            alts_ok = true;
        }
    }

    if any_reset {
        reset_group(&mut ach.core);
        for alt in &mut ach.alts {
            reset_group(alt);
        }
        return false;
    }

    !core_paused && core_ok && alts_ok
}

fn reset_group(group: &mut ConditionGroup) {
    for cond in &mut group.conditions {
        cond.current_hits = 0;
    }
}

fn evaluate_group(
    group: &mut ConditionGroup,
    ram: &[u8; 8192],
    seed_only: bool,
) -> (bool, bool, bool) {
    // First pass: check PauseIf.
    let mut paused = false;
    for cond in &mut group.conditions {
        if cond.flag == CondFlag::PauseIf {
            let matched = eval_single_cond(cond, ram, seed_only);
            if !seed_only && matched {
                paused = true;
            }
        }
    }
    if paused {
        return (false, false, true);
    }

    let mut all_standard_true = true;
    let mut reset_triggered = false;
    let mut chain_result: Option<bool> = None;

    for cond in &mut group.conditions {
        if cond.flag == CondFlag::PauseIf {
            continue;
        }
        let raw_match = eval_single_cond(cond, ram, seed_only);
        if seed_only {
            continue;
        }

        let effective = match chain_result.take() {
            Some(prev) => prev && raw_match,
            None => raw_match,
        };

        match cond.flag {
            CondFlag::AndNext => {
                chain_result = Some(effective);
            }
            CondFlag::OrNext => {
                chain_result = Some(effective || raw_match);
            }
            CondFlag::ResetIf => {
                if effective {
                    if cond.required_hits > 0 {
                        cond.current_hits = cond.current_hits.saturating_add(1);
                        if cond.current_hits >= cond.required_hits {
                            reset_triggered = true;
                        }
                    } else {
                        reset_triggered = true;
                    }
                }
            }
            CondFlag::Standard => {
                if cond.required_hits > 0 {
                    if effective && cond.current_hits < cond.required_hits {
                        cond.current_hits += 1;
                    }
                    if cond.current_hits < cond.required_hits {
                        all_standard_true = false;
                    }
                } else if !effective {
                    all_standard_true = false;
                }
            }
            CondFlag::PauseIf => {}
        }
    }

    (all_standard_true && !seed_only, reset_triggered, false)
}

#[inline]
fn eval_single_cond(cond: &mut Condition, ram: &[u8; 8192], seed_only: bool) -> bool {
    let lhs_cur = read_operand_current(cond.lhs, ram);
    let rhs_cur = read_operand_current(cond.rhs, ram);

    let lhs_val = match cond.lhs {
        OperandKind::Delta { .. } => cond.lhs_prev,
        OperandKind::Prior { .. } => cond.lhs_prior,
        _ => lhs_cur,
    };
    let rhs_val = match cond.rhs {
        OperandKind::Delta { .. } => cond.rhs_prev,
        OperandKind::Prior { .. } => cond.rhs_prior,
        _ => rhs_cur,
    };

    if seed_only {
        cond.lhs_prev = lhs_cur;
        cond.lhs_prior = lhs_cur;
        cond.rhs_prev = rhs_cur;
        cond.rhs_prior = rhs_cur;
        return false;
    }

    if lhs_cur != cond.lhs_prev {
        cond.lhs_prior = cond.lhs_prev;
    }
    if rhs_cur != cond.rhs_prev {
        cond.rhs_prior = cond.rhs_prev;
    }
    cond.lhs_prev = lhs_cur;
    cond.rhs_prev = rhs_cur;

    match cond.op {
        CmpOp::Eq => lhs_val == rhs_val,
        CmpOp::Ne => lhs_val != rhs_val,
        CmpOp::Lt => lhs_val < rhs_val,
        CmpOp::Le => lhs_val <= rhs_val,
        CmpOp::Gt => lhs_val > rhs_val,
        CmpOp::Ge => lhs_val >= rhs_val,
    }
}

#[inline]
fn read_operand_current(op: OperandKind, ram: &[u8; 8192]) -> u32 {
    match op {
        OperandKind::Const(v) => v,
        OperandKind::Mem { size, addr }
        | OperandKind::Delta { size, addr }
        | OperandKind::Prior { size, addr } => read_sms_ram(ram, size, addr),
    }
}

#[inline]
fn read_sms_ram(ram: &[u8; 8192], size: MemSize, addr: u32) -> u32 {
    // RetroAchievements maps SMS 8 KiB System RAM at 0x0000..=0x1FFF (and mirrors 0xC000..=0xDFFF).
    let idx = (addr as usize) & 0x1FFF;
    let b0 = ram[idx];
    match size {
        MemSize::Bit0 => u32::from(b0 & 0x01),
        MemSize::Bit1 => u32::from((b0 >> 1) & 0x01),
        MemSize::Bit2 => u32::from((b0 >> 2) & 0x01),
        MemSize::Bit3 => u32::from((b0 >> 3) & 0x01),
        MemSize::Bit4 => u32::from((b0 >> 4) & 0x01),
        MemSize::Bit5 => u32::from((b0 >> 5) & 0x01),
        MemSize::Bit6 => u32::from((b0 >> 6) & 0x01),
        MemSize::Bit7 => u32::from((b0 >> 7) & 0x01),
        MemSize::Lower4 => u32::from(b0 & 0x0F),
        MemSize::Upper4 => u32::from((b0 >> 4) & 0x0F),
        MemSize::U8 => u32::from(b0),
        MemSize::Bcd8 => u32::from((b0 >> 4) * 10 + (b0 & 0x0F)),
        MemSize::U16Le => {
            let b1 = ram[(idx + 1) & 0x1FFF];
            u32::from(u16::from_le_bytes([b0, b1]))
        }
        MemSize::U24Le => {
            let b1 = ram[(idx + 1) & 0x1FFF];
            let b2 = ram[(idx + 2) & 0x1FFF];
            u32::from(b0) | (u32::from(b1) << 8) | (u32::from(b2) << 16)
        }
        MemSize::U32Le => {
            let b1 = ram[(idx + 1) & 0x1FFF];
            let b2 = ram[(idx + 2) & 0x1FFF];
            let b3 = ram[(idx + 3) & 0x1FFF];
            u32::from_le_bytes([b0, b1, b2, b3])
        }
    }
}

fn parse_mem_addr(expr: &str) -> Option<(ConditionGroup, Vec<ConditionGroup>)> {
    let expr = expr.trim();
    if expr.is_empty() {
        return None;
    }
    let mut parts = expr.split('S');
    let core = parse_group(parts.next()?)?;
    let mut alts = Vec::new();
    for alt_str in parts {
        if !alt_str.trim().is_empty() {
            alts.push(parse_group(alt_str)?);
        }
    }
    Some((core, alts))
}

fn parse_group(group_str: &str) -> Option<ConditionGroup> {
    let mut conditions = Vec::new();
    for item in group_str.split('_') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        conditions.push(parse_condition(item)?);
    }
    if conditions.is_empty() {
        return None;
    }
    Some(ConditionGroup { conditions })
}

fn parse_condition(mut s: &str) -> Option<Condition> {
    let flag = if let Some(rest) = s.strip_prefix("R:") {
        s = rest;
        CondFlag::ResetIf
    } else if let Some(rest) = s.strip_prefix("P:") {
        s = rest;
        CondFlag::PauseIf
    } else if let Some(rest) = s.strip_prefix("N:") {
        s = rest;
        CondFlag::AndNext
    } else if let Some(rest) = s.strip_prefix("O:") {
        s = rest;
        CondFlag::OrNext
    } else if s.contains(':') {
        // Unsupported advanced prefix (e.g. AddAddress/AddSource/Measured) — skip gracefully.
        return None;
    } else {
        CondFlag::Standard
    };

    // Optional trailing hit count: "(N)" or ".N."
    let mut required_hits = 0u32;
    if let Some(open) = s.rfind('(')
        && s.ends_with(')')
    {
        required_hits = s[open + 1..s.len() - 1].parse::<u32>().ok()?;
        s = &s[..open];
    } else if let Some(dot_end) = s.strip_suffix('.')
        && let Some(dot_start) = dot_end.rfind('.')
    {
        required_hits = dot_end[dot_start + 1..].parse::<u32>().ok()?;
        s = &dot_end[..dot_start];
    }

    let (lhs_str, op, rhs_str) = split_operator(s)?;
    let lhs = parse_operand(lhs_str)?;
    let rhs = parse_operand(rhs_str)?;

    Some(Condition {
        flag,
        lhs,
        op,
        rhs,
        required_hits,
        current_hits: 0,
        lhs_prev: 0,
        lhs_prior: 0,
        rhs_prev: 0,
        rhs_prior: 0,
    })
}

fn split_operator(s: &str) -> Option<(&str, CmpOp, &str)> {
    for (tok, op) in [
        ("!=", CmpOp::Ne),
        ("<=", CmpOp::Le),
        (">=", CmpOp::Ge),
        ("=", CmpOp::Eq),
        ("<", CmpOp::Lt),
        (">", CmpOp::Gt),
    ] {
        if let Some(idx) = s.find(tok) {
            return Some((&s[..idx], op, &s[idx + tok.len()..]));
        }
    }
    None
}

fn parse_operand(mut s: &str) -> Option<OperandKind> {
    s = s.trim();
    if let Some(rest) = s.strip_prefix('d') {
        let (size, addr) = parse_mem_ref(rest)?;
        return Some(OperandKind::Delta { size, addr });
    }
    if let Some(rest) = s.strip_prefix('p') {
        let (size, addr) = parse_mem_ref(rest)?;
        return Some(OperandKind::Prior { size, addr });
    }
    if s.starts_with("0x") || s.starts_with("0X") {
        let (size, addr) = parse_mem_ref(s)?;
        return Some(OperandKind::Mem { size, addr });
    }
    if let Some(hex) = s.strip_prefix('h') {
        let val = u32::from_str_radix(hex, 16).ok()?;
        return Some(OperandKind::Const(val));
    }
    let val = s.parse::<u32>().ok()?;
    Some(OperandKind::Const(val))
}

fn parse_mem_ref(s: &str) -> Option<(MemSize, u32)> {
    let rest = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    let first = rest.chars().next()?;
    let (size, hex) = match first {
        'M' => (MemSize::Bit0, &rest[1..]),
        'N' => (MemSize::Bit1, &rest[1..]),
        'O' => (MemSize::Bit2, &rest[1..]),
        'P' => (MemSize::Bit3, &rest[1..]),
        'Q' => (MemSize::Bit4, &rest[1..]),
        'R' => (MemSize::Bit5, &rest[1..]),
        'S' => (MemSize::Bit6, &rest[1..]),
        'T' => (MemSize::Bit7, &rest[1..]),
        'L' => (MemSize::Lower4, &rest[1..]),
        'U' => (MemSize::Upper4, &rest[1..]),
        'H' => (MemSize::U8, &rest[1..]),
        ' ' => (MemSize::U16Le, &rest[1..]),
        'W' => (MemSize::U24Le, &rest[1..]),
        'X' => (MemSize::U32Le, &rest[1..]),
        'B' => (MemSize::Bcd8, &rest[1..]),
        c if c.is_ascii_hexdigit() => (MemSize::U16Le, rest),
        _ => return None,
    };
    let addr = u32::from_str_radix(hex, 16).ok()?;
    Some((size, addr))
}
