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
pub extern "C" fn run(operation: u32) -> usize {
    SESSION.with_borrow_mut(|session| {
        let value = session
            .execute(operation)
            .unwrap_or_else(|error| json!({"error":error.to_string()}));
        session.output = value.to_string().into_bytes();
        session.output.len()
    })
}

impl Session {
    fn execute(&mut self, operation: u32) -> Result<Value, Box<dyn std::error::Error>> {
        let first = std::str::from_utf8(&self.first)?;
        let second = || std::str::from_utf8(&self.second);
        let result = match operation {
            0 => {
                let registry = Registry::from_json(first)?;
                let version = registry.version();
                self.estimator = Estimator::from_json(second()?, FieldCase::Camel, Some(registry))?;
                return Ok(json!(version));
            }
            1 => {
                let count = self.estimator.count_estimate(first, &self.second)?;
                return Ok(json!(js_count(count)));
            }
            2 => {
                self.estimator = Estimator::from_json(first, FieldCase::Camel, None)?;
                return Ok(Value::Null);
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
        Ok(json!({
            "total": js_count(result.total()), "text": js_count(text), "image": js_count(image),
            "audio": js_count(audio), "overhead": js_count(overhead), "calibrated": result.calibrated
        }))
    }
}
