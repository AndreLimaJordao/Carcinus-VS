#[derive(Clone, Copy)]
struct BtbEntry {
    tag: u32,
    target: u32,
}

pub struct BranchPredictor {
    counters: Vec<u8>,
    btb: Vec<Option<BtbEntry>>,
    mask: usize,
    pub resolved: u64,
    pub mispredictions: u64,
}

impl BranchPredictor {
    pub fn new(entries: usize) -> Self {
        assert!(entries.is_power_of_two(), "entries precisa ser potência de 2");
        Self {
            counters: vec![1; entries],
            btb: vec![None; entries],
            mask: entries - 1,
            resolved: 0,
            mispredictions: 0,
        }
    }

    fn index(&self, pc: u32) -> usize {
        ((pc >> 2) as usize) & self.mask
    }
    
    pub fn predict(&self, pc: u32) -> u32 {
        let idx = self.index(pc);
        if let Some(entry) = self.btb[idx] {
            if entry.tag == pc && self.counters[idx] >= 2 {
                return entry.target;
            }
        }
        pc.wrapping_add(4)
    }
    
    pub fn update(&mut self, pc: u32, target: u32, taken: bool, mispredicted: bool) {
        let idx = self.index(pc);
        self.resolved += 1;
        if mispredicted {
            self.mispredictions += 1;
        }

        if taken {
            self.counters[idx] = (self.counters[idx] + 1).min(3);
            self.btb[idx] = Some(BtbEntry { tag: pc, target });
        } else {
            self.counters[idx] = self.counters[idx].saturating_sub(1);
        }
    }

    pub fn accuracy(&self) -> f64 {
        if self.resolved == 0 {
            100.0
        } else {
            ((self.resolved - self.mispredictions) as f64 / self.resolved as f64) * 100.0
        }
    }
}