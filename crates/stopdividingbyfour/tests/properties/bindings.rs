//! One JSON line per case. Keep the runtimes alive across cases and shrink
//! attempts, including the call immediately following a rejected request.
use proptest::test_runner::{TestCaseError, TestCaseResult};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

struct Worker {
    program: &'static str,
    args: &'static [&'static str],
    child: Child,
    replies: BufReader<ChildStdout>,
}

impl Worker {
    fn start(program: &'static str, args: &'static [&'static str]) -> Self {
        let mut child = Command::new(program)
            .current_dir("../../bindings")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let replies = BufReader::new(child.stdout.take().unwrap());
        Self {
            program,
            args,
            child,
            replies,
        }
    }

    fn exchange(&mut self, case: &str) -> std::io::Result<String> {
        writeln!(self.child.stdin.as_mut().unwrap(), "{case}")?;
        let mut reply = String::new();
        if self.replies.read_line(&mut reply)? == 0 {
            return Err(std::io::Error::other("worker exited without a reply"));
        }
        Ok(reply)
    }

    fn check(&mut self, case: &str) -> TestCaseResult {
        let reason = match self.exchange(case) {
            Ok(reply) if reply.trim_end() == "ok" => return Ok(()),
            Ok(reply) => reply,
            Err(error) => {
                // Shrink against a live SDK. A broken pipe would make every
                // candidate fail at its first call, hiding the original crash.
                let _ = self.child.kill();
                let status = self.child.wait().unwrap();
                *self = Self::start(self.program, self.args);
                format!("{error} ({status})")
            }
        };
        Err(TestCaseError::fail(format!(
            "{} replay failed for {case}\n{reason}",
            self.program
        )))
    }
}

#[test]
#[ignore = "requires built bindings, run the workspace properties target"]
fn replay() {
    let workers = RefCell::new([
        Worker::start("python", &["-I", "-X", "utf8", "python/replay.py"]),
        Worker::start("node", &["node/replay.mjs"]),
    ]);
    super::exercise(|case| {
        let line = case.to_string();
        for worker in workers.borrow_mut().iter_mut() {
            worker.check(&line)?;
        }
        Ok(())
    });
    for mut worker in workers.into_inner() {
        assert!(worker.child.wait().unwrap().success());
    }
}
