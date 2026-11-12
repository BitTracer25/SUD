use crate::block::Block;
use sled::Db;

#[derive(Clone)]
pub struct ChainStore {
    db: Db,
}

impl ChainStore {
    /// Open or create a local database folder
    pub fn open(path: &str) -> Self {
        let db = sled::open(path).expect("Failed to open sled database");
        Self { db }
    }

    /// Save a block indexed by its 32-byte hash and advance the tip pointer
    pub fn write_block(&self, block: &Block) -> Result<(), String> {
        let hash = block.header.calculate_hash();
        let encoded = bincode::serialize(block).map_err(|e| e.to_string())?;

        // Store block data: key = block_hash, value = serialized block bytes
        self.db.insert(hash, encoded).map_err(|e| e.to_string())?;

        // Update the chain "tip" pointer to this latest block hash
        self.db.insert(b"latest_block_hash", &hash[..]).map_err(|e| e.to_string())?;

        self.db.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Explicitly repoint the chain tip (critical for reorgs)
    pub fn set_tip(&self, hash: &[u8; 32]) -> Result<(), String> {
        self.db.insert(b"latest_block_hash", &hash[..]).map_err(|e| e.to_string())?;
        self.db.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Retrieve a block by its hash
    pub fn get_block(&self, hash: &[u8; 32]) -> Result<Option<Block>, String> {
        match self.db.get(hash).map_err(|e| e.to_string())? {
            Some(bytes) => {
                let block: Block = bincode::deserialize(&bytes).map_err(|e| e.to_string())?;
                Ok(Some(block))
            }
            None => Ok(None),
        }
    }

    /// Get the latest block hash stored on disk
    pub fn get_latest_hash(&self) -> Result<Option<[u8; 32]>, String> {
        match self.db.get(b"latest_block_hash").map_err(|e| e.to_string())? {
            Some(bytes) => {
                if bytes.len() != 32 {
                    return Ok(None);
                }
                let mut hash = [0u8; 32];
                hash.copy_from_slice(&bytes);
                Ok(Some(hash))
            }
            None => Ok(None),
        }
    }

    /// Reconstruct the full chain from disk by walking backward from tip to genesis
    pub fn load_chain(&self) -> Result<Vec<Block>, String> {
        let mut chain = Vec::new();

        let mut current_hash = match self.get_latest_hash()? {
            Some(h) => h,
            None => return Ok(chain), // Database is empty
        };

        loop {
            if let Some(block) = self.get_block(&current_hash)? {
                let prev_hash = block.header.prev_block_hash;
                chain.push(block);

                // Stop when reaching Genesis block (prev_hash is 32 zeros)
                if prev_hash == [0u8; 32] {
                    break;
                }
                current_hash = prev_hash;
            } else {
                break;
            }
        }

        // Reverse so chain is in chronological order [Genesis, Block 1, Block 2, ...]
        chain.reverse();
        Ok(chain)
    }

    /// Atomically clear and rewrite an entire chain during a deep reorg
    pub fn rewrite_chain(&self, chain: &[Block]) -> Result<(), String> {
        self.db.clear().map_err(|e| e.to_string())?;

        for block in chain {
            let hash = block.header.calculate_hash();
            let encoded = bincode::serialize(block).map_err(|e| e.to_string())?;
            self.db.insert(hash, encoded).map_err(|e| e.to_string())?;
        }

        if let Some(latest) = chain.last() {
            let tip_hash = latest.header.calculate_hash();
            self.db.insert(b"latest_block_hash", &tip_hash[..]).map_err(|e| e.to_string())?;
        }

        self.db.flush().map_err(|e| e.to_string())?;
        Ok(())
    }
}