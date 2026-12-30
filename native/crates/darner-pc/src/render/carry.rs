//! What the processor writes for the card where it cannot write the card's memory in place (`docs/PC_RENDER.md`, "Without Resizable BAR").
//!
//! Then the memory behind the engine's buffers is the card's alone. The bytes go into ordinary memory the card can read, and from there a queue of
//! our own copies them to where they belong. Whoever submits lists lets their queue wait for what was written until then ([`Carrier::before`]), so a
//! list finds what the engine wrote before it was submitted, as where the processor writes in place.
//!
//! Some 70 writes with 10 MiB make up a frame. They are gathered for a moment and copied by a thread that does nothing else ([`Carrier::work`]), or at
//! the latest when lists are submitted.
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::d3d::err;

/// The bytes wait for their copy in pieces of memory of this size.
const CHUNK: u64 = 8 << 20;
/// Who writes so much sends it himself, without waiting for others.
const FULL: u64 = 32 << 20;
/// The most that is on its way at once: who writes more waits for the card.
const MOST: u64 = 256 << 20;
/// So many pieces of memory there are from the start, and stay: all that may be on its way ([`MOST`]) and what is being filled. Windows takes 1 to 25 ms
/// to make one, and has to clear its pages. With eight kept a gunfight's bursts made thirty at once, in the way of all who wrote or submitted (200 to
/// 500 ms), and threw them away behind it.
const KEPT: usize = 36;
/// So long others may come with the first.
const GATHER: Duration = Duration::from_micros(300);

struct Chunk {
    buffer: ID3D12Resource,
    cpu: usize,
}

/// One copy: where to, and where its bytes wait.
struct Piece {
    to: ID3D12Resource,
    at: u64,
    chunk: usize,
    from: u64,
    len: u64,
    /// It lies over one before it, which has to be over first.
    behind: bool,
}

/// What goes with the next list.
#[derive(Default)]
struct Batch {
    /// (The first may be the last of the batch before, which had room left.)
    chunks: Vec<Arc<Chunk>>,
    /// Of the last one.
    used: u64,
    pieces: Vec<Piece>,
    /// Where the pieces go since the last one that lay over another, by title address. None of them lies over another.
    places: BTreeMap<u64, u64>,
    bytes: u64,
    /// Who still puts his bytes into a chunk.
    writers: Arc<AtomicU32>,
}

impl Batch {
    /// Notes where a piece goes, and says whether it lies over one that was noted.
    fn lies_over(&mut self, address: u64, len: u64) -> bool {
        // (The last that begins before our end: as none lies over another, none ends later.)
        let over = self.places.range(..address + len).next_back().is_some_and(|(&at, &n)| at + n > address);
        if over {
            self.places.clear();
        }
        self.places.insert(address, len);
        over
    }

    fn is_full(&self) -> bool {
        self.chunks.is_empty() || self.used >= CHUNK
    }

    /// Hands over what was written. The next batch goes on in the last piece of memory behind it: some batches are a few KiB, and with a piece for each the
    /// copies on their way take many times what they hold.
    fn take(&mut self) -> Batch {
        let batch = std::mem::take(self);
        if !batch.is_full() {
            self.chunks.extend(batch.chunks.last().cloned());
            self.used = batch.used;
        }
        batch
    }
}

#[derive(Default)]
struct Books {
    batch: Batch,
    free: Vec<Chunk>,
    /// The thread that sends sleeps until somebody wakes it.
    asleep: bool,
}

struct List {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList7,
}

struct Sent {
    value: u64,
    bytes: u64,
    chunks: Vec<Arc<Chunk>>,
    list: List,
}

/// What the queue was given.
#[derive(Default)]
struct Under {
    sent: VecDeque<Sent>,
    bytes: u64,
    lists: Vec<List>,
    /// The last value the fence was asked for.
    value: u64,
}

/// See the module.
pub(super) struct Carrier {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    books: Mutex<Books>,
    some: Condvar,
    /// (One batch after the other, and the fence's values go up. Taken before the books.)
    under: Mutex<Under>,
    /// As [`Under::value`], for who has no lock.
    told: AtomicU64,
    pieces: AtomicU64,
    bytes: AtomicU64,
    over: AtomicU64,
    waits: AtomicU64,
    held_up: AtomicU64,
    /// Pieces of memory that somebody had to make who wanted to write, and the microseconds the longest of all took.
    at_once: AtomicU64,
    longest: AtomicU64,
}

impl Carrier {
    pub(super) fn new(device: &ID3D12Device) -> Result<Carrier, String> {
        // SAFETY: plain creations.
        let (queue, fence) = unsafe {
            let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0, ..Default::default() };
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).map_err(err("the queue for what the processor writes"))?;
            (queue, device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(err("its fence"))?)
        };
        Ok(Carrier {
            device: device.clone(),
            queue,
            fence,
            books: Mutex::default(),
            some: Condvar::new(),
            under: Mutex::default(),
            told: AtomicU64::new(0),
            pieces: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            over: AtomicU64::new(0),
            waits: AtomicU64::new(0),
            held_up: AtomicU64::new(0),
            at_once: AtomicU64::new(0),
            longest: AtomicU64::new(0),
        })
    }

    fn books(&self) -> MutexGuard<'_, Books> {
        self.books.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn under(&self) -> MutexGuard<'_, Under> {
        self.under.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The bytes at `from` are to be at byte `at` of `to`, which is title address `address`, for lists that are submitted from now on. They may change
    /// as soon as this returns. `Ok(true)`: so much waits that somebody should send it.
    ///
    /// # Safety
    /// `from` is readable for `len` bytes, and `to` has as many from `at` on.
    pub(super) unsafe fn put(&self, to: &ID3D12Resource, at: u64, address: u64, from: *const u8, len: u64) -> Result<bool, String> {
        let (mut done, mut full) = (0, false);
        while done < len {
            let (cpu, n, writers, wake) = {
                let mut b = self.books();
                // (Not under the lock: all others write on meanwhile, and lists are submitted.)
                while b.batch.is_full() && b.free.is_empty() {
                    drop(b);
                    let chunk = self.chunk()?;
                    self.at_once.fetch_add(1, Relaxed);
                    b = self.books();
                    b.free.push(chunk);
                }
                let b = &mut *b;
                if b.batch.is_full()
                    && let Some(chunk) = b.free.pop()
                {
                    b.batch.chunks.push(Arc::new(chunk));
                    b.batch.used = 0;
                }
                let batch = &mut b.batch;
                let (chunk, from) = (batch.chunks.len() - 1, batch.used);
                let n = (CHUNK - from).min(len - done);
                let behind = batch.lies_over(address + done, n);
                self.over.fetch_add(behind.into(), Relaxed);
                batch.pieces.push(Piece { to: to.clone(), at: at + done, chunk, from, len: n, behind });
                batch.used = (from + n).next_multiple_of(16);
                batch.bytes += n;
                full |= batch.bytes >= FULL;
                // (Under the lock: who takes the batch waits until these bytes are there.)
                batch.writers.fetch_add(1, Relaxed);
                (batch.chunks[chunk].cpu + from as usize, n, batch.writers.clone(), std::mem::take(&mut b.asleep))
            };
            if wake {
                self.some.notify_one();
            }
            // SAFETY: the caller's; `n` bytes of the chunk that are nobody else's. (Such memory is written past the caches: the fence has all of it
            // there before anybody hears of it.)
            unsafe {
                std::ptr::copy_nonoverlapping(from.add(done as usize), cpu as *mut u8, n as usize);
                std::arch::x86_64::_mm_sfence();
            }
            writers.fetch_sub(1, Release);
            done += n;
            self.pieces.fetch_add(1, Relaxed);
        }
        self.bytes.fetch_add(len, Relaxed);
        Ok(full)
    }

    fn chunk(&self) -> Result<Chunk, String> {
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: CHUNK,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
        let began = Instant::now();
        let mut buffer: Option<ID3D12Resource> = None;
        let mut cpu = std::ptr::null_mut();
        // SAFETY: a plain creation, mapped for as long as it lives.
        let buffer = unsafe {
            self.device
                .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut buffer)
                .map_err(err("memory for what the processor writes"))?;
            let buffer = buffer.ok_or("no memory for what the processor writes")?;
            buffer.Map(0, None, Some(&mut cpu)).map_err(err("its mapping"))?;
            buffer
        };
        self.longest.fetch_max(began.elapsed().as_micros() as u64, Relaxed);
        Ok(Chunk { buffer, cpu: cpu as usize })
    }

    fn list(&self) -> Result<List, String> {
        // SAFETY: plain creations. (Closed, as one that comes back is.)
        unsafe {
            let allocator: ID3D12CommandAllocator = self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_COPY).map_err(err("memory for a list of copies"))?;
            let list: ID3D12GraphicsCommandList7 =
                self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_COPY, &allocator, None).map_err(err("a list of copies"))?;
            list.Close().map_err(err("a list of copies"))?;
            Ok(List { allocator, list })
        }
    }

    fn done(&self) -> u64 {
        // SAFETY: a plain query. (A card that is gone says it is through with everything.)
        unsafe { self.fence.GetCompletedValue() }
    }

    /// What the card is through with is there for the next ones.
    fn land(&self, u: &mut Under) {
        let done = self.done();
        while u.sent.front().is_some_and(|s| s.value <= done)
            && let Some(s) = u.sent.pop_front()
        {
            u.bytes -= s.bytes;
            u.lists.push(s.list);
            let mut b = self.books();
            // (One that later copies lie in as well comes back with the last of them.)
            b.free.extend(s.chunks.into_iter().filter_map(Arc::into_inner));
            // (What is left over goes here, and not under the lock.)
            let more = b.free.len().saturating_sub(KEPT);
            let gone: Vec<Chunk> = b.free.drain(..more).collect();
            drop(b);
            drop(gone);
        }
    }

    /// Gives the queue what was written so far. `mapped` lets it wait for the memory behind the card's addresses.
    pub(super) fn send(&self, mapped: impl FnOnce(&ID3D12CommandQueue) -> Result<(), String>) -> Result<(), String> {
        let mut u = self.under();
        let batch = {
            let mut b = self.books();
            if b.batch.pieces.is_empty() {
                return Ok(());
            }
            b.batch.take()
        };
        while batch.writers.load(Acquire) != 0 {
            std::thread::yield_now();
        }
        // (Behind taking the batch: whoever wrote asked for that memory before.)
        mapped(&self.queue)?;
        self.land(&mut u);
        while u.bytes + batch.bytes > MOST
            && let Some(first) = u.sent.front().map(|s| s.value)
        {
            self.held_up.fetch_add(1, Relaxed);
            // SAFETY: our fence; without an event the call returns when it has come so far.
            unsafe { self.fence.SetEventOnCompletion(first, Default::default()) }.map_err(err("a wait for copies"))?;
            self.land(&mut u);
        }
        let l = u.lists.pop().map_or_else(|| self.list(), Ok)?;
        // SAFETY: a list the card is through with; places inside the callers' buffers and our own, all of which live until the card is through.
        unsafe {
            l.allocator.Reset().map_err(err("memory for a list of copies"))?;
            l.list.Reset(&l.allocator, None).map_err(err("a list of copies"))?;
            for p in &batch.pieces {
                if p.behind {
                    one_after_the_other(&l.list);
                }
                l.list.CopyBufferRegion(&p.to, p.at, &batch.chunks[p.chunk].buffer, p.from, p.len);
            }
            l.list.Close().map_err(err("a list of copies"))?;
            self.queue.ExecuteCommandLists(&[Some(l.list.cast().map_err(err("a list of copies"))?)]);
        }
        self.signal(&mut u)?;
        u.bytes += batch.bytes;
        let value = u.value;
        u.sent.push_back(Sent { value, bytes: batch.bytes, chunks: batch.chunks, list: l });
        Ok(())
    }

    fn signal(&self, u: &mut Under) -> Result<(), String> {
        u.value += 1;
        // SAFETY: our queue and fence.
        unsafe { self.queue.Signal(&self.fence, u.value) }.map_err(err("the copies' signal"))?;
        self.told.store(u.value, Release);
        Ok(())
    }

    /// Lists sent to `queue` from now on find all that was written before.
    pub(super) fn before(&self, queue: &ID3D12CommandQueue, mapped: impl FnOnce(&ID3D12CommandQueue) -> Result<(), String>) -> Result<bool, String> {
        self.send(mapped)?;
        let n = self.told.load(Acquire);
        if self.done() >= n {
            return Ok(false);
        }
        self.waits.fetch_add(1, Relaxed);
        // SAFETY: a queue of the same device; the signal for the value is on ours already.
        unsafe { queue.Wait(&self.fence, n) }.map_err(err("a wait for copies"))?;
        Ok(true)
    }

    /// The engine's processor says a word that a queue may wait for: `word` gets `value` when all that was written before is there. `Ok(false)`: it is
    /// there, and the caller can say it himself.
    pub(super) fn say(&self, word: &ID3D12Fence, value: u64, mapped: impl FnOnce(&ID3D12CommandQueue) -> Result<(), String>) -> Result<bool, String> {
        self.send(mapped)?;
        let mut u = self.under();
        if self.done() >= u.value {
            return Ok(false);
        }
        // SAFETY: our queue, and a fence of the same device that lives as long as the engine's words.
        unsafe { self.queue.Signal(word, value) }.map_err(err("a word behind copies"))?;
        // (Our own signal behind it: else the next word could be said by the processor, and be overtaken by this one.)
        self.signal(&mut u)?;
        Ok(true)
    }

    /// Sends what was written, a moment after the first of it, until the process ends.
    pub(super) fn work(&self, mapped: impl Fn(&ID3D12CommandQueue) -> Result<(), String>) {
        // (The pieces of memory first, while the game starts: whoever submits lists meanwhile sends what was written himself.)
        while self.books().free.len() < KEPT
            && let Ok(chunk) = self.chunk()
        {
            self.books().free.push(chunk);
        }
        loop {
            let mut b = self.books();
            while b.batch.pieces.is_empty() {
                b.asleep = true;
                b = self.some.wait(b).unwrap_or_else(|e| e.into_inner());
            }
            b.asleep = false;
            drop(b);
            std::thread::sleep(GATHER);
            if let Err(why) = self.send(&mapped) {
                // (The device is gone. Whoever submits lists says so.)
                tracing::warn!(why, "PC renderer: what the processor writes does not get to the card");
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }

    pub(super) fn line(&self) -> String {
        let n = |v: &AtomicU64| v.load(Relaxed);
        format!(
            "copies in place of Resizable BAR: {} with {} MiB in {} lists, {} over another; a queue waited for them {} times, a writer for the card {} times; {} pieces of memory made at once, \
             {:.1} ms the longest",
            n(&self.pieces),
            n(&self.bytes) >> 20,
            n(&self.told),
            n(&self.over),
            n(&self.waits),
            n(&self.held_up),
            n(&self.at_once),
            n(&self.longest) as f64 / 1000.0
        )
    }
}

/// What the list copies from now on lies over what it copied before.
fn one_after_the_other(list: &ID3D12GraphicsCommandList7) {
    let all = [D3D12_GLOBAL_BARRIER {
        SyncBefore: D3D12_BARRIER_SYNC_COPY,
        SyncAfter: D3D12_BARRIER_SYNC_COPY,
        AccessBefore: D3D12_BARRIER_ACCESS_COPY_DEST,
        AccessAfter: D3D12_BARRIER_ACCESS_COPY_DEST,
    }];
    let group = D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_GLOBAL,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: all.as_ptr() },
    };
    // SAFETY: one barrier, which lives for the call.
    unsafe { list.Barrier(&[group]) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::testgpu::Gpu;

    /// Many small batches share a piece of memory, and it comes back when the card is through with the last of them.
    #[test]
    fn small_batches_share_a_piece_of_memory() {
        let Some(gpu) = Gpu::get() else { return };
        let c = Carrier::new(&gpu.device).unwrap();
        let to = crate::render::testgpu::committed(&gpu.device, D3D12_HEAP_TYPE_DEFAULT, 2 * CHUNK, D3D12_RESOURCE_FLAG_NONE);
        let bytes: Vec<u8> = (0..CHUNK as usize / 2 + 1000).map(|n| (n * 7 >> 3) as u8).collect();
        // SAFETY: bytes of ours, and a buffer with room for them.
        let put = |at: u64, len: usize| unsafe { c.put(&to, at, 0x1000 + at, bytes[at as usize % 1000..].as_ptr(), len as u64) }.unwrap();
        for n in 0..50 {
            put(n * 1000, 1000);
            c.send(|_| Ok(())).unwrap();
        }
        assert_eq!(c.at_once.load(Relaxed), 1, "fifty batches in one");
        // Past its end: a second one.
        put(CHUNK, CHUNK as usize / 2);
        put(CHUNK + CHUNK / 2, CHUNK as usize / 2);
        c.send(|_| Ok(())).unwrap();
        assert_eq!(c.at_once.load(Relaxed), 2);
        // SAFETY: our fence.
        unsafe { c.fence.SetEventOnCompletion(c.told.load(Acquire), Default::default()) }.unwrap();
        c.land(&mut c.under());
        assert_eq!((c.books().free.len(), c.books().batch.chunks.len()), (1, 1), "the last is written on in");
        let there = gpu.read_buffer(&to, 0, 50_000);
        assert!(there.iter().enumerate().all(|(n, &b)| b == bytes[n % 1000]), "what was written is there");
    }

    #[test]
    fn what_lies_over_another_is_seen() {
        let mut b = Batch::default();
        // Beside each other, in any order: none waits for another.
        assert_eq!([(100, 50), (150, 10), (0, 100), (400, 8), (160, 240)].map(|(at, n)| b.lies_over(at, n)), [false; 5]);
        // The same place, the end of one, the beginning of one, all of several, and inside a long one.
        for (at, n) in [(100, 50), (149, 1), (90, 11), (0, 1000), (300, 4)] {
            let mut b = Batch::default();
            for (at, n) in [(100, 50), (200, 300)] {
                b.lies_over(at, n);
            }
            assert!(b.lies_over(at, n), "{at} {n}");
            // From then on it alone counts: those before it are over when it begins.
            assert_eq!(b.places.len(), 1);
            assert!(b.lies_over(at, 1) && !b.lies_over(5000, 1));
        }
    }
}
