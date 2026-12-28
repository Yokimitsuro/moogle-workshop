//! What the game offers to a script.

/// The game, as a script sees it. It must check every address: the permission to read memory
/// is not a permission to read all of it.
pub trait Host {
    fn game_id(&self) -> u32;
    fn hertz(&self) -> u32;
    fn read_byte(&self, address: u64) -> Result<u8, String>;
    fn write_byte(&self, address: u64, value: u8) -> Result<(), String>;
    /// Reads several bytes at once. By default only one is allowed.
    fn read_memory(&self, address: u64, length: usize) -> Result<Vec<u8>, String> {
        if length == 1 {
            self.read_byte(address).map(|v| vec![v])
        } else {
            Err("Multi-byte reads are not supported by this host".into())
        }
    }
    /// Writes all the bytes or none. By default only one is allowed.
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        if let [value] = bytes {
            self.write_byte(address, *value)
        } else {
            Err("Multi-byte writes are not supported by this host".into())
        }
    }
    fn presence(&self, operation: &str, value: &str, detail: Option<&str>) -> Result<(), String>;
    fn log(&self, message: &str);
}
