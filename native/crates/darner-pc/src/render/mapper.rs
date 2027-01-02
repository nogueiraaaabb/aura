//! The queue that puts memory behind the card's addresses ([`Mapper`]).
//!
//! `UpdateTileMappings` is work of a queue, done some 0.1 ms after it was asked for. Nobody waits for it here: the processor writes through a
//! heap's own address, and what the card does at the new place stands in lists that are submitted later. So whoever submits lists lets their
//! queue wait on the card for what was mapped until then ([`Mapper::before`]), which as a rule is done long before.
//!
//! To ask the queue takes 20 to 40 microseconds, for one tile or for a hundred, and to be told when it is done as long again. When a street comes into sight
//! a thousand buffers do, all at once. So what is asked for is only written down ([`Mapper::map`]), and goes to the queue in one go: a moment later, by a
//! thread that does nothing else ([`Mapper::work`]). Whoever submits lists does not stand still for that thread: a queue may wait for a value of the fence
//! that nobody has asked for yet. So it only wakes the thread. (It did it itself before that, or stood behind the thread's calls. 7 of 100 long
//! frames on players' PCs had more than 5 ms in handing lists over, which was that and the driver's own call.)
//!
//! Windows takes no more than 128 changes of a queue's addresses that the card has not come to. Whoever brings one more stands still inside the call, and
//! holds the driver's lock meanwhile: lists, new memory and the picture for the window all stand behind it. A street that comes into sight brings many
//! hundreds. So they go in portions ([`PORTION`]), and the thread waits for the card with no lock in its hands ([`Mapper::makes_room`]).
use std::cmp::Reverse;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
use windows::core::Interface;

use super::carry::Carrier;
use crate::d3d::err;
use crate::engine::order::above_the_rest;

/// Tiles in a row: where they lie in the buffer, which of the heap's they are, and how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Row {
    pub(super) to: u32,
    pub(super) from: u32,
    pub(super) tiles: u32,
}

/// So long others may come with the first, before the thread goes to the queue with them, unless lists are submitted ([`Pending::wanted`]).
const GATHER: Duration = Duration::from_micros(200);

/// A row as it was asked for.
struct Asked {
    buffer: ID3D12Resource,
    heap: Option<ID3D12Heap>,
    row: Row,
}

/// So many rows go to the queue before it has a signal behind them.
const PORTION: usize = 24;
/// So many portions may be on their way: with the signals well below the 128 that Windows takes.
const ON_THE_WAY: u64 = 3;

/// What the queue has not been told yet.
struct Pending {
    rows: Vec<Asked>,
    /// The fence is given this behind them.
    value: u64,
    /// The thread that goes to the queue sleeps until somebody wakes it.
    asleep: bool,
    /// The card waits for them: the thread goes at once.
    wanted: bool,
}

/// See the module.
pub(crate) struct Mapper {
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    pending: Mutex<Pending>,
    /// There is something for the thread.
    some: Condvar,
    /// (One batch after the other, and the fence's values go up.) The rows since the last portion's signal.
    telling: Mutex<usize>,
    /// How many portions are through, and how many were sent.
    portions: ID3D12Fence,
    sent_portions: AtomicU64,
    /// How often the thread waited for the card so, and how long in all (microseconds).
    held: [AtomicU64; 2],
    /// Somebody is in [`Mapper::work`].
    works: AtomicBool,
    /// The last value the queue was asked for.
    told: AtomicU64,
    calls: AtomicU64,
    asked: AtomicU64,
    waits: AtomicU64,
    /// Who copies what the processor writes for the card, where it cannot write there itself.
    carrier: Option<Carrier>,
}

// SAFETY: D3D12 queues and fences are free-threaded.
unsafe impl Send for Mapper {}
// SAFETY: as above.
unsafe impl Sync for Mapper {}

/// The calls that come to the same as `rows` one after the other, each a buffer (by some number), a heap (0: none) and the row: of each place in a buffer
/// only what it shows in the end, and all of one buffer and one heap in one call. With each call the number of one of its rows.
fn calls(rows: &[(usize, usize, Row)]) -> Vec<(usize, Vec<Row>)> {
    // Tile by tile: the buffer, the place in it, which row it is of (the later first), and which of the heap's it is.
    let tiles_of = |(n, &(buffer, _, r)): (usize, &(usize, usize, Row))| (0..r.tiles).map(move |i| (buffer, r.to + i, Reverse(n), r.from + i));
    let mut tiles: Vec<_> = rows.iter().enumerate().flat_map(tiles_of).collect();
    tiles.sort_unstable();
    tiles.dedup_by_key(|t| (t.0, t.1));
    let heap = |t: &(usize, u32, Reverse<usize>, u32)| rows[t.2.0].1;
    // (Places stay in their order.)
    tiles.sort_by_key(|t| (t.0, heap(t)));
    let of_a_call = tiles.chunk_by(|a, b| a.0 == b.0 && heap(a) == heap(b));
    let whole = |some: &[(usize, u32, Reverse<usize>, u32)]| {
        let nothing = heap(&some[0]) == 0;
        let in_a_row = some.chunk_by(|a, b| a.1 + 1 == b.1 && (nothing || a.3 + 1 == b.3));
        (some[0].2.0, in_a_row.map(|r| Row { to: r[0].1, from: if nothing { 0 } else { r[0].3 }, tiles: r.len() as u32 }).collect())
    };
    of_a_call.map(whole).collect()
}

impl Mapper {
    pub(crate) fn new(device: &ID3D12Device) -> Result<Arc<Mapper>, String> {
        Mapper::made(device, None)
    }

    /// One that has what the processor writes copied to the card, too ([`Self::carry`]).
    pub(super) fn with_copies(device: &ID3D12Device) -> Result<Arc<Mapper>, String> {
        Mapper::made(device, Some(Carrier::new(device)?))
    }

    fn made(device: &ID3D12Device, carrier: Option<Carrier>) -> Result<Arc<Mapper>, String> {
        // SAFETY: plain creations.
        let (queue, fence) = unsafe {
            // (Before all others: lists stand still until it is through.)
            let desc = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_COPY, Priority: D3D12_COMMAND_QUEUE_PRIORITY_HIGH.0, ..Default::default() };
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&desc).map_err(err("the mapping queue"))?;
            (queue, device.CreateFence(0, D3D12_FENCE_FLAG_NONE).map_err(err("the mapping fence"))?)
        };
        // SAFETY: as above.
        let portions = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.map_err(err("the portions' fence"))?;
        let made = Arc::new(Mapper {
            queue,
            fence,
            pending: Mutex::new(Pending { rows: Vec::new(), value: 1, asleep: false, wanted: false }),
            some: Condvar::new(),
            telling: Mutex::new(0),
            portions,
            sent_portions: AtomicU64::new(0),
            held: Default::default(),
            works: AtomicBool::new(false),
            told: AtomicU64::new(0),
            calls: AtomicU64::new(0),
            asked: AtomicU64::new(0),
            waits: AtomicU64::new(0),
            carrier,
        });
        #[cfg(test)]
        tests::ALL.lock().unwrap_or_else(|e| e.into_inner()).push((Interface::as_raw(device) as usize, Arc::downgrade(&made)));
        Ok(made)
    }

    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Shows tiles of a heap in a reserved buffer, for lists that are submitted from now on. Without a heap nothing is there: it reads as noughts, and what
    /// is written there is lost.
    pub(super) fn map(&self, buffer: &ID3D12Resource, heap: Option<&ID3D12Heap>, rows: &[Row]) {
        if rows.is_empty() {
            return;
        }
        let mut p = self.pending();
        p.rows.extend(rows.iter().map(|&row| Asked { buffer: buffer.clone(), heap: heap.cloned(), row }));
        let asleep = std::mem::take(&mut p.asleep);
        drop(p);
        self.asked.fetch_add(rows.len() as u64, Relaxed);
        if asleep {
            self.some.notify_one();
        }
    }

    /// Everything mapped so far is so once the fence has come to this value ([`Self::done`]).
    pub(super) fn sent(&self) -> u64 {
        let p = self.pending();
        p.value - u64::from(p.rows.is_empty())
    }

    /// Tells the queue of what it does not know yet.
    pub(super) fn tell(&self) -> Result<(), String> {
        let mut since = self.telling.lock().unwrap_or_else(|e| e.into_inner());
        let (asked, value) = {
            let mut p = self.pending();
            if p.rows.is_empty() {
                return Ok(());
            }
            p.value += 1;
            p.wanted = false;
            (std::mem::take(&mut p.rows), p.value - 1)
        };
        let heap = |a: &Asked| a.heap.as_ref().map_or(0, |h| h.as_raw() as usize);
        let rows: Vec<_> = asked.iter().map(|a| (a.buffer.as_raw() as usize, heap(a), a.row)).collect();
        for (n, rows) in calls(&rows) {
            for rows in rows.chunks(PORTION) {
                if *since + rows.len() > PORTION {
                    self.makes_room()?;
                    *since = 0;
                }
                self.call(&asked[n].buffer, asked[n].heap.as_ref(), rows);
                *since += rows.len();
            }
        }
        // SAFETY: our queue and fence.
        let done = unsafe { self.queue.Signal(&self.fence, value) }.map_err(err("the mapping's signal"));
        self.told.store(value, Release);
        done
    }

    /// A portion ends here. Waits until few enough are on their way.
    fn makes_room(&self) -> Result<(), String> {
        let n = self.sent_portions.fetch_add(1, Relaxed) + 1;
        // SAFETY: our queue and fence; without an event the call returns when it has come so far.
        unsafe {
            self.queue.Signal(&self.portions, n).map_err(err("a portion's signal"))?;
            let through = n.saturating_sub(ON_THE_WAY);
            if self.portions.GetCompletedValue() < through {
                let began = std::time::Instant::now();
                self.portions.SetEventOnCompletion(through, Default::default()).map_err(err("a wait for a portion"))?;
                self.held[0].fetch_add(1, Relaxed);
                self.held[1].fetch_add(began.elapsed().as_micros() as u64, Relaxed);
            }
        }
        Ok(())
    }

    fn call(&self, buffer: &ID3D12Resource, heap: Option<&ID3D12Heap>, rows: &[Row]) {
        let starts: Vec<_> = rows.iter().map(|r| D3D12_TILED_RESOURCE_COORDINATE { X: r.to, ..Default::default() }).collect();
        let sizes: Vec<_> = rows.iter().map(|r| D3D12_TILE_REGION_SIZE { NumTiles: r.tiles, ..Default::default() }).collect();
        let (from, tiles): (Vec<u32>, Vec<u32>) = rows.iter().map(|r| (r.from, r.tiles)).unzip();
        let (nothing, all) = (D3D12_TILE_RANGE_FLAG_NULL, tiles.iter().sum::<u32>());
        let (ranges, flags, from, tiles) = match heap {
            Some(_) => (rows.len() as u32, None, Some(from.as_ptr()), tiles.as_ptr()),
            None => (1, Some(&raw const nothing), None, &raw const all),
        };
        // SAFETY: tiles inside the caller's buffer and heap; the arrays live for the call and are as long as it is told.
        unsafe {
            self.queue.UpdateTileMappings(
                buffer,
                rows.len() as u32,
                Some(starts.as_ptr()),
                Some(sizes.as_ptr()),
                heap,
                ranges,
                flags,
                from,
                Some(tiles),
                D3D12_TILE_MAPPING_FLAG_NONE,
            );
        }
        self.calls.fetch_add(1, Relaxed);
    }

    /// Goes to the queue with what is asked for, a moment after the first, until the process ends. (Where nobody is in here that happens when lists are
    /// submitted.)
    pub(crate) fn work(&self) {
        /// (Whoever submits lists does it again if the thread ends after all.)
        struct Works<'a>(&'a AtomicBool);
        impl Drop for Works<'_> {
            fn drop(&mut self) {
                self.0.store(false, Release);
            }
        }
        // SAFETY: this thread. (The card stands still for what it does, and that is short: it goes before the engine's threads, which spin.)
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), above_the_rest()) };
        self.works.store(true, Release);
        let _works = Works(&self.works);
        loop {
            let mut p = self.pending();
            while p.rows.is_empty() {
                p.asleep = true;
                p = self.some.wait(p).unwrap_or_else(|e| e.into_inner());
            }
            p.asleep = false;
            drop(self.some.wait_timeout_while(p, GATHER, |p| !p.wanted).unwrap_or_else(|e| e.into_inner()));
            if let Err(why) = self.tell() {
                // (The device is gone. Whoever submits lists says so.)
                tracing::warn!(why, "PC renderer: no memory is put behind the card's addresses");
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }

    /// How far the card is. (One that is gone says it is through with everything.)
    pub(super) fn done(&self) -> u64 {
        // SAFETY: a plain query.
        unsafe { self.fence.GetCompletedValue() }
    }

    /// Waits until everything asked for so far is done: before a buffer or a heap of it goes.
    pub(super) fn settle(&self) {
        let _ = self.tell();
        let n = self.told.load(Acquire);
        if self.done() < n {
            // SAFETY: our fence; without an event the call returns when it has come so far.
            let _ = unsafe { self.fence.SetEventOnCompletion(n, Default::default()) };
        }
    }

    /// The fence's value behind all that was asked for before, which is on its way to the queue.
    fn hurried(&self) -> Result<u64, String> {
        if !self.works.load(Acquire) {
            self.tell()?;
            return Ok(self.told.load(Acquire));
        }
        let mut p = self.pending();
        if p.rows.is_empty() {
            return Ok(p.value - 1);
        }
        // (Awake it may be in its moment, or on its way with those before.)
        let first = !std::mem::replace(&mut p.wanted, true);
        p.asleep = false;
        let n = p.value;
        drop(p);
        if first {
            self.some.notify_one();
        }
        Ok(n)
    }

    /// Lists sent to `queue` from now on find all memory that was asked for before, and in it what the processor wrote. `Ok(true)`: the queue has to wait
    /// for that.
    pub(crate) fn before(&self, queue: &ID3D12CommandQueue) -> Result<bool, String> {
        let copies = match &self.carrier {
            Some(c) => c.before(queue, |own| self.mapped(own).map(drop))?,
            None => false,
        };
        Ok(self.mapped(queue)? || copies)
    }

    /// The bytes at `from` are copied to byte `at` of `to`, which is title address `address`: lists that are submitted from now on find them there.
    ///
    /// # Safety
    /// `from` is readable for `len` bytes, and `to` has memory behind as many from `at` on, or was asked for it.
    pub(super) unsafe fn carry(&self, to: &ID3D12Resource, at: u64, address: u64, from: *const u8, len: u64) -> Result<(), String> {
        let c = self.carrier.as_ref().ok_or("nobody copies what the processor writes")?;
        // SAFETY: the caller's.
        if unsafe { c.put(to, at, address, from, len) }? {
            c.send(|own| self.mapped(own).map(drop))?;
        }
        Ok(())
    }

    /// The engine's processor says a word: `true` if it gets its value from the card, behind what is on its way there.
    pub(super) fn says(&self, word: &ID3D12Fence, value: u64) -> bool {
        // (If that fails the device is gone, and the next call says it.)
        self.carrier.as_ref().is_some_and(|c| c.say(word, value, |own| self.mapped(own).map(drop)).unwrap_or(false))
    }

    /// Sends such copies a moment after they were asked for, until the process ends. (At once back where there are none.)
    pub(crate) fn work_copies(&self) {
        if let Some(c) = &self.carrier {
            c.work(|own| self.mapped(own).map(drop));
        }
    }

    /// Lets `queue` wait for the memory alone.
    fn mapped(&self, queue: &ID3D12CommandQueue) -> Result<bool, String> {
        let n = self.hurried()?;
        if self.done() >= n {
            return Ok(false);
        }
        self.waits.fetch_add(1, Relaxed);
        // SAFETY: a queue of the same device; the signal for the value is on ours already, or the thread that puts it there is on its way. (A device that
        // is gone lets nobody wait.)
        unsafe { queue.Wait(&self.fence, n) }.map_err(err("a wait for mappings"))?;
        Ok(true)
    }

    pub(crate) fn line(&self) -> String {
        let n = |v: &AtomicU64| v.load(Relaxed);
        format!("mappings: {} rows in {} calls behind {} signals; a queue waited for them {} times; {} portions, {} waits for room, {} ms", n(&self.asked), n(&self.calls), n(&self.told), n(&self.waits), n(&self.sent_portions), n(&self.held[0]), n(&self.held[1]) / 1000)
            + &self.carrier.as_ref().map_or(String::new(), |c| format!("; {}", c.line()))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Weak;

    use super::super::space::buffer_desc;
    use super::super::testgpu::Gpu;
    use super::*;

    /// Every mapper there is, with its device.
    pub(super) static ALL: Mutex<Vec<(usize, Weak<Mapper>)>> = Mutex::new(Vec::new());

    /// The tests' lists run on queues of their own. Those wait for the mappers of their device, as the renderer's do for theirs.
    pub(in super::super) fn before(device: &ID3D12Device, queue: &ID3D12CommandQueue) {
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(_, m)| m.strong_count() > 0);
        for m in all.iter().filter(|(d, _)| *d == device.as_raw() as usize).filter_map(|(_, m)| m.upgrade()) {
            m.before(queue).expect("a wait");
        }
    }

    #[test]
    fn many_rows_become_few_calls() {
        let row = |to, from, tiles| Row { to, from, tiles };
        // Two buffers, three heaps. Neighbours become one row, however they were asked for.
        let asked = [(1, 7, row(5, 30, 1)), (1, 8, row(9, 0, 1)), (2, 7, row(5, 1, 1)), (1, 7, row(4, 29, 1)), (1, 7, row(6, 31, 2)), (1, 7, row(20, 3, 1))];
        assert_eq!(calls(&asked), [(3, vec![row(4, 29, 4), row(20, 3, 1)]), (1, vec![row(9, 0, 1)]), (2, vec![row(5, 1, 1)])]);
        // The last word on a place counts, also where it is in the middle of a row, and that nothing is there.
        let asked = [(1, 7, row(10, 0, 8)), (1, 0, row(12, 0, 3)), (1, 9, row(13, 5, 1)), (1, 0, row(17, 0, 1)), (1, 0, row(18, 0, 1))];
        let told = [(1, vec![row(12, 0, 1), row(14, 0, 1), row(17, 0, 2)]), (0, vec![row(10, 0, 2), row(15, 5, 2)]), (2, vec![row(13, 5, 1)])];
        assert_eq!(calls(&asked), told);
        assert!(calls(&[]).is_empty());
    }

    #[test]
    fn many_rows_at_once_lie_where_they_should_and_go_again() {
        const TILE: u64 = 65536;
        let Some(gpu) = Gpu::get() else { return };
        let m = Mapper::new(&gpu.device).expect("a mapper");
        // SAFETY: plain creations.
        let (buffer, heap) = unsafe {
            let mut buffer: Option<ID3D12Resource> = None;
            gpu.device.CreateReservedResource(&buffer_desc(64 * TILE, D3D12_RESOURCE_FLAG_NONE), D3D12_RESOURCE_STATE_COMMON, None, &mut buffer).unwrap();
            let desc = D3D12_HEAP_DESC {
                SizeInBytes: 16 * TILE,
                Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
                ..Default::default()
            };
            let mut heap: Option<ID3D12Heap> = None;
            gpu.device.CreateHeap(&desc, &mut heap).unwrap();
            (buffer.unwrap(), heap.unwrap())
        };
        assert_eq!((m.sent(), m.done()), (0, 0), "nothing was mapped so far");
        // Tiles 0..3 at 40, 8 and 9 at 2, and tile 1 a second time at 63.
        let row = |to, from, tiles| Row { to, from, tiles };
        m.map(&buffer, Some(&heap), &[row(40, 0, 3), row(2, 8, 2), row(63, 1, 1)]);
        let n = m.sent();
        assert_eq!((n, m.done(), m.told.load(Relaxed)), (1, 0, 0), "it is only written down");
        for (tile, byte) in [(40u64, 1u8), (41, 2), (42, 3), (2, 4), (3, 5)] {
            gpu.write_buffer(&buffer, tile * TILE + 100, &[byte; 4]);
        }
        assert!(m.done() >= n && m.sent() == n, "lists have run since");
        let seen = |tile: u64| gpu.read_buffer(&buffer, tile * TILE + 100, 4)[0];
        assert_eq!([40, 41, 42, 2, 3, 63, 0].map(seen), [1, 2, 3, 4, 5, 2, 0]);
        m.map(&buffer, None, &[row(41, 0, 2), row(2, 0, 1)]);
        assert!(m.sent() > n);
        assert_eq!([40, 41, 42, 2, 3, 63].map(seen), [1, 0, 0, 0, 5, 2]);
        // In one go what counts is what was asked for last: 41 shows the fourth tile and 40 nothing. And `settle` goes to the queue itself.
        m.map(&buffer, Some(&heap), &[row(41, 1, 1), row(40, 1, 1)]);
        m.map(&buffer, None, &[row(40, 0, 2)]);
        m.map(&buffer, Some(&heap), &[row(41, 9, 1)]);
        let (n, before) = (m.sent(), m.calls.load(Relaxed));
        m.settle();
        assert_eq!((m.done(), m.sent(), m.calls.load(Relaxed) - before), (n, n, 2));
        assert_eq!([40, 41, 3].map(seen), [0, 5, 5]);
        // Far more than Windows takes at once: nobody stands still for good, and all of it lies where it should.
        let many: Vec<_> = (0..1500).map(|i| row(30 + i % 6 * 2, i % 5, 1)).collect();
        many.chunks(300).for_each(|rows| {
            rows.iter().for_each(|r| m.map(&buffer, Some(&heap), &[*r]));
            m.settle();
        });
        m.map(&buffer, Some(&heap), &(0..8).map(|i| row(30 + i * 2, i % 2, 1)).collect::<Vec<_>>());
        for turn in 0..60 {
            m.map(&buffer, Some(&heap), &(0..8).map(|i| row(30 + i * 2, (i + turn) % 2, 1)).collect::<Vec<_>>());
            m.tell().expect("the queue");
        }
        m.settle();
        assert!(m.sent_portions.load(Relaxed) >= 15 && m.done() == m.sent());
        // (Turn 59: tile 1 at 30 and 34, which has 2 in it as 41 once showed, and tile 0 at 32.)
        assert_eq!([30, 32, 34].map(seen), [2, 1, 2]);
        // A thread that does nothing else takes it there soon.
        let worker = m.clone();
        std::thread::spawn(move || worker.work());
        for tile in 0..20 {
            m.map(&buffer, Some(&heap), &[row(10, tile % 4, 1)]);
            let (n, since) = (m.sent(), std::time::Instant::now());
            while m.done() < n {
                assert!(since.elapsed() < Duration::from_secs(5), "nobody went");
                std::thread::yield_now();
            }
        }
        // While it goes, lists are submitted without standing behind it, and find what they should. (All of it, whether it was told already or not.)
        assert!(m.works.load(Relaxed));
        for turn in 0..50u32 {
            let telling = m.telling.lock().unwrap();
            m.map(&buffer, Some(&heap), &[row(10, turn % 4, 1)]);
            let n = m.sent();
            m.before(&gpu.queue).expect("a wait");
            assert!(m.sent() == n && m.done() < n, "nobody could go to the queue");
            drop(telling);
            gpu.write_buffer(&buffer, 10 * TILE + 200, &[turn as u8 + 1; 4]);
            assert!(m.done() >= n);
            m.map(&buffer, Some(&heap), &[row(11, turn % 4, 1)]);
            assert_eq!(gpu.read_buffer(&buffer, 11 * TILE + 200, 4)[0], turn as u8 + 1);
        }
        println!("{}", m.line());
        let said = gpu.complaints();
        assert!(said.is_empty(), "{said:?}");
    }
}
