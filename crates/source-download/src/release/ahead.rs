//! Downloads the next parts of a file with several connections at once. GitHub gives much more that
//! way than with only one. They arrive in any order, and the reader gets them in the right one.

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::ops::Range;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::Scope;
use std::time::{Duration, Instant};

use super::remote::{RemoteFile, cut};
use super::{ReleaseError, ReleaseFile, Releases};

/// With more, GitHub hardly gives more.
const CONNECTIONS: usize = 10;
/// What a connection asks for each time. Each question has a wait, so small blocks are slow.
pub(super) const BLOCK: u64 = 8 * 1024 * 1024;
/// How many blocks are asked for at once: the ones that arrive in this time, between these two
/// numbers. They are in memory, so with a slow line there is little to lose when it stops.
const SOON: Duration = Duration::from_secs(3);
const FEWEST: usize = 2;
const MOST: usize = 16;
const PIECE: u64 = 64 * 1024;

type Arrival = (usize, Result<Vec<u8>, ReleaseError>);

pub(super) struct Ahead {
    blocks: Vec<Range<u64>>,
    /// The next blocks for the connections. Without it, they stop.
    jobs: Sender<(usize, Range<u64>)>,
    /// How many blocks have been asked for.
    asked: usize,
    started: Instant,
    arrived: u64,
    arrivals: Receiver<Arrival>,
    /// The pieces of each block that have not been read.
    waiting: HashMap<usize, VecDeque<Vec<u8>>>,
    /// The block that is being read, its next byte, and what is already there from that byte.
    current: usize,
    next: u64,
    piece: Vec<u8>,
}

impl Ahead {
    /// The blocks must be in order.
    pub fn start<'scope, 'a: 'scope>(
        scope: &'scope Scope<'scope, '_>,
        source: &'a dyn Releases,
        file: &'a ReleaseFile,
        pause: Duration,
        blocks: Vec<Range<u64>>,
    ) -> Self {
        let (jobs, next_job) = mpsc::channel();
        let (send, arrivals) = mpsc::channel();
        let next_job = Arc::new(Mutex::new(next_job));
        for _ in 0..CONNECTIONS.min(blocks.len()) {
            let (next_job, send) = (Arc::clone(&next_job), send.clone());
            scope.spawn(move || {
                let next = || {
                    next_job
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .recv()
                };
                while let Ok((number, block)) = next() {
                    let remote = RemoteFile::part(source, file, pause, block);
                    if !bring(remote, &|piece| send.send((number, piece)).is_ok()) {
                        return;
                    }
                }
            });
        }
        let mut ahead = Self {
            next: blocks.first().map_or(0, |block| block.start),
            blocks,
            jobs,
            asked: 0,
            started: Instant::now(),
            arrived: 0,
            arrivals,
            waiting: HashMap::new(),
            current: 0,
            piece: Vec::new(),
        };
        ahead.ask();
        ahead
    }

    /// Asks for more blocks if they can arrive soon.
    fn ask(&mut self) {
        let end = self.current + blocks_soon(self.arrived, self.started.elapsed());
        let end = end.min(self.blocks.len());
        for number in self.asked.max(self.current)..end {
            // The connections only stop when something failed, and the reader will know it.
            let _ = self.jobs.send((number, self.blocks[number].clone()));
        }
        self.asked = self.asked.max(end);
    }

    /// Whether the byte is in one of the blocks that have not been read.
    pub fn has(&self, position: u64) -> bool {
        let blocks = &self.blocks[self.current..];
        let after = blocks.partition_point(|block| block.end <= position);
        position >= self.next
            && blocks
                .get(after)
                .is_some_and(|block| block.start <= position)
    }

    /// Gives some bytes from `position`, which must be in a block. `received` gets the size of
    /// what arrives, in any order.
    pub fn read(
        &mut self,
        position: u64,
        buffer: &mut [u8],
        received: &dyn Fn(u64),
    ) -> Result<usize, ReleaseError> {
        while self.blocks[self.current].end <= position {
            self.waiting.remove(&self.current);
            self.current += 1;
            self.next = self.blocks[self.current].start;
            self.piece.clear();
            self.ask();
        }
        loop {
            let jump = usize::try_from(position - self.next).unwrap_or(usize::MAX);
            let here = self.piece.len().saturating_sub(jump).min(buffer.len());
            if here > 0 {
                buffer[..here].copy_from_slice(&self.piece[jump..jump + here]);
                return Ok(here);
            }
            self.next += self.piece.len() as u64;
            self.piece = self.next_piece(received)?;
        }
    }

    fn next_piece(&mut self, received: &dyn Fn(u64)) -> Result<Vec<u8>, ReleaseError> {
        loop {
            let here = self.waiting.get_mut(&self.current);
            if let Some(piece) = here.and_then(VecDeque::pop_front) {
                return Ok(piece);
            }
            let (number, piece) = self.arrivals.recv().map_err(|_| cut())?;
            let piece = piece?;
            received(piece.len() as u64);
            self.arrived += piece.len() as u64;
            self.ask();
            if number >= self.current {
                self.waiting.entry(number).or_default().push_back(piece);
            }
        }
    }
}

/// How many blocks can arrive soon, after receiving these bytes in this time.
pub(super) fn blocks_soon(arrived: u64, time: Duration) -> usize {
    let bytes = u128::from(arrived) * SOON.as_millis() / time.as_millis().max(1);
    let blocks = usize::try_from(bytes / u128::from(BLOCK)).unwrap_or(MOST);
    blocks.clamp(FEWEST, MOST)
}

/// Sends a block in pieces. Returns whether to go on with another one.
fn bring(mut remote: RemoteFile<'_>, send: &dyn Fn(Result<Vec<u8>, ReleaseError>) -> bool) -> bool {
    loop {
        let mut piece = Vec::with_capacity(PIECE as usize);
        match (&mut remote).take(PIECE).read_to_end(&mut piece) {
            Ok(0) => return true,
            Ok(_) if send(Ok(piece)) => {}
            Ok(_) => return false,
            Err(error) => {
                send(Err(error.into()));
                return false;
            }
        }
    }
}
