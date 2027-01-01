//! A model state is the model's canonical bytes under their own hash, kept once.
use crate::{
    ProjectError, Store,
    digests::Stream,
    format::{nameable, shown},
    memory::{self, Lease, Memory, Weight},
    model_document_shape::FileModel,
};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use swbpipe_model_records::model::Model;

pub(crate) fn now() -> Result<String, ProjectError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ProjectError::Refused("The clock is set before 1970.".into()))?;
    Ok(utc(elapsed.as_millis() as i64))
}

fn utc(milliseconds: i64) -> String {
    let (days, rest) = (
        milliseconds.div_euclid(86_400_000),
        milliseconds.rem_euclid(86_400_000),
    );
    let (year, month, day) = civil_from_days(days);
    let seconds = rest / 1000;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        rest % 1000
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub(crate) fn save_digest(id: i64, state: &str, recorded: &str) -> String {
    let mut stream = Stream::default();
    stream.whole(id);
    stream.text(state.as_bytes());
    stream.text(recorded.as_bytes());
    stream.finish()
}

// Why: The state's hash covers its model. This covers the time the history shows for it.
pub(crate) fn state_digest(hash: &str, recorded: &str) -> String {
    let mut stream = Stream::default();
    stream.text(hash.as_bytes());
    stream.text(recorded.as_bytes());
    stream.finish()
}

pub(crate) fn check_save(
    state: &str,
    (id, recorded, digest): (i64, String, String),
) -> Result<String, ProjectError> {
    if save_digest(id, state, &recorded) == digest {
        return Ok(recorded);
    }
    Err(ProjectError::Damaged(format!(
        "The record of save {id} is not the one made, so it cannot tell which model was open."
    )))
}

impl Store {
    pub(crate) fn open_state(&self) -> Result<i64, ProjectError> {
        // Why: Filtering damaged saves could silently open an older model.
        // Why: The integer reader reports a wrong storage class without needing the text or blob itself.
        let (id, state, recorded, digest): (i64, i64, Option<String>, Option<String>) = self
            .link
            .query_row(
                "SELECT id, CASE typeof(state) WHEN 'text' THEN '' WHEN 'blob' THEN x'' ELSE state END AS state,
                        CASE WHEN octet_length(recorded) <= 64 THEN recorded END AS recorded,
                        CASE WHEN octet_length(digest) <= 64 THEN digest END AS digest
                 FROM saved.save ORDER BY id DESC LIMIT 1",
                [],
                |row| row.try_into(),
            )
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("It names no open model.".into()))?;
        // Why: The opening grant covers a 64-byte hex hash and the shorter UTC time before the model is priced.
        let hash: Option<String> = self
            .link
            .query_row(
                "SELECT CASE WHEN octet_length(hash) <= 64 THEN hash END AS hash FROM saved.state WHERE id = ?1",
                [state],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("It names a model state it does not hold.".into()))?;
        let (Some(recorded), Some(digest), Some(hash)) = (recorded, digest, hash) else {
            return Err(ProjectError::Damaged(format!(
                "The time or a hash of save {id} is too long."
            )));
        };
        check_save(&hash, (id, recorded, digest))?;
        Ok(state)
    }

    pub(crate) fn state_row(&self, hash: &str) -> Result<Option<i64>, ProjectError> {
        if !nameable(hash) {
            return Ok(None);
        }
        Ok(self.find("state", "hash", hash)?.map(|(_, id)| id))
    }

    pub(crate) fn state_known(&self, hash: &str) -> Result<i64, ProjectError> {
        self.state_row(hash)?.ok_or_else(|| {
            ProjectError::Refused(format!("The history has no model state {}.", shown(hash)))
        })
    }

    /// Add the model to the history. The same model is always the same state.
    pub(crate) fn record_state(
        &mut self,
        model: &impl FileModel,
        memory: &dyn Memory,
    ) -> Result<String, ProjectError> {
        let hash = model.state_id();
        if self.state_row(&hash)?.is_some() {
            return Ok(hash);
        }
        let bytes = model.stored().len() as u64;
        // Why: The unsaved copy stays in memory until the person saves.
        let most = memory::text(bytes).saturating_add(memory::FIXED);
        let lease = self.grant(memory, "a model state", most)?;
        let before = self.added_bytes()?;
        let act = self.link.unchecked_transaction()?;
        self.insert_state(model, &hash, &now()?)?;
        // Why: A save uses this state next. Returning spare memory can change its source.
        let added = self.added_bytes()?.saturating_sub(before);
        let held = Self::shrink(lease, added);
        self.trusted()?;
        act.commit()?;
        self.held.extend(held);
        Ok(hash)
    }

    pub(crate) fn insert_state(
        &self,
        model: &impl FileModel,
        hash: &str,
        recorded: &str,
    ) -> Result<i64, ProjectError> {
        let packed = memory::pack(model.stored().as_bytes());
        let id = self.next("state")?;
        self.link.execute(
            "INSERT INTO main.state VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                hash,
                recorded,
                model.stored().len() as u64,
                Weight::of(model.stored().as_bytes()).price(),
                packed,
                state_digest(hash, recorded)
            ],
        )?;
        Ok(id)
    }

    /// Read the model a state holds and check it against the state's hash.
    pub(crate) fn model(
        &self,
        hash: &str,
        memory: &dyn Memory,
    ) -> Result<(Model, Box<dyn Lease>), ProjectError> {
        let id = self.state_known(hash)?;
        let sizes = self.measure_model_sizes(id, memory, "a model")?;
        self.load_model(id, sizes, memory, false)
    }

    // Why: Pricing precedes the grant. Only the subsequent model check needs the hash.
    fn model_sizes(&self, id: i64) -> Result<(u64, u64, u64), ProjectError> {
        let database = self.holder("state", id);
        // Why: The sizes set the model grant. Preserve numeric values and reject other types without copying them.
        self.link
            .prepare_cached(&format!(
                "SELECT CASE typeof(bytes) WHEN 'text' THEN '' WHEN 'blob' THEN x'' ELSE bytes END AS bytes,
                        CASE typeof(weight) WHEN 'text' THEN '' WHEN 'blob' THEN x'' ELSE weight END AS weight,
                        octet_length(model) FROM {database}.state WHERE id = ?1"
            ))?
            .query_row([id], |row| row.try_into())
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("The model's state is missing.".into()))
    }

    fn model_text(&self, id: i64, bytes: u64) -> Result<String, ProjectError> {
        let database = self.holder("state", id);
        let packed: Vec<u8> = self
            .link
            .prepare_cached(&format!("SELECT model FROM {database}.state WHERE id = ?1"))?
            .query_row([id], |row| row.get(0))?;
        memory::unpack(&packed, bytes)
    }

    fn measure_model_sizes(
        &self,
        id: i64,
        memory: &dyn Memory,
        what: &str,
    ) -> Result<(u64, u64, u64), ProjectError> {
        // Why: Reaching the model size past an oversized field can fill the page cache before the read is priced.
        let database = self.holder("state", id);
        let needs_cache: bool = self
            .link
            .query_row(
                &format!(
                    "SELECT octet_length(hash) > 64 OR octet_length(recorded) > 64
                         OR typeof(bytes) != 'integer' OR typeof(weight) != 'integer'
                     FROM {database}.state WHERE id = ?1"
                ),
                [id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("The model's state is missing.".into()))?;
        if !needs_cache {
            return self.model_sizes(id);
        }
        let measuring = self.grant(memory, what, memory::FIXED)?;
        let sizes = self.model_sizes(id);
        drop(measuring);
        self.trusted()?;
        sizes
    }

    pub(crate) fn model_text_price(
        &self,
        id: i64,
        memory: &dyn Memory,
    ) -> Result<u64, ProjectError> {
        let (bytes, _, packed) = self.measure_model_sizes(id, memory, "checking a solve")?;
        Ok(memory::text(bytes).saturating_add(memory::text(packed)))
    }

    // Why: The hash is of the stored text, so the model need not be built to check it.
    pub(crate) fn check_model_text(&self, id: i64) -> Result<String, ProjectError> {
        let (bytes, weight, _) = self.model_sizes(id)?;
        let hash = self.state_hash(id)?;
        let text = self.model_text(id, bytes)?;
        let whole = format!("{:x}", Sha256::digest(&text)) == hash;
        if whole && Weight::of(text.as_bytes()).price() == weight {
            return Ok(hash);
        }
        Err(ProjectError::Damaged(format!(
            "The model of state {hash} is not the one recorded."
        )))
    }

    pub(crate) fn model_row<M: FileModel>(
        &self,
        id: i64,
        memory: &dyn Memory,
    ) -> Result<(M, Box<dyn Lease>), ProjectError> {
        // Why: Opening the file already holds the grant for measuring this row.
        self.load_model(id, self.model_sizes(id)?, memory, false)
    }

    pub(crate) fn model_for_reading(
        &self,
        state: &str,
        memory: &dyn Memory,
    ) -> Result<(Model, Box<dyn Lease>), ProjectError> {
        let id = self.state_known(state)?;
        let sizes = self.measure_model_sizes(id, memory, "a model")?;
        self.load_model(id, sizes, memory, true)
    }

    fn load_model<M: FileModel>(
        &self,
        id: i64,
        (bytes, weight, packed): (u64, u64, u64),
        memory: &dyn Memory,
        beside_reader: bool,
    ) -> Result<(M, Box<dyn Lease>), ProjectError> {
        let needed = [weight, bytes, memory::text(packed), memory::FIXED]
            .into_iter()
            .fold(0, u64::saturating_add);
        let mut held = self.grant(memory, "a model", needed)?;
        let hash = self.state_hash(id)?;
        let text = self.model_text(id, bytes)?;
        if Weight::of(text.as_bytes()).price() > weight {
            return Err(ProjectError::Damaged(
                "A model needs more memory than its state gives.".into(),
            ));
        }
        let model = M::parse(&text).map_err(|error| match error {
            crate::FileError::Invalid(issues) => ProjectError::Invalid(issues),
            other => ProjectError::File(other),
        })?;
        if model.stored() != text || model.state_id() != hash {
            return Err(ProjectError::Damaged(format!(
                "The model of state {hash} is not the one recorded."
            )));
        }
        // Why: Once the model is checked, a simultaneous reading already holds both caches of this connection.
        if beside_reader {
            held.shrink_to(needed - 2 * crate::format::CACHE_BYTES);
            self.trusted()?;
        }
        Ok((model, held))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_times_follow_the_calendar_across_leap_days_and_centuries() {
        for (milliseconds, expected) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_399_999, "2000-02-28T23:59:59.999Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (4_107_542_400_000, "2100-03-01T00:00:00.000Z"),
            (-1, "1969-12-31T23:59:59.999Z"),
        ] {
            assert_eq!(utc(milliseconds), expected);
        }
    }
}
