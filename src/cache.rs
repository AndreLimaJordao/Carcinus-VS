use crate::memory::Ram;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemSize {
    Byte,
    Half,
    Word,
}

#[derive(Clone, Debug)]
pub enum MemReq {
    Read { addr: u32, size: MemSize },
    Write { addr: u32, data: u32, size: MemSize },
}

impl MemReq {
    pub fn addr(&self) -> u32 {
        match *self {
            MemReq::Read { addr, .. } | MemReq::Write { addr, .. } => addr,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MemResp {
    Hit(Option<u32>),
    Miss,
}

#[derive(Clone, Debug)]
pub enum CacheAction {
    Hold,
    Cancel,
    Access(MemReq),
}

#[derive(Clone)]
struct CacheLine {
    valid: bool,
    dirty: bool,
    tag: u32,
    last_used: u64,
    data: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct CacheLineView {
    pub set: usize,
    pub way: usize,
    pub valid: bool,
    pub dirty: bool,
    pub tag: u32,
    pub block_addr: u32,
    pub last_used: u64,
    pub words: Vec<u32>,
}

struct PendingMiss {
    block_addr: u32,
    remaining: usize,
}

pub struct Cache {
    sets: Vec<Vec<CacheLine>>,
    line_size: usize,
    offset_bits: u32,
    index_bits: u32,
    miss_penalty: usize,
    writeback_penalty: usize,
    access_seq: u64,
    pending: Option<PendingMiss>,
    just_filled: Option<u32>,
    pub hits: u64,
    pub misses: u64,
    pub writebacks: u64,
}

impl Cache {
    pub fn new(num_sets: usize, ways: usize, line_size: usize, miss_penalty: usize) -> Self {
        assert!(num_sets.is_power_of_two(), "num_sets precisa ser potência de 2");
        assert!(ways >= 1, "ways (associatividade) precisa ser >= 1");
        assert!(
            line_size.is_power_of_two() && line_size >= 4,
            "line_size precisa ser potência de 2 e >= 4"
        );

        let empty_line = CacheLine {
            valid: false,
            dirty: false,
            tag: 0,
            last_used: 0,
            data: vec![0; line_size],
        };
        let penalty = miss_penalty.max(1);

        Self {
            sets: vec![vec![empty_line; ways]; num_sets],
            line_size,
            offset_bits: line_size.trailing_zeros(),
            index_bits: num_sets.trailing_zeros(),
            miss_penalty: penalty,
            writeback_penalty: penalty, // Padrão: custo extra de gravar a linha suja na RAM
            access_seq: 0,
            pending: None,
            just_filled: None,
            hits: 0,
            misses: 0,
            writebacks: 0,
        }
    }

    pub fn with_writeback_penalty(mut self, cycles: usize) -> Self {
        self.writeback_penalty = cycles;
        self
    }

    fn decode_addr(&self, addr: u32) -> (u32, usize, usize, u32) {
        let offset = (addr as usize) & (self.line_size - 1);
        let set_index = ((addr as usize) >> self.offset_bits) & (self.sets.len() - 1);
        let tag = addr >> (self.offset_bits + self.index_bits);
        let block_addr = addr & !((self.line_size as u32) - 1);
        (tag, set_index, offset, block_addr)
    }

    fn reconstruct_block_addr(tag: u32, set_index: usize, index_bits: u32, offset_bits: u32) -> u32 {
        ((tag << index_bits) | (set_index as u32)) << offset_bits
    }

    fn find_way(&self, set_index: usize, tag: u32) -> Option<usize> {
        self.sets[set_index]
            .iter()
            .position(|line| line.valid && line.tag == tag)
    }

    fn choose_victim(&self, set_index: usize) -> usize {
        let set = &self.sets[set_index];
        if let Some(empty_way) = set.iter().position(|line| !line.valid) {
            return empty_way;
        }
        set.iter()
            .enumerate()
            .min_by_key(|(_, line)| line.last_used)
            .map(|(way, _)| way)
            .unwrap_or(0)
    }

    fn write_block_to_ram(ram: &mut Ram, block_addr: u32, data: &[u8]) {
        for (i, chunk) in data.chunks_exact(4).enumerate() {
            let word = u32::from_le_bytes(chunk.try_into().unwrap());
            ram.write_word(block_addr + (i as u32) * 4, word);
        }
    }

    pub fn probe(&self, req: &MemReq) -> MemResp {
        let (tag, set_index, offset, _) = self.decode_addr(req.addr());

        if let Some(way) = self.find_way(set_index, tag) {
            let line = &self.sets[set_index][way];
            match *req {
                MemReq::Read { size, .. } => {
                    let val = match size {
                        MemSize::Byte => line.data[offset] as u32,
                        MemSize::Half if offset + 2 <= self.line_size => {
                            u16::from_le_bytes(line.data[offset..offset + 2].try_into().unwrap()) as u32
                        }
                        MemSize::Word if offset + 4 <= self.line_size => {
                            u32::from_le_bytes(line.data[offset..offset + 4].try_into().unwrap())
                        }
                        _ => 0,
                    };
                    MemResp::Hit(Some(val))
                }
                MemReq::Write { .. } => MemResp::Hit(None),
            }
        } else {
            MemResp::Miss
        }
    }

    pub fn commit(&mut self, action: CacheAction, ram: &mut Ram) {
        match action {
            CacheAction::Hold => {}
            CacheAction::Cancel => {
                self.pending = None;
                self.just_filled = None;
            }
            CacheAction::Access(req) => {
                let (tag, set_index, offset, block_addr) = self.decode_addr(req.addr());

                if let Some(way) = self.find_way(set_index, tag) {
                    if self.just_filled == Some(block_addr) {
                        self.just_filled = None;
                    } else {
                        self.hits += 1;
                    }
                    self.pending = None;

                    self.access_seq += 1;
                    let seq = self.access_seq;
                    let line = &mut self.sets[set_index][way];
                    line.last_used = seq;

                    // Write-Back: grava apenas na cache e marca a linha como suja
                    if let MemReq::Write { data, size, .. } = req {
                        match size {
                            MemSize::Byte => line.data[offset] = data as u8,
                            MemSize::Half if offset + 2 <= self.line_size => {
                                line.data[offset..offset + 2].copy_from_slice(&(data as u16).to_le_bytes());
                            }
                            MemSize::Word if offset + 4 <= self.line_size => {
                                line.data[offset..offset + 4].copy_from_slice(&data.to_le_bytes());
                            }
                            _ => {}
                        }
                        line.dirty = true;
                    }
                } else {
                    match &mut self.pending {
                        Some(p) if p.block_addr == block_addr => {
                            if p.remaining <= 1 {
                                self.fill_line(tag, set_index, block_addr, ram);
                                self.pending = None;
                                self.just_filled = Some(block_addr);
                            } else {
                                p.remaining -= 1;
                            }
                        }
                        _ => {
                            self.misses += 1;
                            let victim_way = self.choose_victim(set_index);
                            let victim = &self.sets[set_index][victim_way];
                            let needs_wb = victim.valid && victim.dirty;

                            let total_penalty = if needs_wb {
                                self.miss_penalty + self.writeback_penalty
                            } else {
                                self.miss_penalty
                            };

                            if total_penalty <= 1 {
                                self.fill_line(tag, set_index, block_addr, ram);
                                self.pending = None;
                                self.just_filled = Some(block_addr);
                            } else {
                                self.pending = Some(PendingMiss {
                                    block_addr,
                                    remaining: total_penalty - 1,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    fn fill_line(&mut self, tag: u32, set_index: usize, block_addr: u32, ram: &mut Ram) {
        let way = self.choose_victim(set_index);

        // Se a linha vítima estiver suja, devolve o bloco inteiro para a RAM antes de sobrescrever
        if self.sets[set_index][way].valid && self.sets[set_index][way].dirty {
            let victim_block = Self::reconstruct_block_addr(
                self.sets[set_index][way].tag,
                set_index,
                self.index_bits,
                self.offset_bits,
            );
            ram.write_block(victim_block, &self.sets[set_index][way].data);
            self.writebacks += 1;
        }

        let block = ram.read_block(block_addr, self.line_size);
        self.access_seq += 1;
        let seq = self.access_seq;

        let line = &mut self.sets[set_index][way];
        line.valid = true;
        line.dirty = false;
        line.tag = tag;
        line.last_used = seq;
        line.data = block;
    }

    pub fn flush(&mut self, ram: &mut Ram) {
        let index_bits = self.index_bits;
        let offset_bits = self.offset_bits;
        let mut flushed = 0u64;

        for (set_index, set) in self.sets.iter_mut().enumerate() {
            for line in set.iter_mut() {
                if line.valid && line.dirty {
                    let block_addr =
                        Self::reconstruct_block_addr(line.tag, set_index, index_bits, offset_bits);
                    ram.write_block(block_addr, &line.data);
                    line.dirty = false;
                    flushed += 1;
                }
            }
        }
        self.writebacks += flushed;
    }

    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            (self.hits as f64 / total as f64) * 100.0
        }
    }

    pub fn geometry(&self) -> (usize, usize, usize) {
        let num_sets = self.sets.len();
        let ways = self.sets.first().map_or(0, Vec::len);
        (num_sets, ways, self.line_size)
    }

    pub fn pending_info(&self) -> Option<(u32, usize)> {
        self.pending.as_ref().map(|p| (p.block_addr, p.remaining))
    }

    pub fn inspect(&self) -> Vec<CacheLineView> {
        let mut out = Vec::new();
        for (set_idx, set) in self.sets.iter().enumerate() {
            for (way_idx, line) in set.iter().enumerate() {
                let block_addr = if line.valid {
                    Self::reconstruct_block_addr(line.tag, set_idx, self.index_bits, self.offset_bits)
                } else {
                    0
                };
                let words = line
                    .data
                    .chunks_exact(4)
                    .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                    .collect();

                out.push(CacheLineView {
                    set: set_idx,
                    way: way_idx,
                    valid: line.valid,
                    dirty: line.dirty,
                    tag: line.tag,
                    block_addr,
                    last_used: line.last_used,
                    words,
                });
            }
        }
        out
    }
}