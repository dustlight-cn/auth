//! Identifier and secret generators.
//!
//! Mirrors `SnowflakeIdGenerator` (uid, rid, aid, sid, tid), `UniqueLongToStringGenerator`
//! (client id, hex of a snowflake id) and `RandomStringGenerator` (client secret, 40 hex chars).

use rand::distributions::Alphanumeric;
use rand::Rng;
use std::sync::Mutex;

const MAX_MACHINE_NUM: u16 = 31;
const MAX_DATACENTER_NUM: u16 = 31;
const SEQUENCE_BITS: u64 = 12;
const MACHINE_BITS: u64 = 5;
const DATACENTER_BITS: u64 = 5;
const SEQUENCE_MASK: u64 = (1 << SEQUENCE_BITS) - 1;

/// Twitter snowflake generator (`SnowflakeIdGenerator`).
pub struct Snowflake {
    machine_id: u16,
    data_center_id: u16,
    start_timestamp: i64,
    state: Mutex<(i64, u64)>,
}

impl Snowflake {
    pub fn new(
        machine_id: Option<u16>,
        data_center_id: Option<u16>,
        start_timestamp: Option<i64>,
    ) -> Self {
        let machine_id = machine_id.unwrap_or_else(default_machine_id) & MAX_MACHINE_NUM;
        let data_center_id =
            data_center_id.unwrap_or_else(default_data_center_id) & MAX_DATACENTER_NUM;
        // 2021-01-01T00:00:00Z, the value used by the reference implementation.
        let start_timestamp = start_timestamp.unwrap_or(1_609_459_200_000);
        Self {
            machine_id,
            data_center_id,
            start_timestamp,
            state: Mutex::new((-1, 0)),
        }
    }

    pub fn next_id(&self) -> i64 {
        let mut guard = self.state.lock().expect("snowflake lock");
        let (last_ts, seq) = *guard;
        let mut timestamp = now_millis();

        if timestamp < last_ts {
            // Clock moved backwards: wait for it to catch up instead of producing duplicates.
            while timestamp < last_ts {
                std::thread::sleep(std::time::Duration::from_millis(1));
                timestamp = now_millis();
            }
        }

        let (sequence, current_ts) = if timestamp == last_ts {
            let next = (seq + 1) & SEQUENCE_MASK;
            if next == 0 {
                let mut ts = now_millis();
                while ts <= timestamp {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    ts = now_millis();
                }
                (0, ts)
            } else {
                (next, timestamp)
            }
        } else {
            (0, timestamp)
        };

        *guard = (current_ts, sequence);
        let id: u64 = ((current_ts - self.start_timestamp) as u64)
            << (MACHINE_BITS + DATACENTER_BITS + SEQUENCE_BITS)
            | ((self.data_center_id as u64) << (MACHINE_BITS + SEQUENCE_BITS))
            | ((self.machine_id as u64) << SEQUENCE_BITS)
            | sequence;
        id as i64
    }
}

fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn default_machine_id() -> u16 {
    let host = std::env::var("HOSTNAME").unwrap_or_else(|_| "auth".into());
    (fnv1a(host.as_bytes()) % 32) as u16
}

fn default_data_center_id() -> u16 {
    let pid = std::process::id();
    (pid % 32) as u16
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Generators used by the user/client services.
pub struct IdGenerator {
    snowflake: Snowflake,
    code_chars: Vec<char>,
    code_length: usize,
}

impl IdGenerator {
    pub fn new(
        machine_id: Option<u16>,
        data_center_id: Option<u16>,
        start_timestamp: Option<i64>,
        code_chars: &str,
        code_length: usize,
    ) -> Self {
        Self {
            snowflake: Snowflake::new(machine_id, data_center_id, start_timestamp),
            code_chars: code_chars.chars().collect(),
            code_length,
        }
    }

    /// Next snowflake id (uid / rid / aid / sid / tid).
    pub fn next_long(&self) -> i64 {
        self.snowflake.next_id()
    }

    /// `UniqueLongToStringGenerator`: hex representation of a unique long, used as client id.
    pub fn next_client_id(&self) -> String {
        format!("{:x}", self.next_long() as u64)
    }

    /// `RandomStringGenerator` with the hex charset and length 40, used as client secret.
    pub fn client_secret(&self) -> String {
        random_hex(40)
    }

    pub fn uuid(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// Random numeric verification code (`RandomStringGenerator` with `chars`/`length`).
    pub fn verification_code(&self) -> String {
        let mut rng = rand::thread_rng();
        (0..self.code_length)
            .map(|_| {
                if self.code_chars.is_empty() {
                    '0'
                } else {
                    self.code_chars[rng.gen_range(0..self.code_chars.len())]
                }
            })
            .collect()
    }

    pub fn random_alphanumeric(&self, len: usize) -> String {
        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(len)
            .map(char::from)
            .collect()
    }
}

/// Random lowercase hex string.
pub fn random_hex(len: usize) -> String {
    const HEX: &[u8] = b"0123456789abcdef";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| HEX[rng.gen_range(0..HEX.len())] as char)
        .collect()
}
