use std::fs;
use std::path::Path;

use crate::isa::asm;
use crate::memory::Ram;

const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
const ELFCLASS32: u8 = 1;
const ELFDATA2LSB: u8 = 1;
const EM_RISCV: u16 = 243;
const PT_LOAD: u32 = 1;

#[derive(Clone)]
pub struct LoadedProgram {
    pub ram: Ram,
    pub entry_pc: u32,
    pub initial_sp: u32,
    pub initial_ra: u32,
    pub description: String,
}

fn read_u16_le(bytes: &[u8], off: usize) -> Result<u16, String> {
    let slice = bytes.get(off..off + 2).ok_or("Arquivo ELF truncado (u16)")?;
    Ok(u16::from_le_bytes(slice.try_into().unwrap()))
}

fn read_u32_le(bytes: &[u8], off: usize) -> Result<u32, String> {
    let slice = bytes.get(off..off + 4).ok_or("Arquivo ELF truncado (u32)")?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}

pub fn load_file(path: &Path, bin_base_addr: u32, min_ram_size: usize) -> Result<LoadedProgram, String> {
    let bytes = fs::read(path).map_err(|e| format!("Falha ao ler '{}': {}", path.display(), e))?;
    if bytes.is_empty() {
        return Err("Arquivo vazio".into());
    }

    if bytes.len() >= 4 && bytes[0..4] == ELF_MAGIC {
        load_elf(&bytes, path, min_ram_size)
    } else {
        load_raw_bin(&bytes, path, bin_base_addr, min_ram_size)
    }
}

fn load_raw_bin(bytes: &[u8], path: &Path, base_addr: u32, min_ram_size: usize) -> Result<LoadedProgram, String> {
    let stack_headroom = 4096;
    let needed = bytes.len() + stack_headroom;
    let ram_size = needed.max(min_ram_size).next_multiple_of(16);

    let mut ram = Ram::new_at(base_addr, ram_size);
    ram.load_bytes(base_addr, bytes);
    
    let trampoline = base_addr.wrapping_add((ram_size - 4) as u32);
    let sp = base_addr.wrapping_add((ram_size - 16) as u32);
    ram.write_word(trampoline, asm::ebreak());

    Ok(LoadedProgram {
        ram,
        entry_pc: base_addr,
        initial_sp: sp,
        initial_ra: trampoline,
        description: format!("BIN {} ({}B @ {:#010x})", path.display(), bytes.len(), base_addr),
    })
}

fn load_elf(bytes: &[u8], path: &Path, min_ram_size: usize) -> Result<LoadedProgram, String> {
    if bytes.len() < 52 {
        return Err("Cabeçalho ELF32 incompleto (< 52 bytes)".into());
    }
    if bytes[4] != ELFCLASS32 {
        return Err("Apenas ELF 32-bit (RV32I) é suportado".into());
    }
    if bytes[5] != ELFDATA2LSB {
        return Err("Apenas ELF Little-Endian é suportado".into());
    }
    let e_machine = read_u16_le(bytes, 18)?;
    if e_machine != EM_RISCV {
        return Err(format!("Arquitetura ELF inválida (esperado EM_RISCV=243, encontrado {})", e_machine));
    }

    let entry_pc = read_u32_le(bytes, 24)?;
    let phoff = read_u32_le(bytes, 28)? as usize;
    let phentsize = read_u16_le(bytes, 42)? as usize;
    let phnum = read_u16_le(bytes, 44)? as usize;

    struct Segment {
        vaddr: u32,
        offset: usize,
        filesz: usize,
        memsz: usize,
    }

    let mut segments = Vec::new();
    for i in 0..phnum {
        let off = phoff + i * phentsize;
        if off + 32 > bytes.len() {
            return Err("Program Header fora dos limites do arquivo ELF".into());
        }
        let p_type = read_u32_le(bytes, off)?;
        if p_type != PT_LOAD {
            continue;
        }
        let p_offset = read_u32_le(bytes, off + 4)? as usize;
        let p_vaddr = read_u32_le(bytes, off + 8)?;
        let p_filesz = read_u32_le(bytes, off + 16)? as usize;
        let p_memsz = read_u32_le(bytes, off + 20)? as usize;

        if p_memsz == 0 {
            continue;
        }
        if p_offset + p_filesz > bytes.len() {
            return Err("Segmento PT_LOAD aponta para fora do arquivo ELF".into());
        }
        segments.push(Segment { vaddr: p_vaddr, offset: p_offset, filesz: p_filesz, memsz: p_memsz });
    }

    if segments.is_empty() {
        return Err("Nenhum segmento PT_LOAD encontrado no ELF".into());
    }
    
    let min_vaddr = segments.iter().map(|s| s.vaddr).min().unwrap() & !0xF;
    let max_end = segments
        .iter()
        .map(|s| s.vaddr.wrapping_add(s.memsz as u32))
        .max()
        .unwrap();

    let span = max_end.wrapping_sub(min_vaddr) as usize;
    let stack_headroom = 8192; // 8 KiB de pilha + trampoline
    let ram_size = (span + stack_headroom).max(min_ram_size).next_multiple_of(16);

    let mut ram = Ram::new_at(min_vaddr, ram_size);
    for seg in &segments {
        if seg.filesz > 0 {
            ram.load_bytes(seg.vaddr, &bytes[seg.offset..seg.offset + seg.filesz]);
        }
    }

    let trampoline = min_vaddr.wrapping_add((ram_size - 4) as u32);
    let sp = min_vaddr.wrapping_add((ram_size - 16) as u32);
    ram.write_word(trampoline, asm::ebreak());

    Ok(LoadedProgram {
        ram,
        entry_pc,
        initial_sp: sp,
        initial_ra: trampoline,
        description: format!(
            "ELF32 {} (entry={:#010x}, base={:#010x}, {} segs)",
            path.display(),
            entry_pc,
            min_vaddr,
            segments.len()
        ),
    })
}