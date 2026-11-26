// Scratch repro (hunt worker): a truncate that lands inside flush's unlocked sync window
// is overwritten by the flush's stale watermark, leaving durable ahead of written.
// Not for commit.

use std::{
	path::Path,
	sync::{
		Mutex, OnceLock,
		atomic::{AtomicBool, Ordering},
	},
};

use reifydb_codec::log::{LogIndex, LogVersion, RecordKind, Term, record::Record};
use reifydb_runtime::{
	context::clock::{Clock, MockClock},
	io::fs::{
		Mkdir,
		memory::MemoryFs,
		testing::{FileId, SyncOutcome, TestingFs, TestingHooks},
	},
	sync::Arc,
};
use reifydb_store_log::{
	partition::{Config, Partition},
	writer::Writer,
};
use reifydb_value::{
	byte_size::ByteSize,
	value::{datetime::DateTime, duration::Duration},
};

const DIR: &str = "/log/p0";
const BASE: LogVersion = LogVersion::new(500);

fn record(offset: u64) -> Record {
	Record::new(
		LogVersion::new(BASE.as_u64() + offset),
		LogIndex::new(offset + 1),
		Term::new(1),
		DateTime::from_nanos(1000 + offset as i64),
		RecordKind::new(0),
		vec![0x10u8.wrapping_add(offset as u8); 40],
	)
}

struct TruncateDuringSync {
	writer: Mutex<OnceLock<Arc<Writer<TestingFs, Clock>>>>,
	armed: AtomicBool,
}

impl TestingHooks for TruncateDuringSync {
	fn on_sync(&self, _file: FileId) -> SyncOutcome {
		if self.armed.swap(false, Ordering::SeqCst) {
			let guard = self.writer.lock().unwrap();
			let writer = guard.get().expect("writer installed before arming");
			writer.truncate_from(LogIndex::new(2)).unwrap();
		}
		SyncOutcome::Honest
	}
}

#[test]
fn a_truncate_inside_the_flush_window_leaves_durable_ahead_of_written() {
	let hooks = Arc::new(TruncateDuringSync {
		writer: Mutex::new(OnceLock::new()),
		armed: AtomicBool::new(false),
	});
	let fs = TestingFs::new(MemoryFs::new(), hooks.clone());
	fs.mkdir(Path::new("/log")).unwrap();
	let partition = Partition::create(
		fs.clone(),
		Clock::Mock(MockClock::from_millis(1_000)),
		Path::new(DIR),
		Config {
			segment_bytes: ByteSize::from_bytes(4096),
			segment_age: Duration::from_seconds_const(60),
			index_interval: ByteSize::from_bytes(64),
		},
		BASE,
		LogIndex::new(1),
	)
	.unwrap();
	let writer = Arc::new(Writer::detached(fs.clone(), partition));
	hooks.writer.lock().unwrap().set(writer.clone()).ok().expect("install writer");

	for offset in 0..5 {
		writer.commit(&record(offset)).unwrap();
	}

	// The flush snapshots written = BASE+4, drops the lock, and syncs. The hook fires
	// inside that window and truncates everything past index 1 (version BASE). The flush
	// then re-locks and raises durable to its stale snapshot.
	hooks.armed.store(true, Ordering::SeqCst);
	writer.flush().unwrap();

	let (durable, written) = (writer.durable(), writer.written());
	println!("after race: durable={durable:?} written={written:?}");
	assert!(
		durable <= written,
		"durable {durable:?} passed written {written:?}: the log reports versions durable that it just truncated away"
	);
}
