use crate::cache::{Cache, CacheAction, MemReq, MemResp, MemSize};
use crate::isa::{decode, Op};
use crate::memory::Ram;
use crate::pipeline::{CommitPlan, CycleEvents, EvalOut, ExMem, IdEx, IfId, MemWb, PipelineState, PredictorUpdate};
use crate::predictor::BranchPredictor;

#[derive(Default, Debug)]
pub struct CpuStats {
    pub cycles: u64,
    pub retired_insts: u64,
    pub dcache_stalls: u64,
    pub icache_stalls: u64,
    pub load_use_stalls: u64,
    pub branch_flushes: u64,
}

pub struct CarcinusCpu {
    pub current: PipelineState,
    pub regs: [u32; 32],
    pub icache: Cache,
    pub dcache: Cache,
    pub ram: Ram,
    pub predictor: BranchPredictor,
    pub stats: CpuStats,
    pub halted: bool,
}

impl CarcinusCpu {
    pub fn new(ram: Ram, icache: Cache, dcache: Cache, predictor: BranchPredictor) -> Self {
        Self {
            current: PipelineState::default(),
            regs: [0; 32],
            icache,
            dcache,
            ram,
            predictor,
            stats: CpuStats::default(),
            halted: false,
        }
    }

    pub fn with_entry(
        ram: Ram,
        icache: Cache,
        dcache: Cache,
        predictor: BranchPredictor,
        entry_pc: u32,
        sp: u32,
        ra: u32,
    ) -> Self {
        let mut cpu = Self::new(ram, icache, dcache, predictor);
        cpu.current.pc = entry_pc;
        cpu.regs[1] = ra;
        cpu.regs[2] = sp;
        cpu
    }
    
    pub fn tick(&mut self) -> CycleEvents {
        let eval = self.eval();
        let plan = self.precommit(eval);
        self.commit(plan)
    }
    
    fn read_reg_with_bypass(&self, reg: u8) -> u32 {
        if reg == 0 {
            return 0;
        }
        if let Some(wb) = &self.current.mem_wb {
            if wb.write_reg && wb.rd == reg {
                return wb.result;
            }
        }
        self.regs[reg as usize]
    }
    
    fn forward_ex(&self, reg: u8, fallback: u32) -> u32 {
        if reg == 0 {
            return 0;
        }
        if let Some(ex_mem) = &self.current.ex_mem {
            if ex_mem.write_reg && !ex_mem.is_load && ex_mem.rd == reg {
                return ex_mem.alu_out;
            }
        }
        if let Some(wb) = &self.current.mem_wb {
            if wb.write_reg && wb.rd == reg {
                return wb.result;
            }
        }
        fallback
    }
    
    fn eval(&self) -> EvalOut {
        // --- IF: Prepara requisição de instrução e consulta preditor ---
        let icache_req = MemReq::Read { addr: self.current.pc, size: MemSize::Word };
        let predicted_pc = self.predictor.predict(self.current.pc);

        // --- ID: Decodificação, leitura de registradores e detecção de Load-Use ---
        let mut load_use_hazard = false;
        let next_id_ex = self.current.if_id.as_ref().map(|if_id| {
            let inst = decode(if_id.raw_inst);

            if let Some(prev_ex) = &self.current.id_ex {
                if prev_ex.inst.is_load() && prev_ex.inst.rd != 0 {
                    let clash_rs1 = inst.uses_rs1() && inst.rs1 == prev_ex.inst.rd;
                    let clash_rs2 = inst.uses_rs2() && inst.rs2 == prev_ex.inst.rd;
                    if clash_rs1 || clash_rs2 {
                        load_use_hazard = true;
                    }
                }
            }

            IdEx {
                pc: if_id.pc,
                predicted_pc: if_id.predicted_pc,
                inst,
                rs1_val: self.read_reg_with_bypass(inst.rs1),
                rs2_val: self.read_reg_with_bypass(inst.rs2),
            }
        });
        
        let mut branch_redirect = None;
        let mut predictor_update = None;

        let next_ex_mem = self.current.id_ex.as_ref().map(|id_ex| {
            let inst = id_ex.inst;
            let op1 = self.forward_ex(inst.rs1, id_ex.rs1_val);
            let op2 = self.forward_ex(inst.rs2, id_ex.rs2_val);

            let mut alu_out = 0u32;
            let mut write_reg = false;
            let mut mem_req = None;

            let imm_u = inst.imm as u32;
            match inst.op {
                Op::Add => { alu_out = op1.wrapping_add(op2); write_reg = inst.rd != 0; }
                Op::Sub => { alu_out = op1.wrapping_sub(op2); write_reg = inst.rd != 0; }
                Op::Sll => { alu_out = op1 << (op2 & 0x1F); write_reg = inst.rd != 0; }
                Op::Slt => { alu_out = u32::from((op1 as i32) < (op2 as i32)); write_reg = inst.rd != 0; }
                Op::Sltu => { alu_out = u32::from(op1 < op2); write_reg = inst.rd != 0; }
                Op::Xor => { alu_out = op1 ^ op2; write_reg = inst.rd != 0; }
                Op::Srl => { alu_out = op1 >> (op2 & 0x1F); write_reg = inst.rd != 0; }
                Op::Sra => { alu_out = ((op1 as i32) >> (op2 & 0x1F)) as u32; write_reg = inst.rd != 0; }
                Op::Or => { alu_out = op1 | op2; write_reg = inst.rd != 0; }
                Op::And => { alu_out = op1 & op2; write_reg = inst.rd != 0; }

                Op::Addi => { alu_out = op1.wrapping_add(imm_u); write_reg = inst.rd != 0; }
                Op::Slti => { alu_out = u32::from((op1 as i32) < inst.imm); write_reg = inst.rd != 0; }
                Op::Sltiu => { alu_out = u32::from(op1 < imm_u); write_reg = inst.rd != 0; }
                Op::Xori => { alu_out = op1 ^ imm_u; write_reg = inst.rd != 0; }
                Op::Ori => { alu_out = op1 | imm_u; write_reg = inst.rd != 0; }
                Op::Andi => { alu_out = op1 & imm_u; write_reg = inst.rd != 0; }
                Op::Slli => { alu_out = op1 << (imm_u & 0x1F); write_reg = inst.rd != 0; }
                Op::Srli => { alu_out = op1 >> (imm_u & 0x1F); write_reg = inst.rd != 0; }
                Op::Srai => { alu_out = ((op1 as i32) >> (imm_u & 0x1F)) as u32; write_reg = inst.rd != 0; }

                Op::Lui => { alu_out = imm_u; write_reg = inst.rd != 0; }
                Op::Auipc => { alu_out = id_ex.pc.wrapping_add(imm_u); write_reg = inst.rd != 0; }

                Op::Lb | Op::Lh | Op::Lw | Op::Lbu | Op::Lhu => {
                    let addr = op1.wrapping_add(imm_u);
                    let size = match inst.op {
                        Op::Lb | Op::Lbu => MemSize::Byte,
                        Op::Lh | Op::Lhu => MemSize::Half,
                        _ => MemSize::Word,
                    };
                    alu_out = addr;
                    write_reg = inst.rd != 0;
                    mem_req = Some(MemReq::Read { addr, size });
                }
                Op::Sb | Op::Sh | Op::Sw => {
                    let addr = op1.wrapping_add(imm_u);
                    let size = match inst.op {
                        Op::Sb => MemSize::Byte,
                        Op::Sh => MemSize::Half,
                        _ => MemSize::Word,
                    };
                    alu_out = addr;
                    mem_req = Some(MemReq::Write { addr, data: op2, size });
                }
                Op::Beq | Op::Bne | Op::Blt | Op::Bge | Op::Bltu | Op::Bgeu | Op::Jal | Op::Jalr => {
                    let (taken, target) = match inst.op {
                        Op::Beq => (op1 == op2, id_ex.pc.wrapping_add(imm_u)),
                        Op::Bne => (op1 != op2, id_ex.pc.wrapping_add(imm_u)),
                        Op::Blt => ((op1 as i32) < (op2 as i32), id_ex.pc.wrapping_add(imm_u)),
                        Op::Bge => ((op1 as i32) >= (op2 as i32), id_ex.pc.wrapping_add(imm_u)),
                        Op::Bltu => (op1 < op2, id_ex.pc.wrapping_add(imm_u)),
                        Op::Bgeu => (op1 >= op2, id_ex.pc.wrapping_add(imm_u)),
                        Op::Jal => {
                            alu_out = id_ex.pc.wrapping_add(4);
                            write_reg = inst.rd != 0;
                            (true, id_ex.pc.wrapping_add(imm_u))
                        }
                        Op::Jalr => {
                            alu_out = id_ex.pc.wrapping_add(4);
                            write_reg = inst.rd != 0;
                            (true, op1.wrapping_add(imm_u) & !1)
                        }
                        _ => unreachable!(),
                    };

                    let actual_next_pc = if taken { target } else { id_ex.pc.wrapping_add(4) };
                    let mispredicted = actual_next_pc != id_ex.predicted_pc;

                    if mispredicted {
                        branch_redirect = Some(actual_next_pc);
                    }
                    predictor_update = Some(PredictorUpdate {
                        pc: id_ex.pc,
                        target,
                        taken,
                        mispredicted,
                    });
                }
                Op::Nop | Op::Ecall | Op::Ebreak => {}
            }
            
            if !inst.is_control() && id_ex.predicted_pc != id_ex.pc.wrapping_add(4) {
                branch_redirect = Some(id_ex.pc.wrapping_add(4));
            }

            ExMem {
                pc: id_ex.pc,
                inst,
                alu_out,
                rd: inst.rd,
                write_reg,
                is_load: inst.is_load(),
                mem_req,
            }
        });
        
        let dcache_req = self.current.ex_mem.as_ref().and_then(|m| m.mem_req.clone());
        
        let wb_write = self.current.mem_wb.as_ref().and_then(|wb| {
            (wb.write_reg && wb.rd != 0).then_some((wb.rd, wb.result))
        });

        EvalOut {
            icache_req,
            dcache_req,
            predicted_pc,
            next_id_ex,
            next_ex_mem,
            wb_write,
            branch_redirect,
            predictor_update,
            load_use_hazard,
        }
    }
    
    fn precommit(&self, eval: EvalOut) -> CommitPlan {
        let mut events = CycleEvents::default();

        let dcache_resp = eval.dcache_req.as_ref().map(|req| self.dcache.probe(req));
        let dcache_miss = matches!(dcache_resp, Some(MemResp::Miss));

        // PRIORIDADE 1: D-Cache Miss congela o pipeline inteiro
        if dcache_miss {
            events.dcache_stall = true;
            return CommitPlan {
                next_state: self.current.clone(),
                reg_write: None,
                icache_action: CacheAction::Hold,
                dcache_action: CacheAction::Access(eval.dcache_req.unwrap()),
                predictor_update: None,
                events,
            };
        }
        
        if let Some(wb) = &self.current.mem_wb {
            if matches!(wb.inst.op, Op::Ebreak | Op::Ecall) {
                events.halted = true;
            } else if wb.inst.op != Op::Nop {
                events.retired = true;
            }
        }

        let next_mem_wb = self.current.ex_mem.as_ref().map(|ex_mem| {
            let result = match dcache_resp {
                Some(MemResp::Hit(Some(raw))) => match ex_mem.inst.op {
                    Op::Lb => (raw as i8) as i32 as u32,
                    Op::Lh => (raw as i16) as i32 as u32,
                    Op::Lbu => raw & 0xFF,
                    Op::Lhu => raw & 0xFFFF,
                    _ => raw,
                },
                _ => ex_mem.alu_out,
            };
            MemWb {
                pc: ex_mem.pc,
                inst: ex_mem.inst,
                result,
                rd: ex_mem.rd,
                write_reg: ex_mem.write_reg,
            }
        });
        
        let next_mem_wb = self.current.ex_mem.as_ref().map(|ex_mem| {
            let result = match dcache_resp {
                Some(MemResp::Hit(Some(mem_word))) => mem_word,
                _ => ex_mem.alu_out,
            };
            MemWb {
                pc: ex_mem.pc,
                inst: ex_mem.inst,
                result,
                rd: ex_mem.rd,
                write_reg: ex_mem.write_reg,
            }
        });

        let mut next = PipelineState {
            ex_mem: eval.next_ex_mem,
            mem_wb: next_mem_wb,
            ..self.current.clone()
        };
        
        let icache_action = if let Some(target_pc) = eval.branch_redirect {
            events.branch_flush = true;
            next.pc = target_pc;
            next.if_id = None;
            next.id_ex = None;
            CacheAction::Cancel
        } else if eval.load_use_hazard {
            events.load_use_stall = true;
            next.pc = self.current.pc;
            next.if_id = self.current.if_id.clone();
            next.id_ex = None;
            CacheAction::Hold
        } else {
            match self.icache.probe(&eval.icache_req) {
                MemResp::Miss => {
                    events.icache_stall = true;
                    next.pc = self.current.pc;
                    next.if_id = None;
                    next.id_ex = eval.next_id_ex;
                    CacheAction::Access(eval.icache_req)
                }
                MemResp::Hit(Some(raw_inst)) => {
                    next.pc = eval.predicted_pc;
                    next.if_id = Some(IfId {
                        pc: self.current.pc,
                        raw_inst,
                        predicted_pc: eval.predicted_pc,
                    });
                    next.id_ex = eval.next_id_ex;
                    CacheAction::Access(eval.icache_req)
                }
                MemResp::Hit(None) => unreachable!("I-Cache só aceita leitura"),
            }
        };

        let dcache_action = match eval.dcache_req {
            Some(req) => CacheAction::Access(req),
            None => CacheAction::Hold,
        };

        CommitPlan {
            next_state: next,
            reg_write: eval.wb_write,
            icache_action,
            dcache_action,
            predictor_update: eval.predictor_update,
            events,
        }
    }
    
    fn commit(&mut self, plan: CommitPlan) -> CycleEvents {
        self.current = plan.next_state;

        if let Some((rd, val)) = plan.reg_write {
            if rd != 0 {
                self.regs[rd as usize] = val;
            }
        }

        self.icache.commit(plan.icache_action, &mut self.ram);
        self.dcache.commit(plan.dcache_action, &mut self.ram);

        if let Some(upd) = plan.predictor_update {
            self.predictor.update(upd.pc, upd.target, upd.taken, upd.mispredicted);
        }

        self.stats.cycles += 1;
        if plan.events.retired { self.stats.retired_insts += 1; }
        if plan.events.dcache_stall { self.stats.dcache_stalls += 1; }
        if plan.events.icache_stall { self.stats.icache_stalls += 1; }
        if plan.events.load_use_stall { self.stats.load_use_stalls += 1; }
        if plan.events.branch_flush { self.stats.branch_flushes += 1; }
        if plan.events.halted { self.halted = true; }

        plan.events
    }

    pub fn format_trace(&self, ev: &CycleEvents) -> String {
        let fmt_stage = |opt: Option<String>| opt.unwrap_or_else(|| "bubble".to_string());
        let id = fmt_stage(self.current.if_id.as_ref().map(|s| format!("{}", decode(s.raw_inst))));
        let ex = fmt_stage(self.current.id_ex.as_ref().map(|s| format!("{}", s.inst)));
        let mem = fmt_stage(self.current.ex_mem.as_ref().map(|s| format!("{}", s.inst)));
        let wb = fmt_stage(self.current.mem_wb.as_ref().map(|s| format!("{}", s.inst)));

        let mut flags = Vec::new();
        if ev.dcache_stall { flags.push("D-MISS"); }
        if ev.icache_stall { flags.push("I-MISS"); }
        if ev.load_use_stall { flags.push("LOAD-USE"); }
        if ev.branch_flush { flags.push("FLUSH"); }
        let flag_str = if flags.is_empty() { String::new() } else { format!(" [{}]", flags.join(", ")) };

        format!(
            "C{:03} | PC:{:#06x} | ID:{:<16} | EX:{:<16} | MEM:{:<16} | WB:{:<16}{}",
            self.stats.cycles, self.current.pc, id, ex, mem, wb, flag_str
        )
    }
}