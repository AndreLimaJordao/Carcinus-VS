#[derive(Clone)]
pub struct Ram {
    base_addr: u32,
    data: Vec<u8>,
}

impl Ram {
    pub fn new(size_bytes: usize) -> Self {
        Self::new_at(0, size_bytes)
    }

    pub fn new_at(base_addr: u32, size_bytes: usize) -> Self {
        Self { base_addr, data: vec![0; size_bytes] }
    }

    pub fn base_addr(&self) -> u32 {
        self.base_addr
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    fn translate(&self, addr: u32) -> Option<usize> {
        if addr < self.base_addr {
            return None;
        }
        let off = (addr - self.base_addr) as usize;
        (off < self.data.len()).then_some(off)
    }

    pub fn load_words(&mut self, base_addr: u32, words: &[u32]) {
        for (i, &w) in words.iter().enumerate() {
            self.write_word(base_addr.wrapping_add((i as u32) * 4), w);
        }
    }

    pub fn load_bytes(&mut self, addr: u32, src: &[u8]) {
        if let Some(off) = self.translate(addr) {
            let max_len = (self.data.len() - off).min(src.len());
            self.data[off..off + max_len].copy_from_slice(&src[..max_len]);
        }
    }

    pub fn read_word(&self, addr: u32) -> u32 {
        let Some(off) = self.translate(addr & !0x3) else { return 0 };
        if off + 4 > self.data.len() {
            return 0;
        }
        u32::from_le_bytes(self.data[off..off + 4].try_into().unwrap())
    }

    pub fn write_word(&mut self, addr: u32, val: u32) {
        if let Some(off) = self.translate(addr & !0x3) {
            if off + 4 <= self.data.len() {
                self.data[off..off + 4].copy_from_slice(&val.to_le_bytes());
            }
        }
    }

    pub fn read_block(&self, block_addr: u32, size: usize) -> Vec<u8> {
        let mut buf = vec![0u8; size];
        for (i, byte) in buf.iter_mut().enumerate() {
            if let Some(off) = self.translate(block_addr.wrapping_add(i as u32)) {
                *byte = self.data[off];
            }
        }
        buf
    }

    pub fn write_block(&mut self, block_addr: u32, src: &[u8]) {
        for (i, &byte) in src.iter().enumerate() {
            if let Some(off) = self.translate(block_addr.wrapping_add(i as u32)) {
                self.data[off] = byte;
            }
        }
    }
}