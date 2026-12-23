//! A separate, allocation-capable module for provider requests. Each JS estimator
//! owns one instance. Its two input buffers are writable until the next call,
//! and its result buffer is readable until the next operation.
use std::cell::RefCell;

use serde_json::{json, Value};
use stopdividingbyfour_providers::{Estimator, FieldCase, Registry};
use stopdividingbyfour_runtime::{binding::js_count, TokenBreakdown};

#[derive(Default)]
struct Session {
    first: Vec<u8>,
    second: Vec<u8>,
    output: Vec<u8>,
    counts: [i32; 6],
    estimator: Estimator,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::default();
}

#[no_mangle]
pub extern "C" fn input(index: u32, len: usize) -> *mut u8 {
    SESSION.with_borrow_mut(|session| {
        let buffer = if index == 0 {
            &mut session.first
        } else {
            &mut session.second
        };
        buffer.resize(len, 0);
        buffer.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    SESSION.with_borrow(|session| session.output.as_ptr())
}

#[no_mangle]
pub extern "C" fn counts() -> *const i32 {
    SESSION.with_borrow(|session| session.counts.as_ptr())
}

/// Returns zero for a successful provider request (read `counts`), otherwise
/// the byte length of the JSON result or error in `output`.
#[no_mangle]
pub extern "C" fn run(operation: u32) -> usize {
    SESSION.with_borrow_mut(|session| {
        let value = match session.execute(operation) {
            Ok(None) => return 0,
            Ok(Some(value)) => value,
            Err(error) => json!({"error":error.to_string()}),
        };
        session.output = value.to_string().into_bytes();
        session.output.len()
    })
}

impl Session {
    fn execute(&mut self, operation: u32) -> Result<Option<Value>, Box<dyn std::error::Error>> {
        let first = std::str::from_utf8(&self.first)?;
        let second = || std::str::from_utf8(&self.second);
        let result = match operation {
            0 => {
                let registry = Registry::from_json(first)?;
                let version = registry.version();
                self.estimator = Estimator::from_json(second()?, FieldCase::Camel, Some(registry))?;
                return Ok(Some(json!(version)));
            }
            1 => {
                let count = self.estimator.count_estimate(first, &self.second)?;
                return Ok(Some(json!(js_count(count))));
            }
            2 => {
                self.estimator = Estimator::from_json(first, FieldCase::Camel, None)?;
                return Ok(Some(Value::Null));
            }
            3 => self.estimator.estimate_messages(first)?,
            4 => self.estimator.estimate_chat_completions(first)?,
            5 => self.estimator.estimate_responses(first)?,
            _ => return Err("unknown registry operation".into()),
        };
        let TokenBreakdown {
            text,
            image,
            audio,
            video,
            overhead,
        } = result.tokens;
        // Provider request bodies do not support video yet.
        debug_assert_eq!(video, 0);
        self.counts = [
            js_count(result.total()),
            js_count(text),
            js_count(image),
            js_count(audio),
            js_count(overhead),
            i32::from(result.calibrated),
        ];
        Ok(None)
    }
}
