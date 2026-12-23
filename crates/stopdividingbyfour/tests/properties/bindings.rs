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
    child: Child,
    replies: BufReader<ChildStdout>,
}

impl Worker {
    fn start(program: &'static str, args: &[&str]) -> Self {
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
            child,
            replies,
        }
    }

    fn check(&mut self, case: &str) -> TestCaseResult {
        let failure = |reason: &str| {
            TestCaseError::fail(format!(
                "{} replay failed for {case}\n{reason}",
                self.program
            ))
        };
        writeln!(self.child.stdin.as_mut().unwrap(), "{case}")
            .map_err(|err| failure(&err.to_string()))?;
        let mut reply = String::new();
        self.replies
            .read_line(&mut reply)
            .map_err(|err| failure(&err.to_string()))?;
        match reply.trim_end() {
            "ok" => Ok(()),
            "" => Err(failure("worker exited without a reply")),
            message => Err(failure(message)),
        }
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
