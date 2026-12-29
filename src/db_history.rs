//! Per-field input history for the database connection form. Persisted as
//! JSON at `$HOME/.frms/db_history.json` so previously typed hosts, ports,
//! databases, users, and Cloud SQL instance names survive across restarts and
//! show up as a dropdown under each field. Passwords are intentionally not
//! stored.

use std::path::PathBuf;

use serde_json::{json, Value};

const MAX_PER_FIELD: usize = 20;

#[derive(Debug, Clone, Default)]
pub struct DbHistory {
    pub host:     Vec<String>,
    pub port:     Vec<String>,
    pub database: Vec<String>,
    pub user:     Vec<String>,
    /// The three segments of the Cloud SQL instance connection name, each with
    /// its own dropdown. Kept apart (rather than as whole `project:region:instance`
    /// strings) so each box suggests only values that belong in it.
    pub project:  Vec<String>,
    pub region:   Vec<String>,
    pub instance: Vec<String>,
}

fn history_path() -> Option<PathBuf> {
    Some(crate::port::dirs::config()?.join("db_history.json"))
}

impl DbHistory {
    pub fn load() -> Self {
        let Some(path)  = history_path()                 else { return Self::default(); };
        let Ok(bytes)   = std::fs::read(&path)           else { return Self::default(); };
        let Ok(v)       = serde_json::from_slice::<Value>(&bytes) else { return Self::default(); };
        Self::from_value(&v)
    }

    /// Build the history from already-parsed JSON. Split out from [`load`] so
    /// the segment migration can be tested without touching `$HOME/.frms`.
    fn from_value(v: &Value) -> Self {
        let (project, region, instance) = cloud_sql_segments(v);
        Self {
            host:     read_list(v, "host"),
            port:     read_list(v, "port"),
            database: read_list(v, "database"),
            user:     read_list(v, "user"),
            project,
            region,
            instance,
        }
    }

    pub fn save(&self) {
        let Some(path) = history_path() else { return; };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let v = json!({
            "host":     self.host,
            "port":     self.port,
            "database": self.database,
            "user":     self.user,
            "project":  self.project,
            "region":   self.region,
            "instance": self.instance,
        });
        if let Ok(bytes) = serde_json::to_vec_pretty(&v) {
            let _ = std::fs::write(&path, bytes);
        }
    }

    /// Promote the given values to the front of their respective histories.
    /// Empty values are skipped; duplicates are moved rather than repeated.
    #[allow(clippy::too_many_arguments)]
    pub fn commit(
        &mut self,
        host: &str,
        port: &str,
        database: &str,
        user: &str,
        project: &str,
        region: &str,
        instance: &str,
    ) {
        push_front_unique(&mut self.host,     host);
        push_front_unique(&mut self.port,     port);
        push_front_unique(&mut self.database, database);
        push_front_unique(&mut self.user,     user);
        push_front_unique(&mut self.project,  project);
        push_front_unique(&mut self.region,   region);
        push_front_unique(&mut self.instance, instance);
    }
}

fn read_list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn push_front_unique(vec: &mut Vec<String>, value: &str) {
    let v = value.trim();
    if v.is_empty() { return; }
    vec.retain(|x| x != v);
    vec.insert(0, v.to_string());
    vec.truncate(MAX_PER_FIELD);
}

/// Append a value if it isn't already present, keeping existing order — used
/// when migrating stored history, where the list is already most-recent-first
/// and should stay that way.
fn push_back_unique(vec: &mut Vec<String>, value: &str) {
    let v = value.trim();
    if v.is_empty() || vec.iter().any(|x| x == v) { return; }
    vec.push(v.to_string());
}

/// The three Cloud SQL segment lists, with legacy data healed.
///
/// "instance" historically held whole `project:region:instance` strings. Any
/// that still do are split so each segment lands under its own field; values
/// that are already bare segments pass through. The healed lists are written
/// back on the next commit, so a given stored entry is migrated at most once.
fn cloud_sql_segments(v: &Value) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut project  = read_list(v, "project");
    let mut region   = read_list(v, "region");
    let mut instance = Vec::new();

    for entry in read_list(v, "instance") {
        let parts: Vec<&str> = entry.split(':').map(str::trim).collect();
        if parts.len() == 3 && parts.iter().all(|p| !p.is_empty()) {
            push_back_unique(&mut project,  parts[0]);
            push_back_unique(&mut region,   parts[1]);
            push_back_unique(&mut instance, parts[2]);
        } else {
            push_back_unique(&mut instance, &entry);
        }
    }
    for list in [&mut project, &mut region, &mut instance] {
        list.truncate(MAX_PER_FIELD);
    }
    (project, region, instance)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn legacy_full_instance_names_split_across_the_three_fields() {
        let h = DbHistory::from_value(&json!({
            "instance": ["proj-a:us-central1:inst-1", "proj-b:europe-west2:inst-2"],
        }));
        assert_eq!(h.project,  ["proj-a", "proj-b"]);
        assert_eq!(h.region,   ["us-central1", "europe-west2"]);
        assert_eq!(h.instance, ["inst-1", "inst-2"]);
    }

    #[test]
    fn new_segment_lists_are_kept_and_legacy_names_appended() {
        // Already-migrated segment lists coexist with a leftover full name;
        // the full name's parts are appended without duplicating.
        let h = DbHistory::from_value(&json!({
            "project":  ["proj-a"],
            "region":   ["us-central1"],
            "instance": ["proj-a:us-central1:inst-1", "bare-instance"],
        }));
        assert_eq!(h.project,  ["proj-a"]);          // not duplicated
        assert_eq!(h.region,   ["us-central1"]);     // not duplicated
        assert_eq!(h.instance, ["inst-1", "bare-instance"]);
    }
}
