# 🦀 Carcinus-VS

![Language](https://img.shields.io/badge/language-Rust-blue.svg)
![Architecture](https://img.shields.io/badge/arch-RISC--V%20RV32I-red.svg)
![Build](https://img.shields.io/badge/build-Cargo-orange.svg)
![Interface](https://img.shields.io/badge/interface-TUI%20%2F%20CLI-purple.svg)
![Status](https://img.shields.io/badge/status-Early_Development-yellow.svg)

**Carcinus-VS** is an experimental RISC-V CPU microarchitecture simulator written in Rust.
Carcinus-VS is designed to model and visualize the behavior of a pipelined CPU, including instruction and data caches, branch prediction, hazards and memory stalls. It serves as a sandbox playground for experimenting with CPU microarchitectures and seeing what actually happens between one instruction and the next.

![Carcinus-VS running in the terminal](docs/media/carcinus-demo.gif)

Unlike [Caitsidhe-VS](https://github.com/AndreLimaJordao/Caitsidhe-VS), which is primarily a peripheral-centric System-on-Chip simulator, Carcinus-VS puts the CPU itself under the microscope (and in portuguese, english version soon...)

Current status: The initial five-stage RV32I pipeline has separate I/D caches, a dynamic branch predictor, an ELF32 and raw binary loader, a command-line cycle tracer and an interactive terminal interface. The simulator is still in early development, and ISA correctness and timing need further verification.

## Architecture

```mermaid
graph TD
    subgraph CPU [Carcinus CPU]
        IF[Instruction Fetch]
        ID[Instruction Decode]
        EX[Execute]
        MEM[Memory Access]
        WB[Writeback]
        RF[Register File]
        BP[Branch Predictor / BTB]
        IF --> ID --> EX --> MEM --> WB
        ID -->|Read| RF
        WB -->|Write| RF
        IF -->|Predict next PC| BP
        BP -->|Predicted PC| IF
        EX -->|Update| BP
        EX -.->|Redirect on misprediction| IF
        MEM -.->|Forward ALU result| EX
        WB -.->|Forward result| EX
    end
    IF <-->|Instruction fetch| IC[I-Cache]
    MEM <-->|Load / Store| DC[D-Cache]
    IC <-->|Line fill| RAM[Main Memory]
    DC <-->|Line fill / Write-back| RAM
```

The CPU uses three phases. `eval()` computes the next pipeline states and memory requests using the current state, `precommit()` resolves cache responses, stalls and control redirects, and `commit()` advances the pipeline, applies register writes and updates the caches and branch predictor.

Forwarding is implemented from EX/MEM (except loads) and MEM/WB, with a writeback bypass during decode. A load-use dependency holds IF/ID and injects a bubble into EX. An I-Cache miss stalls instruction fetch while older instructions can continue through the pipeline. A D-Cache miss freezes the whole pipeline.

Branches and jumps are resolved in EX. If the actual next PC differs from the predicted one, the younger instructions are flushed and the pending instruction-cache request is cancelled.

## Features

- **Simulation**: Five-stage, single-issue, in-order pipeline with explicit cycle-by-cycle state transitions (experimental).
- **RV32I execution**: Integer ALU operations, LUI, AUIPC, branches, jumps and byte/halfword/word memory operations (initial implementation).
- **Hazards**: EX/MEM and MEM/WB forwarding, load-use interlock, cache stalls and branch misprediction flushing.
- **Cache simulation**: Separate set-associative instruction and data caches with LRU replacement, configurable geometry and miss penalties in the source code. The D-Cache uses write-back and write-allocate.
- **Branch prediction**: Two-bit saturating counters and a tagged Branch Target Buffer (BTB), with prediction accuracy statistics.
- **Program loading**: Little-endian RISC-V ELF32 executables and raw binaries, with a mapped RAM region, initial stack pointer and return address.
- **Visualization**: Interactive TUI built with Ratatui and Crossterm. Inspect the pipeline, registers, caches, disassembly and RAM while the CPU is running.
- **Statistics and traces**: Cycles, retired instructions, CPI, cache hits/misses, write-backs, branch prediction accuracy and pipeline stall events.

**Still on the roadmap:** ISA regression tests, stricter exception and memory-access behavior, runtime microarchitecture configuration and more detailed performance comparisons.

## Default Microarchitecture

| Component | Configuration |
|---|---|
| CPU | RV32I, five-stage in-order pipeline (experimental) |
| Register file | 32 × 32-bit integer registers, with `x0` hardwired to zero |
| I-Cache | 8 sets, 2 ways, 16-byte lines (256 B) |
| D-Cache | 8 sets, 2 ways, 16-byte lines (256 B) |
| Replacement policy | LRU (Least Recently Used) |
| D-Cache write policy | Write-back, write-allocate |
| Cache miss penalty | 3 cycles per cache |
| Dirty victim write-back penalty | 3 additional cycles by default |
| Branch predictor | 64 two-bit counters, initially weakly not taken |
| BTB | 64 tagged entries |
| RAM | 4 KiB for the built-in demo; at least 64 KiB by default for loaded programs |

Want to play around with cache sizes or branch prediction? Start with `instantiate_cpu()` in [src/main.rs](src/main.rs).

```rust
let icache = Cache::new(8, 2, 16, 3);
let dcache = Cache::new(8, 2, 16, 3);
let predictor = BranchPredictor::new(64);
```

The arguments to `Cache::new()` are the number of sets, associativity (ways), line size in bytes and miss penalty in cycles. `with_writeback_penalty()` can override the additional dirty eviction penalty. The number of sets, line size and predictor entry count must be powers of two (with at least 4 bytes per cache line).

For now, these parameters are set in the source code, not through command-line arguments.

## Project Structure

```text
src/
├── main.rs       # CLI, built-in demo and default CPU configuration
├── cpu.rs        # CPU core, pipeline transitions, hazards and statistics
├── pipeline.rs   # Pipeline registers, cycle events and commit plans
├── isa.rs        # RV32I decoder and small instruction encoding helpers
├── cache.rs      # Set-associative cache, LRU and write-back logic
├── predictor.rs  # Dynamic branch predictor and BTB
├── memory.rs     # Byte-addressable, little-endian RAM
├── loader.rs     # ELF32 and raw binary loader
└── tui.rs        # Interactive pipeline and memory inspector
examples/
├── fib.c         # A tiny Fibonacci program in C
├── fib.rs        # The same tiny crab, but in Rust
└── fib.elf       # A ready-to-load RISC-V ELF32 executable
Cargo.toml        # Project configuration and dependencies
Cargo.lock        # Locked dependency versions
```

## Getting Started

You'll need a recent stable Rust toolchain and Cargo. The project uses Rust 2021 edition, Ratatui and Crossterm. You don't need a RISC-V toolchain to run the built-in demo or the checked-in ELF.

```bash
cargo build --release --locked
cargo run --release --locked
```

By default, Carcinus-VS launches its TUI with the built-in demo, paused before the first cycle.

Want to run the crab without the fancy terminal stuff? Use `--cli`.

```bash
cargo run --release --locked -- --cli
```

The CLI prints a trace for every cycle and stops when the CPU halts or reaches 50,000 cycles. At the end, it writes dirty D-Cache lines back to RAM and prints a summary containing the cycle count, retired instruction count, `a0` (`x10`), D-Cache hit rate and branch prediction accuracy.

Use an ELF32 executable or a raw little-endian RV32I binary to load your own program.

```bash
cargo run --release --locked -- examples/fib.elf
cargo run --release --locked -- path/to/program.bin --base 0x80000000 --ram 65536
```

Add `--cli` to either command to get a text trace instead of the interactive view.

| Argument | Description |
|---|---|
| `file.elf` / `file.bin` | Program to load (optional; defaults to the built-in demo) |
| `--cli` | Run without the TUI |
| `--base ADDRESS` | Raw binary load address and entry PC (default `0x00000000`) |
| `--ram BYTES` | Minimum RAM size for loaded programs (default `65536`) |
| `-h`, `--help` | Print command usage |

Addresses and RAM sizes accept decimal or hexadecimal values. For ELFs, the loader uses the entry point from the ELF header and maps its `PT_LOAD` segments. RAM can grow beyond the requested minimum to fit the program and stack space.

The loader initializes `sp` (`x2`) and sets `ra` (`x1`) to an `EBREAK` trampoline near the end of RAM, so a small bare-metal entry function can return to the simulator. For now, both `ECALL` and `EBREAK` halt the CPU when they reach WB; they do not enter a firmware trap handler.

## Looking inside the crab

The interactive terminal interface is meant to let you follow the CPU one clock cycle at a time. It shows the contents of the five pipeline stages, register changes, cycle history, CPI and prediction accuracy.

The inspector has four tabs: D-Cache, I-Cache, Disassembly and RAM. The cache views display sets, ways, valid/dirty bits, tags, LRU information and the contents of each line, including any pending miss.

| Key | Action |
|---|---|
| `s`, `→`, `Enter` | Advance one cycle (and pause automatic execution) |
| `Space` | Run / Pause |
| `r` | Reset the simulation |
| `1` | D-Cache inspector |
| `2` | I-Cache inspector |
| `3` | Disassembly inspector |
| `4` | RAM inspector |
| `Tab` | Cycle between inspector tabs |
| `↑` / `↓`, `k` / `j` | Scroll the active inspector |
| `Page Up` / `Page Down` | Scroll eight rows |
| `g` | Follow the PC in disassembly, or toggle between RAM offsets `0x0000` and `0x0100` |
| `+`, `=` / `-` | Increase / decrease automatic execution speed |
| `f` | Write dirty D-Cache lines back to RAM |
| `q`, `Esc` | Quit |

Note that the RAM inspector displays backing memory, not necessarily the most recent value of a cached store. Rows marked with `*` overlap a dirty D-Cache line. Press `f` to write dirty lines back without invalidating them.

## A tiny bare-metal crab

The built-in demo walks through an array containing `10, 20, 30, 40, 50, 60`, accumulates the values in `x3` and stores the result at `0x0118` before stopping with `EBREAK`.

```bash
cargo run --release --locked
```

Step through it and watch the I-Cache fills, the load-use hazards and what happens to the branch predictor as the loop repeats. The expected sum is `210` (`0xD2`). Use the D-Cache and RAM inspectors before and after pressing `f` to see why a store does not necessarily go straight to RAM.

### A Fibonacci crab

The [examples/](examples/) directory also contains two versions of a small Fibonacci program, one in C and one in Rust (`no_std` / `no_main`). Both return the tenth Fibonacci number, `55`, in `a0` (`x10`).

```bash
cargo run --release --locked -- examples/fib.elf --cli
```

The checked-in [fib.elf](examples/fib.elf) is already compiled for RV32I and contains just two instructions: load the constant 55 into `a0` and return. Turns out compilers can be a bit too good at their job...

It is useful as a small ELF loader and return-path smoke test, but not as a benchmark of Fibonacci loop performance. For that, use a version built without constant folding and check the generated instructions first.

## Verification

The built-in array demo and Fibonacci ELF are initial manual smoke-test programs. The repository does not have an automated regression suite yet.

```bash
cargo check --locked
cargo run --release --locked -- --cli
cargo run --release --locked -- examples/fib.elf --cli
```

The expected architectural results are `x3 = 210` with the same value stored at `0x0118` for the built-in demo, and `a0 = 55` for the Fibonacci ELF. Inspect the former in the TUI; the CLI summary only reports `a0`.

These examples do not establish ISA conformance or cycle accuracy. In particular, signed byte/halfword loads (`LB` / `LH`) need a fix in the MEM-to-WB path, unsupported instructions currently fall back to NOP, and full trap handling, alignment checks, cross-cache-line accesses and instruction/data cache synchronization are not implemented.

## My development roadmap

- [x] Basic Memory (RAM) and Register File
- [x] ISA: Initial RV32I decoder and integer operations
- [x] CPU Core: Five-stage pipeline (IF / ID / EX / MEM / WB)
- [x] Pipeline: Hazard Detection and Forwarding Unit
- [x] Cache: Separate set-associative I/D caches and LRU replacement
- [x] Cache: Write-back, write-allocate and configurable miss penalties
- [x] Branch Prediction: Two-bit counters and Branch Target Buffer
- [x] Loader: Raw binaries and bare-metal ELF32 executables
- [x] Tools: Cycle-by-cycle CLI trace and interactive TUI
- [x] Performance: Basic cache, pipeline and prediction statistics
- [ ] ISA: Fix signed subword loads and improve instruction validation
- [ ] Memory: Alignment, access faults and cross-line behavior
- [ ] Verification: Automated CPU, cache, predictor and loader regression tests
- [ ] Verification: Differential tests against an independent RISC-V reference model
- [ ] Microarchitecture: Configurable cache and predictor parameters from the CLI
- [ ] Microarchitecture: Experiment with alternative cache and branch prediction policies
- [ ] Performance: Exportable traces and comparative benchmarks
- [ ] Docs: Architecture design notes, examples and tutorials

### Important design note

The current CPU implementation is an experimental microarchitecture model, not a claim that its timing matches a particular RISC-V processor or existing Caitsidhe-V RTL revisions. A checkmark in the roadmap means an initial implementation exists, not that it has been fully verified.

## Carcinus-VS and Caitsidhe-VS

Both projects model RISC-V hardware behavior, but they approach it from different perspectives.

| | Caitsidhe-VS 🐱 | Carcinus-VS 🦀 |
|---|---|---|
| Language | C++20 | Rust |
| Main focus | SoC design and peripherals | CPU microarchitecture and visualization |
| Memory access | Wishbone Classic data port, RAM and MMIO | Separate instruction and data caches over RAM |
| Experiments | Custom peripherals, hardware accelerators and firmware | Cache behavior, branch prediction, hazards and pipeline timing |
| Interface | CLI runners, traces and Matatabi Mocker | Interactive TUI and CLI cycle trace |

Carcinus-VS is not meant to replace Caitsidhe-VS. Sometimes I want to see what happens outside the CPU. Sometimes I want to see why the CPU is spending so many cycles doing absolutely nothing.

## Some notes about the project

- Q: Why "Carcinus-VS"?
  - Carcinus is a genus of crabs. Rust has a crab... the other project has a cat... I think you can see where this is going.
  - The "V" stands for RISC-V and "S" for Simulation, following the Caitsidhe-VS naming scheme. Apparently, I am building a small zoo of RISC-V simulators.
- Q: Why another RISC-V simulator?
  - Caitsidhe-VS is more peripheral-centric. Carcinus-VS is more microarchitecture-centric. Different things to break... I mean, different things to experiment with.
  - Caches and branch predictors are fun to study, but I also want to actually see what they are doing. Staring at a dirty bit in a terminal might be a questionable hobby, but here we are.
- Q: What is the purpose of this project?
  - To provide a small, hackable environment for learning and experimenting with CPU microarchitectures, memory hierarchies and performance-related design choices.
  - I want to make changing a cache or a branch predictor feel like an experiment, not a complete rewrite of the simulator.
- Q: Is this project production-ready?
  - **No.** This project is a work in progress (WIP). The crab is still learning how to walk.
- Q: Can I contribute?
  - Absolutely! Feel free to open issues or submit pull requests.
  - **Rule #1:** (Optional but encouraged) YOU MUST CONTRIBUTE WITH CRAB MEMES! Cat memes are also accepted. We don't discriminate against the Caitsidhe people here.

<div style='text-align: center'>
  Built with ❤️ and 🦀 by André L. Jordão!
</div>

