//! The golden per-step trace (`docs/conformance.md`): a port of
//! `src/grue/test/trace.py`. Every line is one canonical JSON object; the
//! bytes must equal what Python writes.

use grue::{ActionResult, Json, Runtime, canonical_json, dump_state, encode_value};
use sha2::{Digest, Sha256};

/// The JSON of every observable field of an [`ActionResult`].
#[must_use]
pub fn encode_result(result: &ActionResult, rt: &Runtime) -> Json {
    let names = rt.names();
    let text = |a: &grue::Action| Json::Str(a.text(names));
    Json::Obj(vec![
        ("outcome".into(), Json::str(result.outcome.as_str())),
        (
            "reason".into(),
            result.reason.as_deref().map_or(Json::Null, Json::str),
        ),
        (
            "error".into(),
            result
                .error_kind
                .map_or(Json::Null, |k| Json::str(k.as_str())),
        ),
        (
            "context".into(),
            Json::Arr(
                result
                    .context
                    .iter()
                    .map(|(k, v)| Json::Arr(vec![Json::str(k), encode_value(v, names)]))
                    .collect(),
            ),
        ),
        (
            "output".into(),
            Json::Arr(
                result
                    .output
                    .iter()
                    .map(|o| {
                        Json::Obj(vec![
                            ("type".into(), Json::str(o.kind)),
                            (
                                "entity".into(),
                                o.entity.as_deref().map_or(Json::Null, Json::str),
                            ),
                            ("text".into(), Json::str(&o.text)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "effects_applied".into(),
            Json::Arr(
                result
                    .effects_applied
                    .iter()
                    .map(|e| Json::str(e))
                    .collect(),
            ),
        ),
        (
            "redirects".into(),
            Json::Arr(result.redirects.iter().map(text).collect()),
        ),
        (
            "default_action".into(),
            result.default_action.as_ref().map_or(Json::Null, text),
        ),
        (
            "event_name".into(),
            result.event_name.as_deref().map_or(Json::Null, Json::str),
        ),
    ])
}

/// Writes the step records of one test file as JSON Lines.
///
/// Protocol: [`begin_test`](Self::begin_test), any number of
/// [`record`](Self::record) calls, then [`end_test`](Self::end_test). Each
/// record gets the next step index and the digest of the runtime's state
/// *after* the step (`null` before the test has a runtime).
pub struct TraceWriter {
    out: String,
    test_file: String,
    full_state: bool,
    test: String,
    step: i64,
    /// Position of the step within the test body: `"3"` is body form 3,
    /// `"4.2"` is item 2 of the `(run ...)` / `(until ...)` at form 4.
    pub at: Option<String>,
    /// The 1-based `(until ...)` iteration, if inside one.
    pub iter: Option<i64>,
}

impl TraceWriter {
    /// A writer for the test file `test_file` (path relative to the cwd).
    #[must_use]
    pub fn new(test_file: &str, full_state: bool) -> TraceWriter {
        TraceWriter {
            out: String::new(),
            test_file: test_file.to_owned(),
            full_state,
            test: String::new(),
            step: 0,
            at: None,
            iter: None,
        }
    }

    /// Starts the records of the test named `name`.
    pub fn begin_test(&mut self, name: &str) {
        name.clone_into(&mut self.test);
        self.step = 0;
        self.at = None;
        self.iter = None;
    }

    /// Records one step. `form` is the form evaluated, as Grue text.
    pub fn record(
        &mut self,
        rt: Option<&Runtime>,
        kind: &str,
        form: Option<&str>,
        fields: Vec<(&str, Json)>,
    ) {
        let mut line: Vec<(String, Json)> = vec![
            ("test_file".into(), Json::str(&self.test_file)),
            ("test".into(), Json::str(&self.test)),
            ("step".into(), Json::Int(self.step)),
            ("kind".into(), Json::str(kind)),
            (
                "at".into(),
                self.at.as_deref().map_or(Json::Null, Json::str),
            ),
            ("iter".into(), self.iter.map_or(Json::Null, Json::Int)),
        ];
        if let Some(form) = form {
            line.push(("form".into(), Json::str(form)));
        }
        line.extend(fields.into_iter().map(|(k, v)| (k.to_owned(), v)));
        match rt {
            None => line.push(("state_sha256".into(), Json::Null)),
            Some(rt) => {
                let dump = dump_state(rt);
                let digest = Sha256::digest(canonical_json(&dump).as_bytes());
                line.push(("state_sha256".into(), Json::Str(format!("{digest:x}"))));
                if self.full_state {
                    line.push(("state".into(), dump));
                }
            }
        }
        self.step += 1;
        self.out.push_str(&canonical_json(&Json::Obj(line)));
        self.out.push('\n');
    }

    /// Ends the test: `error` is the kind of a test-level exception, if any.
    pub fn end_test(
        &mut self,
        rt: Option<&Runtime>,
        passed: bool,
        failures: &[String],
        error: Option<&str>,
    ) {
        self.at = None;
        self.iter = None;
        self.record(
            rt,
            "end",
            None,
            vec![
                ("passed", Json::Bool(passed)),
                (
                    "failures",
                    Json::Arr(failures.iter().map(|f| Json::str(f)).collect()),
                ),
                ("error", error.map_or(Json::Null, Json::str)),
            ],
        );
    }

    /// The JSON Lines written so far.
    #[must_use]
    pub fn into_text(self) -> String {
        self.out
    }
}
