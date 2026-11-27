use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    // R-Type
    Add, Sub, Sll, Slt, Sltu, Xor, Srl, Sra, Or, And,
    // I-Type ALU
    Addi, Slti, Sltiu, Xori, Ori, Andi, Slli, Srli, Srai,
    // U-Type
    Lui, Auipc,
    // Loads & Stores
    Lb, Lh, Lw, Lbu, Lhu,
    Sb, Sh, Sw,
    // Branches & Jumps
    Beq, Bne, Blt, Bge, Bltu, Bgeu,
    Jal, Jalr,
    // Sistema / Controle
    Nop, Ecall, Ebreak,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedInst {
    pub op: Op,
    pub rd: u8,
    pub rs1: u8,
    pub rs2: u8,
    pub imm: i32,
}

impl DecodedInst {
    pub fn nop() -> Self {
        Self { op: Op::Nop, rd: 0, rs1: 0, rs2: 0, imm: 0 }
    }

    pub fn uses_rs1(&self) -> bool {
        !matches!(self.op, Op::Lui | Op::Auipc | Op::Jal | Op::Nop | Op::Ecall | Op::Ebreak)
    }

    pub fn uses_rs2(&self) -> bool {
        matches!(
            self.op,
            Op::Add | Op::Sub | Op::Sll | Op::Slt | Op::Sltu | Op::Xor | Op::Srl | Op::Sra | Op::Or | Op::And
                | Op::Sb | Op::Sh | Op::Sw
                | Op::Beq | Op::Bne | Op::Blt | Op::Bge | Op::Bltu | Op::Bgeu
        )
    }

    pub fn is_load(&self) -> bool {
        matches!(self.op, Op::Lb | Op::Lh | Op::Lw | Op::Lbu | Op::Lhu)
    }

    pub fn is_control(&self) -> bool {
        matches!(
            self.op,
            Op::Beq | Op::Bne | Op::Blt | Op::Bge | Op::Bltu | Op::Bgeu | Op::Jal | Op::Jalr
        )
    }
}

impl fmt::Display for DecodedInst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.op {
            Op::Add => write!(f, "ADD x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Sub => write!(f, "SUB x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Sll => write!(f, "SLL x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Slt => write!(f, "SLT x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Sltu => write!(f, "SLTU x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Xor => write!(f, "XOR x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Srl => write!(f, "SRL x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Sra => write!(f, "SRA x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Or => write!(f, "OR x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::And => write!(f, "AND x{},x{},x{}", self.rd, self.rs1, self.rs2),
            Op::Addi => write!(f, "ADDI x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Slti => write!(f, "SLTI x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Sltiu => write!(f, "SLTIU x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Xori => write!(f, "XORI x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Ori => write!(f, "ORI x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Andi => write!(f, "ANDI x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Slli => write!(f, "SLLI x{},x{},{}", self.rd, self.rs1, self.imm & 0x1F),
            Op::Srli => write!(f, "SRLI x{},x{},{}", self.rd, self.rs1, self.imm & 0x1F),
            Op::Srai => write!(f, "SRAI x{},x{},{}", self.rd, self.rs1, self.imm & 0x1F),
            Op::Lui => write!(f, "LUI x{},{:#x}", self.rd, (self.imm as u32) >> 12),
            Op::Auipc => write!(f, "AUIPC x{},{:#x}", self.rd, (self.imm as u32) >> 12),
            Op::Lb => write!(f, "LB x{},{} (x{})", self.rd, self.imm, self.rs1),
            Op::Lh => write!(f, "LH x{},{} (x{})", self.rd, self.imm, self.rs1),
            Op::Lw => write!(f, "LW x{},{} (x{})", self.rd, self.imm, self.rs1),
            Op::Lbu => write!(f, "LBU x{},{} (x{})", self.rd, self.imm, self.rs1),
            Op::Lhu => write!(f, "LHU x{},{} (x{})", self.rd, self.imm, self.rs1),
            Op::Sb => write!(f, "SB x{},{} (x{})", self.rs2, self.imm, self.rs1),
            Op::Sh => write!(f, "SH x{},{} (x{})", self.rs2, self.imm, self.rs1),
            Op::Sw => write!(f, "SW x{},{} (x{})", self.rs2, self.imm, self.rs1),
            Op::Beq => write!(f, "BEQ x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Bne => write!(f, "BNE x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Blt => write!(f, "BLT x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Bge => write!(f, "BGE x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Bltu => write!(f, "BLTU x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Bgeu => write!(f, "BGEU x{},x{},{}", self.rs1, self.rs2, self.imm),
            Op::Jal => write!(f, "JAL x{},{}", self.rd, self.imm),
            Op::Jalr => write!(f, "JALR x{},x{},{}", self.rd, self.rs1, self.imm),
            Op::Nop => write!(f, "NOP"),
            Op::Ecall => write!(f, "ECALL"),
            Op::Ebreak => write!(f, "EBREAK"),
        }
    }
}

pub fn decode(raw: u32) -> DecodedInst {
    if raw == 0 || raw == 0x0000_0013 {
        return DecodedInst::nop();
    }

    let opcode = raw & 0x7F;
    let rd = ((raw >> 7) & 0x1F) as u8;
    let funct3 = (raw >> 12) & 0x7;
    let rs1 = ((raw >> 15) & 0x1F) as u8;
    let rs2 = ((raw >> 20) & 0x1F) as u8;
    let funct7 = (raw >> 25) & 0x7F;

    match opcode {
        0b011_0111 => DecodedInst { op: Op::Lui, rd, rs1: 0, rs2: 0, imm: (raw & 0xFFFF_F000) as i32 },
        0b001_0111 => DecodedInst { op: Op::Auipc, rd, rs1: 0, rs2: 0, imm: (raw & 0xFFFF_F000) as i32 },
        0b110_1111 => {
            let b20 = (raw >> 31) & 0x1;
            let b10_1 = (raw >> 21) & 0x3FF;
            let b11 = (raw >> 20) & 0x1;
            let b19_12 = (raw >> 12) & 0xFF;
            let imm_raw = (b20 << 20) | (b19_12 << 12) | (b11 << 11) | (b10_1 << 1);
            let imm = ((imm_raw as i32) << 11) >> 11;
            DecodedInst { op: Op::Jal, rd, rs1: 0, rs2: 0, imm }
        }
        0b110_0111 => {
            let imm = (raw as i32) >> 20;
            let op = if funct3 == 0 { Op::Jalr } else { Op::Nop };
            DecodedInst { op, rd, rs1, rs2: 0, imm }
        }
        0b110_0011 => {
            let b12 = (raw >> 31) & 0x1;
            let b11 = (raw >> 7) & 0x1;
            let b10_5 = (raw >> 25) & 0x3F;
            let b4_1 = (raw >> 8) & 0xF;
            let imm_raw = (b12 << 12) | (b11 << 11) | (b10_5 << 5) | (b4_1 << 1);
            let imm = ((imm_raw as i32) << 19) >> 19;
            let op = match funct3 {
                0b000 => Op::Beq,
                0b001 => Op::Bne,
                0b100 => Op::Blt,
                0b101 => Op::Bge,
                0b110 => Op::Bltu,
                0b111 => Op::Bgeu,
                _ => Op::Nop,
            };
            DecodedInst { op, rd: 0, rs1, rs2, imm }
        }
        0b000_0011 => {
            let imm = (raw as i32) >> 20;
            let op = match funct3 {
                0b000 => Op::Lb,
                0b001 => Op::Lh,
                0b010 => Op::Lw,
                0b100 => Op::Lbu,
                0b101 => Op::Lhu,
                _ => Op::Nop,
            };
            DecodedInst { op, rd, rs1, rs2: 0, imm }
        }
        0b010_0011 => {
            let imm_raw = (((raw >> 25) & 0x7F) << 5) | ((raw >> 7) & 0x1F);
            let imm = ((imm_raw as i32) << 20) >> 20;
            let op = match funct3 {
                0b000 => Op::Sb,
                0b001 => Op::Sh,
                0b010 => Op::Sw,
                _ => Op::Nop,
            };
            DecodedInst { op, rd: 0, rs1, rs2, imm }
        }
        0b001_0011 => {
            let imm = (raw as i32) >> 20;
            let op = match funct3 {
                0b000 => Op::Addi,
                0b010 => Op::Slti,
                0b011 => Op::Sltiu,
                0b100 => Op::Xori,
                0b110 => Op::Ori,
                0b111 => Op::Andi,
                0b001 if funct7 == 0b000_0000 => Op::Slli,
                0b101 if funct7 == 0b000_0000 => Op::Srli,
                0b101 if funct7 == 0b010_0000 => Op::Srai,
                _ => Op::Nop,
            };
            DecodedInst { op, rd, rs1, rs2: 0, imm }
        }
        0b011_0011 => {
            let op = match (funct3, funct7) {
                (0b000, 0b000_0000) => Op::Add,
                (0b000, 0b010_0000) => Op::Sub,
                (0b001, 0b000_0000) => Op::Sll,
                (0b010, 0b000_0000) => Op::Slt,
                (0b011, 0b000_0000) => Op::Sltu,
                (0b100, 0b000_0000) => Op::Xor,
                (0b101, 0b000_0000) => Op::Srl,
                (0b101, 0b010_0000) => Op::Sra,
                (0b110, 0b000_0000) => Op::Or,
                (0b111, 0b000_0000) => Op::And,
                _ => Op::Nop,
            };
            DecodedInst { op, rd, rs1, rs2, imm: 0 }
        }
        0b000_1111 => DecodedInst::nop(), // FENCE
        0b111_0011 => match raw {
            0x0000_0073 => DecodedInst { op: Op::Ecall, rd: 0, rs1: 0, rs2: 0, imm: 0 },
            0x0010_0073 => DecodedInst { op: Op::Ebreak, rd: 0, rs1: 0, rs2: 0, imm: 0 },
            _ => DecodedInst::nop(),
        },
        _ => DecodedInst::nop(),
    }
}

#[allow(dead_code)]
pub mod asm {
    pub fn add(rd: u8, rs1: u8, rs2: u8) -> u32 {
        ((rs2 as u32 & 0x1F) << 20) | ((rs1 as u32 & 0x1F) << 15) | ((rd as u32 & 0x1F) << 7) | 0b011_0011
    }

    pub fn sub(rd: u8, rs1: u8, rs2: u8) -> u32 {
        (0b010_0000 << 25) | add(rd, rs1, rs2)
    }

    pub fn addi(rd: u8, rs1: u8, imm: i32) -> u32 {
        (((imm as u32) & 0xFFF) << 20) | ((rs1 as u32 & 0x1F) << 15) | ((rd as u32 & 0x1F) << 7) | 0b001_0011
    }

    pub fn lw(rd: u8, rs1: u8, imm: i32) -> u32 {
        (((imm as u32) & 0xFFF) << 20)
            | ((rs1 as u32 & 0x1F) << 15)
            | (0b010 << 12)
            | ((rd as u32 & 0x1F) << 7)
            | 0b000_0011
    }

    pub fn sw(rs2: u8, rs1: u8, imm: i32) -> u32 {
        let u = imm as u32;
        (((u >> 5) & 0x7F) << 25)
            | ((rs2 as u32 & 0x1F) << 20)
            | ((rs1 as u32 & 0x1F) << 15)
            | (0b010 << 12)
            | ((u & 0x1F) << 7)
            | 0b010_0011
    }

    fn branch(funct3: u32, rs1: u8, rs2: u8, offset: i32) -> u32 {
        let u = offset as u32;
        let b12 = (u >> 12) & 0x1;
        let b11 = (u >> 11) & 0x1;
        let b10_5 = (u >> 5) & 0x3F;
        let b4_1 = (u >> 1) & 0xF;
        (b12 << 31)
            | (b10_5 << 25)
            | ((rs2 as u32 & 0x1F) << 20)
            | ((rs1 as u32 & 0x1F) << 15)
            | ((funct3 & 0x7) << 12)
            | (b4_1 << 8)
            | (b11 << 7)
            | 0b110_0011
    }

    pub fn beq(rs1: u8, rs2: u8, offset: i32) -> u32 { branch(0b000, rs1, rs2, offset) }
    pub fn bne(rs1: u8, rs2: u8, offset: i32) -> u32 { branch(0b001, rs1, rs2, offset) }
    pub fn blt(rs1: u8, rs2: u8, offset: i32) -> u32 { branch(0b100, rs1, rs2, offset) }

    pub fn jal(rd: u8, offset: i32) -> u32 {
        let u = offset as u32;
        let b20 = (u >> 20) & 0x1;
        let b10_1 = (u >> 1) & 0x3FF;
        let b11 = (u >> 11) & 0x1;
        let b19_12 = (u >> 12) & 0xFF;
        (b20 << 31) | (b10_1 << 21) | (b11 << 20) | (b19_12 << 12) | ((rd as u32 & 0x1F) << 7) | 0b110_1111
    }

    pub fn nop() -> u32 { 0x0000_0013 }
    pub fn ebreak() -> u32 { 0x0010_0073 }
}