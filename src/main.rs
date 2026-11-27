mod cache;
mod cpu;
mod isa;
mod loader;
mod memory;
mod pipeline;
mod predictor;
mod tui;

use std::path::PathBuf;
use std::process;

use cache::Cache;
use cpu::CarcinusCpu;
use isa::asm;
use loader::{load_file, LoadedProgram};
use memory::Ram;
use predictor::BranchPredictor;

fn build_demo_program() -> LoadedProgram {
    let mut ram = Ram::new(4096);
    let array_addr: u32 = 0x0100;
    ram.load_words(array_addr, &[10, 20, 30, 40, 50, 60]);

    let program = [
        asm::addi(1, 0, array_addr as i32),
        asm::addi(2, 0, 6),
        asm::addi(3, 0, 0),
        asm::lw(4, 1, 0),
        asm::add(3, 3, 4),
        asm::addi(1, 1, 4),
        asm::addi(2, 2, -1),
        asm::bne(2, 0, -16),
        asm::sw(3, 1, 0),
        asm::ebreak(),
    ];
    ram.load_words(0x0000, &program);

    LoadedProgram {
        ram,
        entry_pc: 0,
        initial_sp: 0x0FF0,
        initial_ra: 0x0024,
        description: "Demo RV32I".into(),
    }
}

fn instantiate_cpu(prog: &LoadedProgram) -> CarcinusCpu {
    let icache = Cache::new(8, 2, 16, 3);
    let dcache = Cache::new(8, 2, 16, 3);
    let predictor = BranchPredictor::new(64);
    CarcinusCpu::with_entry(
        prog.ram.clone(),
        icache,
        dcache,
        predictor,
        prog.entry_pc,
        prog.initial_sp,
        prog.initial_ra,
    )
}

fn parse_u32_auto(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).map_err(|_| format!("Hex inválido: {}", s))
    } else {
        s.parse::<u32>().map_err(|_| format!("Número inválido: {}", s))
    }
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut file_path: Option<PathBuf> = None;
    let mut cli_mode = false;
    let mut base_addr: u32 = 0x0000_0000;
    let mut min_ram: usize = 65_536;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--cli" => cli_mode = true,
            "--base" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("Uso: --base <endereco_hex_ou_dec>");
                    process::exit(1);
                });
                base_addr = parse_u32_auto(&val).unwrap_or_else(|e| {
                    eprintln!("{}", e);
                    process::exit(1);
                });
            }
            "--ram" => {
                let val = args.next().unwrap_or_else(|| {
                    eprintln!("Uso: --ram <tamanho_em_bytes>");
                    process::exit(1);
                });
                min_ram = parse_u32_auto(&val).unwrap_or_else(|e| {
                    eprintln!("{}", e);
                    process::exit(1);
                }) as usize;
            }
            "-h" | "--help" => {
                println!("Uso: carcinus-vs [arquivo.elf | arquivo.bin] [--cli] [--base 0x0] [--ram 65536]");
                return Ok(());
            }
            other => file_path = Some(PathBuf::from(other)),
        }
    }

    let program = match file_path {
        Some(path) => load_file(&path, base_addr, min_ram).unwrap_or_else(|e| {
            eprintln!("Erro ao carregar programa: {}", e);
            process::exit(1);
        }),
        None => build_demo_program(),
    };

    if cli_mode {
        let mut cpu = instantiate_cpu(&program);
        println!("=== Carcinus-VS | {} ===\n", program.description);
        while !cpu.halted && cpu.stats.cycles < 50_000 {
            let ev = cpu.tick();
            println!("{}", cpu.format_trace(&ev));
        }
        cpu.dcache.flush(&mut cpu.ram);
        println!(
            "\nHalt em {} ciclos | Inst: {} | a0(x10) = {} | D-Cache Hit: {:.1}% | BP: {:.1}%",
            cpu.stats.cycles,
            cpu.stats.retired_insts,
            cpu.regs[10],
            cpu.dcache.hit_rate(),
            cpu.predictor.accuracy()
        );
        return Ok(());
    }

    tui::launch(move || instantiate_cpu(&program))
}