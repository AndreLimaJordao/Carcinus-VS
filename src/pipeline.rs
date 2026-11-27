use crate::cache::{CacheAction, MemReq};
use crate::isa::DecodedInst;

#[derive(Clone, Debug)]
pub struct IfId {
    pub pc: u32,
    pub raw_inst: u32,
    pub predicted_pc: u32,
}

#[derive(Clone, Debug)]
pub struct IdEx {
    pub pc: u32,
    pub predicted_pc: u32,
    pub inst: DecodedInst,
    pub rs1_val: u32,
    pub rs2_val: u32,
}

#[derive(Clone, Debug)]
pub struct ExMem {
    pub pc: u32,
    pub inst: DecodedInst,
    pub alu_out: u32,
    pub rd: u8,
    pub write_reg: bool,
    pub is_load: bool,
    pub mem_req: Option<MemReq>,
}

#[derive(Clone, Debug)]
pub struct MemWb {
    pub pc: u32,
    pub inst: DecodedInst,
    pub result: u32,
    pub rd: u8,
    pub write_reg: bool,
}

#[derive(Clone, Default)]
pub struct PipelineState {
    pub pc: u32,
    pub if_id: Option<IfId>,
    pub id_ex: Option<IdEx>,
    pub ex_mem: Option<ExMem>,
    pub mem_wb: Option<MemWb>,
}

#[derive(Clone, Copy, Debug)]
pub struct PredictorUpdate {
    pub pc: u32,
    pub target: u32,
    pub taken: bool,
    pub mispredicted: bool,
}

#[derive(Default, Debug)]
pub struct CycleEvents {
    pub dcache_stall: bool,
    pub icache_stall: bool,
    pub load_use_stall: bool,
    pub branch_flush: bool,
    pub retired: bool,
    pub halted: bool,
}

pub struct EvalOut {
    pub icache_req: MemReq,
    pub dcache_req: Option<MemReq>,
    pub predicted_pc: u32,
    pub next_id_ex: Option<IdEx>,
    pub next_ex_mem: Option<ExMem>,
    pub wb_write: Option<(u8, u32)>,
    pub branch_redirect: Option<u32>,
    pub predictor_update: Option<PredictorUpdate>,
    pub load_use_hazard: bool,
}

pub struct CommitPlan {
    pub next_state: PipelineState,
    pub reg_write: Option<(u8, u32)>,
    pub icache_action: CacheAction,
    pub dcache_action: CacheAction,
    pub predictor_update: Option<PredictorUpdate>,
    pub events: CycleEvents,
}