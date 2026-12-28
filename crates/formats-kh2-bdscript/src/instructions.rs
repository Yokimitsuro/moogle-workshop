//! The instructions that the game understands.

#[derive(Debug, Clone, Copy)]
pub(crate) enum ArgumentKind {
    SmallSub,
    Immediate16,
    Relative16,
    Immediate32,
    Relative32,
    Float32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Instruction {
    pub(super) opcode: u16,
    pub(super) arguments: &'static [ArgumentKind],
}

const NONE: &[ArgumentKind] = &[];
const SMALL: &[ArgumentKind] = &[ArgumentKind::SmallSub];
const I16: &[ArgumentKind] = &[ArgumentKind::Immediate16];
const I16_I16: &[ArgumentKind] = &[ArgumentKind::Immediate16, ArgumentKind::Immediate16];
const REL16: &[ArgumentKind] = &[ArgumentKind::Relative16];
const SMALL_REL16: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Relative16];
const SMALL_I16: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Immediate16];
const I32: &[ArgumentKind] = &[ArgumentKind::Immediate32];
const SMALL_REL32: &[ArgumentKind] = &[ArgumentKind::SmallSub, ArgumentKind::Relative32];
const F32: &[ArgumentKind] = &[ArgumentKind::Float32];

pub(crate) fn instruction(name: &str) -> Option<Instruction> {
    let (opcode, arguments) = match name {
        "push" | "pushImm" => (0x0000, I32),
        "push.s" | "pushImmf" => (0x0010, F32),
        "push.sp" | "pushFromPSp" => (0x0020, I16),
        "push.wp" | "pushFromPWp" => (0x0060, I16),
        "push.sp.d" | "pushFromPSpVal" => (0x00a0, I16),
        "push.bd" | "pushFromPAi" => (0x00e0, I16),
        "push.d.sp" | "pushFromFSp" => (0x0030, I16),
        "push.d.wp" | "pushFromFWp" => (0x0070, I16),
        "push.d.sp.d" | "pushFromFSpVal" => (0x00b0, I16),
        "push.d.bd" | "pushFromFAi" => (0x00f0, I16),
        "pop.sp" | "popToSp" => (0x0001, I16),
        "pop.wp" | "popToWp" => (0x0041, I16),
        "pop.sp.d" | "popToSpVal" => (0x0081, I16),
        "pop.bd" | "popToAi" => (0x00c1, I16),
        "memcpy.sp" | "memcpyToSp" => (0x0002, I16_I16),
        "memcpy.wp" | "memcpyToWp" => (0x0042, I16_I16),
        "memcpy.sp.d" | "memcpyToSpVal" => (0x0082, I16_I16),
        "memcpy.bd" | "memcpyToSpAi" => (0x00c2, I16_I16),
        "push.d.pop" | "fetchValue" => (0x0003, I16),
        "memcpy" => (0x0004, SMALL),
        "cvt.w.s" | "citf" => (0x0005, NONE),
        "neg" => (0x0085, NONE),
        "not" | "inv" => (0x00c5, NONE),
        "seqz" | "eqz" => (0x0105, NONE),
        "abs" => (0x0145, NONE),
        "sltz" | "msb" => (0x0185, NONE),
        "slez" | "info" => (0x01c5, NONE),
        "snez" | "neqz" => (0x0245, NONE),
        "sgez" | "msbi" => (0x0285, NONE),
        "sgtz" | "ipos" => (0x02c5, NONE),
        "cvt.s.w" | "cfti" => (0x0055, NONE),
        "neg.s" | "negf" => (0x0095, NONE),
        "abs.s" | "absf" => (0x0155, NONE),
        "sltz.s" | "infzf" => (0x0195, NONE),
        "slez.s" | "infoezf" => (0x01d5, NONE),
        "seqz.s" | "eqzf" => (0x0215, NONE),
        "snez.s" | "neqzf" => (0x0255, NONE),
        "sgez.s" | "supoezf" => (0x0295, NONE),
        "sgtz.s" | "supzf" => (0x02d5, NONE),
        "add" => (0x0006, NONE),
        "sub" => (0x0046, NONE),
        "mul" => (0x0086, NONE),
        "div" => (0x00c6, NONE),
        "mod" => (0x0106, NONE),
        "and" => (0x0146, NONE),
        "or" => (0x0186, NONE),
        "xor" => (0x01c6, NONE),
        "sll" => (0x0206, NONE),
        "sra" => (0x0246, NONE),
        "land" | "eqzv" => (0x0286, NONE),
        "lor" | "neqzv" => (0x02c6, NONE),
        "add.s" | "addf" => (0x0016, NONE),
        "sub.s" | "subf" => (0x0056, NONE),
        "mul.s" | "mulf" => (0x0096, NONE),
        "div.s" | "divf" => (0x00d6, NONE),
        "mod.s" | "modf" => (0x0116, NONE),
        "b" | "jmp" => (0x0007, REL16),
        "beqz" | "jz" => (0x0047, REL16),
        "bnez" | "jnz" => (0x0087, REL16),
        "jal" | "gosub" => (0x0008, SMALL_REL16),
        "halt" => (0x0009, NONE),
        "exit" => (0x0049, NONE),
        "ret" => (0x0089, NONE),
        "drop" => (0x00c9, NONE),
        "dup" => (0x0149, NONE),
        "sin" => (0x0189, NONE),
        "cos" => (0x01c9, NONE),
        "degr" => (0x0209, NONE),
        "radd" => (0x0249, NONE),
        "syscall" => (0x000a, SMALL_I16),
        "jal32" | "gosub32" => (0x000b, SMALL_REL32),
        _ => return None,
    };
    Some(Instruction { opcode, arguments })
}

pub(crate) fn instruction_words(instruction: Instruction) -> usize {
    1 + instruction
        .arguments
        .iter()
        .map(|argument| match argument {
            ArgumentKind::SmallSub => 0,
            ArgumentKind::Immediate16 | ArgumentKind::Relative16 => 1,
            ArgumentKind::Immediate32 | ArgumentKind::Relative32 | ArgumentKind::Float32 => 2,
        })
        .sum::<usize>()
}
