pub fn task_seed(seed: u32, task_index: usize) -> u32 {
    1 + (((seed as u64 * 2_654_435_761 + task_index as u64) % 2_147_483_647) as u32)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XorShift32 {
    state: u32,
}

impl XorShift32 {
    pub fn new(seed: u32) -> Self {
        XorShift32 { state: seed }
    }

    pub fn next(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state
    }
}
