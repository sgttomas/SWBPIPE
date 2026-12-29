//! Reserve each replacement while its predecessor is still live.
use std::io::{self, Write};
use swbpipe_project_store::{Lease, Memory, ProjectError};

pub(super) type Render<T = ()> = Result<T, ProjectError>;
pub(super) type Budget<'a> = Option<&'a dyn Memory>;

pub(super) fn too_large() -> ProjectError {
    ProjectError::Refused("The PDF buffer size is too large.".into())
}

pub(super) struct Buffer<T> {
    pub data: Vec<T>,
    // Why: The allocation must go away before another command can use its grant.
    _grant: Option<Box<dyn Lease>>,
}

impl<T> Buffer<T> {
    pub fn empty() -> Self {
        Self {
            data: Vec::new(),
            _grant: None,
        }
    }

    pub fn allocate(memory: Budget<'_>, what: &str, count: usize) -> Render<Self> {
        let size = count.checked_mul(size_of::<T>()).ok_or_else(too_large)?;
        if size > isize::MAX as usize {
            return Err(too_large());
        }
        let bytes = u64::try_from(size).map_err(|_| too_large())?;
        let grant = memory
            .map(|m| m.reserve(what, bytes))
            .transpose()
            .map_err(|reason| ProjectError::Memory {
                what: what.into(),
                bytes,
                reason,
            })?;
        let mut data = Vec::new();
        data.try_reserve_exact(count)
            .map_err(|error| ProjectError::Memory {
                what: what.into(),
                bytes,
                reason: error.to_string(),
            })?;
        Ok(Self {
            data,
            _grant: grant,
        })
    }

    pub fn room(&mut self, memory: Budget<'_>, what: &str, additional: usize) -> Render {
        let needed = self
            .data
            .len()
            .checked_add(additional)
            .ok_or_else(too_large)?;
        if needed > self.data.capacity() {
            let count = self
                .data
                .capacity()
                .checked_mul(2)
                .ok_or_else(too_large)?
                .max(needed)
                .max(8);
            let mut next = Self::allocate(memory, what, count)?;
            next.data.append(&mut self.data);
            *self = next;
        }
        Ok(())
    }
}

const CHUNK: usize = 16 * 1024;

/// The complete PDF, in order. Its chunks and their directory keep their
/// memory grants until the owner releases this value.
pub struct PreparedPdf {
    chunks: Buffer<Buffer<u8>>,
    len: usize,
}

impl PreparedPdf {
    pub(super) fn new() -> Self {
        Self {
            chunks: Buffer::empty(),
            len: 0,
        }
    }

    /// Size of the file, excluding unused capacity in the last chunk.
    pub fn byte_count(&self) -> usize {
        self.len
    }

    /// Borrow the exact bytes for a personal save without copying the report.
    pub fn chunks(&self) -> impl ExactSizeIterator<Item = &[u8]> {
        self.chunks.data.iter().map(|chunk| chunk.data.as_slice())
    }

    /// Write all chunks. The caller owns destination choice, flushing and cleanup.
    pub fn write_to(&self, destination: &mut dyn Write) -> io::Result<()> {
        for chunk in self.chunks() {
            destination.write_all(chunk)?;
        }
        Ok(())
    }

    pub(super) fn append(&mut self, memory: Budget<'_>, mut bytes: &[u8]) -> Render {
        let len = self.len.checked_add(bytes.len()).ok_or_else(too_large)?;
        while !bytes.is_empty() {
            if self.len.is_multiple_of(CHUNK) {
                self.chunks.room(memory, "PDF chunk directory", 1)?;
                self.chunks
                    .data
                    .push(Buffer::allocate(memory, "PDF output", CHUNK)?);
            }
            let n = bytes.len().min(CHUNK - self.len % CHUNK);
            let chunk = self.chunks.data.last_mut().unwrap();
            chunk.data.extend_from_slice(&bytes[..n]);
            bytes = &bytes[n..];
            self.len += n;
        }
        debug_assert_eq!(self.len, len);
        Ok(())
    }

    // Why: Only callers requiring the original Vec API need a second contiguous allocation.
    pub(super) fn into_vec(mut self, memory: Budget<'_>) -> Render<Vec<u8>> {
        if self.chunks.data.len() == 1 {
            return Ok(self.chunks.data.pop().unwrap().data);
        }
        let mut copy = Buffer::allocate(memory, "contiguous PDF", self.len)?;
        for chunk in self.chunks() {
            copy.data.extend_from_slice(chunk);
        }
        Ok(copy.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicU64, Ordering::SeqCst},
    };

    #[derive(Debug)]
    struct Held(Arc<AtomicU64>, u64);
    impl Lease for Held {
        fn shrink_to(&mut self, _: u64) {
            panic!("a new allocation needs a new grant")
        }
    }
    impl Drop for Held {
        fn drop(&mut self) {
            assert!(self.0.fetch_sub(self.1, SeqCst) >= self.1);
        }
    }
    #[derive(Default)]
    struct Pool {
        live: Arc<AtomicU64>,
        limit: AtomicU64,
    }
    impl Pool {
        fn used(&self) -> u64 {
            self.live.load(SeqCst)
        }
        fn allow(&self, n: usize) {
            self.limit.store(n as u64, SeqCst);
        }
    }
    impl Memory for Pool {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            if self.used() + bytes > self.limit.load(SeqCst) {
                return Err(format!("Denied {what}"));
            }
            self.live.fetch_add(bytes, SeqCst);
            Ok(Box::new(Held(self.live.clone(), bytes)))
        }
    }

    #[test]
    fn replacement_needs_both_grants_until_the_data_moves() {
        let pool = Pool::default();
        let mut offsets = Buffer::<usize>::empty();
        let word = size_of::<usize>();
        pool.allow(8 * word);
        offsets.room(Some(&pool), "PDF offsets", 8).unwrap();
        offsets.data.extend(0..8);
        pool.allow(24 * word - 1);
        assert!(offsets.room(Some(&pool), "PDF offsets", 1).is_err());
        assert_eq!(pool.used(), (8 * word) as u64);
        assert_eq!(offsets.data, Vec::from_iter(0..8));
        pool.allow(24 * word);
        offsets.room(Some(&pool), "PDF offsets", 1).unwrap();
        assert_eq!(pool.used(), (16 * word) as u64);
        assert_eq!(offsets.data, Vec::from_iter(0..8));
        assert!(
            offsets
                .room(Some(&pool), "PDF offsets", usize::MAX)
                .is_err()
        );
        assert!(Buffer::<usize>::allocate(Some(&pool), "PDF offsets", usize::MAX).is_err());
        drop(offsets);
        assert_eq!(pool.used(), 0);
    }

    #[test]
    fn chunk_tail_directory_and_legacy_copy_are_charged_together() {
        let pool = Pool::default();
        let mut pdf = PreparedPdf::new();
        let first = 8 * size_of::<Buffer<u8>>();
        pool.allow(8 * CHUNK + first);
        pdf.append(Some(&pool), &vec![1; 8 * CHUNK]).unwrap();
        assert_eq!(pool.used(), (8 * CHUNK + first) as u64);
        pool.allow(8 * CHUNK + 3 * first - 1);
        let denied = pdf.append(Some(&pool), &[2]);
        assert!(
            matches!(denied, Err(ProjectError::Memory { what, .. }) if what == "PDF chunk directory")
        );
        let retained = 9 * CHUNK + 2 * first;
        pool.allow(retained);
        pdf.append(Some(&pool), &[2]).unwrap();
        assert_eq!(pdf.chunks().len(), 9);
        assert_eq!(pdf.byte_count(), 8 * CHUNK + 1);
        assert_eq!(pool.used(), retained as u64);
        pool.allow(retained + pdf.byte_count() - 1);
        let denied = pdf.into_vec(Some(&pool));
        assert!(
            matches!(denied, Err(ProjectError::Memory { what, .. }) if what == "contiguous PDF")
        );
        assert_eq!(pool.used(), 0);
    }
}
